//! No reference may lead to a field of a packed struct that needs more alignment than such a field has. rustc: E0793,
//! `check_packed_ref`.
use super::*;
use derust_body::code::{Borrow, Code, Op, Place, Proj};

impl G {
    /// The first borrow in a body of such a field, with its place in the text.
    pub fn borrow_of_packed(
        &self,
        code: &Code,
        kinds: &[ParamKind],
        env: ids::EnvId,
        place: impl Fn(u32) -> u32,
    ) -> Option<CompileError> {
        if !self.packed.load(Relaxed) {
            return None;
        }
        let is_reference = |flags: u8| matches!(Borrow::of_byte(flags), Some(Borrow::Shared | Borrow::Mut));
        let mut insts = code.fns.iter().flat_map(|f| f.insts.iter().zip(&f.at));
        insts.find_map(|(inst, at)| {
            let is_wrong = inst.op == Op::Borrow
                && is_reference(inst.flags)
                && self.is_unaligned(code, code.places[inst.a as usize], kinds, env);
            let error = || CompileError::new(place(*at), "reference to field of packed struct is unaligned");
            is_wrong.then(|| error().with_code(793))
        })
    }
    fn is_unaligned(&self, code: &Code, place: Place, kinds: &[ParamKind], env: ids::EnvId) -> bool {
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let mut ty = code.locals[place.local.0 as usize].ty;
        // The most that this part may be aligned to, as a logarithm.
        let mut most = u8::MAX;
        for proj in &code.projs[place.from as usize..][..place.len as usize] {
            if ty.is_local() {
                return false;
            }
            let (kind, parts) = (asker.terms.kind(ty), asker.terms.children(ty).to_vec());
            ty = match (*proj, kind) {
                (Proj::Deref, Kind::Ref(_)) => {
                    most = u8::MAX;
                    parts[1]
                }
                (Proj::Deref, _) => {
                    most = u8::MAX;
                    parts[0]
                }
                (Proj::Field { field, .. }, Kind::Tuple) => parts[field as usize],
                (Proj::Field { variant, field }, Kind::Adt(id)) => {
                    most = most.min(self.packed_as(AdtId::at(id.0)));
                    let row = Door::adt(self, id);
                    let field = row.variants[variant as usize].fields[field as usize].ty;
                    let field = asker.instantiate(field, &parts);
                    self.settled_by(field, env)
                }
                (Proj::Index(_) | Proj::At { .. }, _) => parts[0],
                _ => ty,
            }
        }
        if most == u8::MAX {
            return false;
        }
        match types::Types::new(self, kinds).of(ty, &mut |ty| ty) {
            // What a parameter needs nobody knows.
            Ok(ty) => self.hasv(ty) && mods(ty) == 0 || !self.hasv(ty) && self.plain(ty) && self.layout(ty).lg > most,
            Err(_) => false,
        }
    }
    fn packed_as(&self, a: AdtId) -> u8 {
        self.field_align(u8::MAX, self.adts[a].repr)
    }
}

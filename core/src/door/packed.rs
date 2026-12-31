//! No reference may lead to a field of a packed struct that needs more alignment than such a field has. rustc: E0793,
//! `check_packed_ref`.
use super::*;
use crate::{attr, La};
use derust_body::code::{Borrow, Code, Op, Place, Proj};

impl G {
    /// The borrows in a body of such fields, with their places in the text.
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
        let mut asker = None;
        let insts = code.fns.iter().flat_map(|f| f.insts.iter().zip(&f.at));
        CompileError::all(insts.filter_map(|(inst, at)| {
            let is_wrong = inst.op == Op::Borrow
                && is_reference(inst.flags)
                // A whole variable lies as it should.
                && code.places[inst.a as usize].len != 0
                && {
                    let asker = asker.get_or_insert_with(|| Asker::new(self, Rules::Old, Mode::Check));
                    self.is_unaligned(asker, code, code.places[inst.a as usize], kinds, env)
                };
            let error = || CompileError::new(place(*at), "reference to field of packed struct is unaligned");
            is_wrong.then(|| error().with_code(793))
        }))
    }
    fn is_unaligned(&self, asker: &mut Asker<G>, code: &Code, place: Place, kinds: &[ParamKind], env: ids::EnvId) -> bool {
        let mut ty = code.locals[place.local.0 as usize].ty.term();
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
        self.known_align(asker, ty, kinds, env).is_none_or(|lg| lg > most)
    }
    /// What a type is aligned to, as a logarithm, if that is the same for all that its parameters may be: those of
    /// `PhantomData` and of pointers don't matter. rustc asks for its layout, which it has in the same cases.
    fn known_align(&self, asker: &mut Asker<G>, ty: Term, kinds: &[ParamKind], env: ids::EnvId) -> Option<u8> {
        match crate::door::erased::Eraser::new(self).of(ty, &mut |ty| ty) {
            Ok(ty) if mods(ty) != 0 || !self.hasv(ty) && self.plain(ty) => return Some(self.layout(ty).lg),
            _ => {}
        }
        let parts = asker.terms.children(ty).to_vec();
        match asker.terms.kind(ty) {
            Kind::Tuple => self.most_of(asker, &parts, kinds, env),
            Kind::Array | Kind::Slice => self.known_align(asker, parts[0], kinds, env),
            Kind::Adt(id) => {
                let adt = AdtId::at(id.0);
                if self.is_lang(adt, La::PHANTOM) {
                    return Some(0);
                }
                let repr = self.adts[adt].repr;
                if repr & (attr::INT_TYPE | attr::SIMD) != 0 {
                    return None;
                }
                let row = Door::adt(self, id);
                let mut fields = vec![];
                for field in row.variants.iter().flat_map(|variant| &variant.fields) {
                    let ty = asker.instantiate(field.ty, &parts);
                    fields.push(self.settled_by(ty, env))
                }
                let of_fields = self.field_align(self.most_of(asker, &fields, kinds, env)?, repr);
                let asked = if repr & attr::ALIGNED != 0 { (repr & attr::LOG) as u8 } else { 0 };
                // The number of the variant is an `int` for C.
                let of_tag = if row.is_enum && repr & attr::C != 0 { 2 } else { 0 };
                Some(of_fields.max(asked).max(of_tag))
            }
            _ => None,
        }
    }
    fn most_of(&self, asker: &mut Asker<G>, tys: &[Term], kinds: &[ParamKind], env: ids::EnvId) -> Option<u8> {
        tys.iter().try_fold(0, |most, ty| Some(most.max(self.known_align(asker, *ty, kinds, env)?)))
    }
    fn packed_as(&self, a: AdtId) -> u8 {
        self.field_align(u8::MAX, self.adts[a].repr)
    }
}

//! `transmute` is between types of one size. That is asked where it is written, also with parameters in the types: then
//! only what is a pointer in any case has a size. rustc: `check_transmute`, `SizeSkeleton`.
use super::*;
use derust_body::code::{Callee, Code, Op};
use derust_traits::known::Verdict;

/// What is known of the size of a type for all that its parameters may be.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Size {
    Bytes(u64),
    /// Of a pointer whose length or table hangs on this parameter or associated type.
    PointerTo(Ty),
    /// It hangs on the parameters.
    Open,
    /// This compiler can't say yet.
    Unsure,
}

/// The bounds that hold in a body, with the numbers of its parameters.
struct Here<'a> {
    kinds: &'a [ParamKind],
    env: ids::EnvId,
}

impl G {
    /// The first `transmute` in a body between types that don't have the same size. `settle`: see `Types::of`.
    pub fn wrong_transmute(
        &self,
        code: &Code,
        kinds: &[ParamKind],
        env: ids::EnvId,
        place: impl Fn(u32) -> u32,
        settle: &mut dyn FnMut(Ty) -> Ty,
    ) -> Option<CompileError> {
        let types_of = |callee: &Callee| match callee {
            Callee::Fn { id, args, .. } => match self.fn_row(*id) {
                FnRow::Fn(f) if self.fns[f].intr as usize == crate::builtin::intr::TRANSMUTE as usize => Some(*args),
                _ => None,
            },
            _ => None,
        };
        if !code.callees.iter().any(|callee| types_of(callee).is_some()) {
            return None;
        }
        let here = Here { kinds, env };
        let mut types = crate::door::erased::Eraser::new(self);
        for (inst, at) in code.fns.iter().flat_map(|f| f.insts.iter().zip(&f.at)).filter(|(inst, _)| inst.op == Op::Call) {
            let Some(args) = types_of(&code.callees[inst.b as usize]) else { continue };
            let [from, to] = *code.types(args) else { continue };
            if from == to {
                continue;
            }
            let (Ok(from), Ok(to)) = (types.of(from.term(), settle), types.of(to.term(), settle)) else { continue };
            // What is behind an opaque type and the size of a closure may not be known yet.
            let is_hidden = |ty: Ty| self.names_opaque_type(ty) || !self.hasp(ty) && !self.plain(ty);
            if from == to || is_hidden(from) || is_hidden(to) {
                continue;
            }
            if is_vain(from, to, self) {
                let msg = "unnecessary transmute";
                crate::fx::denied::found(self, place(*at), crate::lint::l::unnecessary_transmutes, msg)
            }
            let sizes = [from, to].map(|ty| self.size_of_any(ty, &here));
            if !sizes.contains(&Size::Unsure) && (sizes[0] == Size::Open || sizes[0] != sizes[1]) {
                let msg = "cannot transmute between types of different sizes, or dependently-sized types";
                let names = [("source", from), ("target", to)];
                let error = CompileError::new(place(*at), msg).with_code(512);
                return Some(names.into_iter().fold(error, |error, (which, ty)| {
                    let told = match self.size_of_any(ty, &here) {
                        Size::Bytes(n) => format!("{} bits", n * 8),
                        Size::PointerTo(tail) => format!("pointer to `{}`", self.tyname(tail)),
                        _ => "this type does not have a fixed size".into(),
                    };
                    error.note(format!("{which} type: `{}` ({told})", self.tyname(ty)))
                }));
            }
        }
        None
    }
    fn size_of_any(&self, ty: Ty, here: &Here) -> Size {
        match self.size_by_parts(ty, here, 0) {
            // The parameters only stand behind pointers: whatever they are, it has this size.
            Size::Bytes(_) if !is_ptr(ty) => {
                let any = vec![t::U8; here.kinds.len()];
                if self.hasj(ty) {
                    return Size::Unsure;
                }
                Size::Bytes(self.layout(self.subst(ty, &any)).size.into())
            }
            size => size,
        }
    }
    /// The same, but of what has several parts only whether it hangs on parameters: the bytes are any number but 0.
    fn size_by_parts(&self, ty: Ty, here: &Here, depth: u32) -> Size {
        if !self.hasv(ty) {
            return Size::Bytes(self.layout(ty).size.into());
        }
        let word = u64::from(self.pw);
        if is_ptr(ty) {
            let mut tail = self.deref(ty).1;
            // What a struct ends in, down to a parameter.
            while mods(tail) == 0 && !self.is_sized_in(tail, here) {
                match self.itself(tail) {
                    Some(Tk::App(a, args)) if self.adts[a].nf != 0 => {
                        let row = &self.adts[a];
                        tail = self.subst(self.fields[row.f0.nth(row.nf - 1)].ty, self.list(args));
                    }
                    // With `T: Thin` it is one word.
                    Some(Tk::Param(_) | Tk::Proj(..)) if self.feature("ptr_metadata") => return Size::Unsure,
                    Some(Tk::Param(_) | Tk::Proj(..)) => return Size::PointerTo(tail),
                    _ => return Size::Bytes(2 * word),
                }
            }
            return Size::Bytes(word);
        }
        if depth > 32 {
            return Size::Unsure;
        }
        let (parts, is_plain) = match self.itself(ty) {
            Some(Tk::FnPtr(..)) => return Size::Bytes(word),
            Some(Tk::Param(_)) => return Size::Open,
            Some(Tk::Proj(..)) => {
                let is = self.settled_in(ty, here.env);
                return if is == ty { Size::Open } else { self.size_by_parts(is, here, depth + 1) };
            }
            Some(Tk::Array(of, n)) => match n.ty() {
                Some(_) => return Size::Open,
                None => (vec![of], false),
            },
            Some(Tk::Tuple(all)) => (self.list(all).to_vec(), true),
            Some(Tk::App(a, args)) => {
                let row = &self.adts[a];
                let fields = self.fields.slice(row.f0, row.nf as usize).iter();
                let fields = fields.map(|field| self.subst(field.ty, self.list(args)));
                // A struct around one pointer, or an enum that has nothing beside it.
                let is_plain = !row.is_enum() || row.nvariants == 2 && self.holds_reference(ty);
                (fields.collect(), is_plain)
            }
            _ => return Size::Unsure,
        };
        let sizes = parts.into_iter().map(|part| self.size_by_parts(part, here, depth + 1));
        let mut sizes: Vec<Size> = sizes.filter(|size| *size != Size::Bytes(0)).collect();
        match sizes[..] {
            [] => Size::Bytes(0),
            _ if sizes.contains(&Size::Unsure) => Size::Unsure,
            _ if sizes.contains(&Size::Open) => Size::Open,
            [Size::PointerTo(tail)] if is_plain => Size::PointerTo(tail),
            _ if sizes.iter().all(|size| matches!(size, Size::Bytes(_))) => sizes.swap_remove(0),
            _ => Size::Open,
        }
    }
    /// Is the only field of this enum never 0, so that the other variant needs no room?
    fn holds_reference(&self, ty: Ty) -> bool {
        let Some(Tk::App(a, args)) = self.itself(ty) else { return false };
        let row = &self.adts[a];
        let mut fields = self.fields.slice(row.f0, row.nf as usize).iter().map(|f| self.subst(f.ty, self.list(args)));
        fields.any(|ty| {
            let is_reference = is_ptr(ty) && matches!(self.deref(ty).0, REF | MUTREF);
            is_reference || self.adt(ty).is_some_and(|a| self.name(a.name) == "NonNull" || self.name(a.name) == "Box")
        })
    }
    fn is_sized_in(&self, ty: Ty, here: &Here) -> bool {
        let term = ty.term();
        let Some(goal) = self.is_sized(term) else { return true };
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        asker.try_all(vec![Pending::new(goal.erased, here.env)]).verdict != Verdict::No
    }
}

/// Does the library have a fn for this `transmute` that is safe? rustc: `unnecessary_transmutes`.
fn is_vain(from: Ty, to: Ty, g: &G) -> bool {
    let is_bytes = |ty: Ty| mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Array(t::U8, _)));
    let is_number = |ty: Ty| is_int(ty) || is_float(ty);
    is_bytes(from) && is_number(to)
        || is_number(from) && is_bytes(to)
        || is_int(from) && is_int(to) && is_signed(from) != is_signed(to)
        || is_int(from) && is_float(to)
        || is_float(from) && is_int(to)
        || from == t::CHAR && matches!(to, t::U32 | t::I32)
        || matches!(from, t::U32 | t::I32) && to == t::CHAR
        || from == t::BOOL && is_int(to)
}

//! Why a trait does not hold for a type: rustc tells of the innermost type that lacks it, `Bar: Copy` where
//! `Option<Bar>` has to be `Copy`. Looked up once the error is certain.
use crate::glob::*;

impl G {
    /// The bound at the bottom of `args: tr`, which does not hold, and whether it is one of the parts of that type.
    #[cold]
    pub fn innermost(&self, mut tr: u32, mut args: Ty) -> (u32, Ty, bool) {
        let mut inside = false;
        for _ in 0..32 {
            if tr & BIND != 0 || args & LOCAL != 0 || self.hasp(args) || self.hasj(args) {
                break;
            }
            let me = self.trargs(tr, &args)[0];
            let next = match self.failing_bound(tr, args) {
                Some(bound) => bound.map(|b| (b.tr, b.args)),
                None if tr <= CLONE || self.is_auto(tr) => {
                    let part = self.held(tr, me).into_iter().find(|part| !self.holds(tr, *part, 0));
                    inside |= part.is_some();
                    part.map(|part| (tr, part))
                }
                None => None,
            };
            match next {
                Some(next) if next != (tr, args) => (tr, args) = next,
                _ => break,
            }
        }
        (tr, args, inside)
    }
    /// The bound that keeps the only impl for `args` from being one. None if there is no such impl, `Some(None)` if
    /// there are several or it says no.
    fn failing_bound(&self, tr: u32, args: Ty) -> Option<Option<Bound>> {
        let mut found = None;
        for i in 0..self.timpls.len() {
            let im = &self.timpls[i];
            if im.tr != tr || im.part {
                continue;
            }
            let mut with = vec![NONE; im.np as usize];
            if !self.matr(im.args, args, &mut with, im.rlx) {
                continue;
            }
            // Those for all fn pointers count for nothing else.
            let bounds = self.bounds.slice(im.b0 as usize, im.nb as usize);
            if bounds.iter().any(|b| b.tr & BIND == 0 && self.fn_ptr_trait(b.tr)) {
                continue;
            }
            if found.is_some() || im.neg || with.contains(&NONE) {
                return Some(None);
            }
            let fails = |b: &Bound| b.tr & BIND == 0 && !self.hasj(b.args) && !self.holds(b.tr, b.args, 0);
            found = Some(
                bounds
                    .iter()
                    .map(|b| Bound { tr: b.tr, args: self.subst(b.args, &with) })
                    .find(fails),
            );
        }
        found
    }
    /// What a value of type `ty` holds, all of which must have trait `tr`.
    fn held(&self, tr: u32, ty: Ty) -> Vec<Ty> {
        if mods(ty) != 0 {
            return vec![];
        }
        let list = |from: u32, n: u32| self.tylist.slice(from as usize, n as usize).to_vec();
        match self.tys[ty as usize] {
            Tk::Tuple(from, n) => list(from, n),
            Tk::Array(part, _) | Tk::Slice(part) => vec![part],
            // What is derived asks it of the arguments.
            Tk::App(a, from, n) if tr <= CLONE => {
                let derives = self.adts[a as usize].derive >> tr & 1 != 0;
                if derives {
                    list(from, n)
                } else {
                    vec![]
                }
            }
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if tr > CLONE => {
                let args = if let Tk::App(_, from, n) = self.tys[ty as usize] {
                    list(from, n)
                } else {
                    vec![]
                };
                let adt = &self.adts[a as usize];
                self.fields
                    .slice(adt.f0 as usize, adt.nf as usize)
                    .iter()
                    .map(|field| self.subst(field.ty, &args))
                    .collect()
            }
            Tk::Closure(c, args) if self.coro(ty).is_none() => {
                let clo = &self.clos[c as usize];
                let captures = list(clo.caps, clo.ncaps);
                captures.into_iter().map(|part| self.subst(part, self.tuple_of(args))).collect()
            }
            _ => vec![],
        }
    }
}

//! A type may not be used where its name can't be said, also if nobody says it: `let x = m::make();` where what that
//! gives is private in `m`. rustc has this in `TypePrivacyVisitor`.
use super::*;
use derust_body::code::Code;
use rustc_hash::FxHashSet;

impl G {
    /// Does fn `f` of a library need a feature?
    pub(crate) fn needs_feature(&self, f: FnId) -> bool {
        *self.answers().marked.get(f.bits(), || crate::stability::mark(self, f.def()).is_some())
    }
    pub(crate) fn is_deprecated(&self, f: FnId) -> bool {
        *self.answers().deprecated.get(f.bits(), || crate::fx::advice::may_be_old(self, f.def()))
    }
    /// Is there a type in this crate that not all of it may name?
    pub(crate) fn has_private_types(&self) -> bool {
        *self.answers().has_private_types.get_or_init(|| self.own_adts().any(|a| self.is_private(a)))
    }
    fn is_private(&self, a: AdtId) -> bool {
        let vis = self.adts[a].vis;
        // What stands in a block is only known there, and gets out behind an `impl Trait` alone.
        !self.open(vis) && !self.modules[vis].block
    }
    /// A type of this crate in `term` that is private to what stands in module `from`.
    pub(super) fn private_type_in(&self, term: Term, from: ModId) -> Option<AdtId> {
        if term.is_local() {
            return None;
        }
        let w = &self.answers().terms;
        let mut found = None;
        Terms::new(w).visit(term, &mut |part| {
            if let Kind::Adt(id) = w.kind(part) {
                let a = AdtId::at(id.0);
                if a >= self.base.adts && self.is_private(a) && !self.sees(self.adts[a].vis, from) {
                    found = Some(a)
                }
            }
            found.is_none()
        });
        found
    }
    /// The first use of such a type in a body, which begins at `begins`, with its place;
    /// `place` leads there from what the code has.
    pub fn private_type_of_body(&self, code: &Code, from: ModId, begins: u32, place: impl Fn(u32) -> u32) -> Option<(u32, AdtId)> {
        if !self.has_private_types() {
            return None;
        }
        let mut seen = FxHashSet::default();
        let mut is_private = |ty: Term, at: u32| {
            if !seen.insert(ty) {
                return None;
            }
            self.private_type_in(ty, from).map(|a| (at, a))
        };
        let of_locals = code.locals.iter().find_map(|local| is_private(local.ty, if local.at == 0 { begins } else { local.at }));
        let mut insts = code.fns.iter().flat_map(|f| f.insts.iter().zip(&f.at));
        of_locals.or_else(|| insts.find_map(|(inst, at)| is_private(inst.ty, *at).map(|(at, a)| (place(at), a)))).or_else(|| {
            code.consts.iter().find_map(|(ty, _)| {
                if let Some(found) = is_private(*ty, begins) {
                    return Some(found);
                }
                // The name of a fn has the types of its signature.
                let Some(Kind::Function(id)) = (!ty.is_local()).then(|| self.answers().terms.kind(*ty)) else {
                    return None;
                };
                let row = Door::func(self, id);
                let mut types = row.params.iter().chain([&row.ret]);
                types.find_map(|ty| is_private(*ty, begins))
            })
        })
    }
    pub fn private_type(&self, at: u32, a: AdtId) -> CompileError {
        CompileError::new(at, format!("type `{}` is private", self.name(self.adts[a].name))).label("private type")
    }
}

//! A type may not be used where its name can't be said, also if nobody says it: `let x = m::make();` where what that
//! gives is private in `m`. rustc has this in `TypePrivacyVisitor`.
use super::*;
use derust_body::code::Code;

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
        let w = &self.terms;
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
        // Few types come up again and again.
        let mut last = [Term::UNIT; 16];
        let mut is_private = |ty: Term, at: u32| {
            let place = &mut last[ty.number() as usize % 16];
            if *place == ty {
                return None;
            }
            *place = ty;
            let found = self.answers().private_types.get((ty, from), || self.private_type_in(ty, from));
            found.map(|a| (at, a))
        };
        let of_locals = code.locals.iter().find_map(|local| is_private(local.ty.term(), if local.at == 0 { begins } else { local.at }));
        let mut insts = code.fns.iter().flat_map(|f| f.insts.iter().zip(&f.at));
        of_locals.or_else(|| insts.find_map(|(inst, at)| is_private(inst.ty.term(), *at).map(|(at, a)| (place(at), a)))).or_else(|| {
            code.consts.iter().find_map(|(ty, _)| {
                if let Some(found) = is_private(ty.term(), begins) {
                    return Some(found);
                }
                // The name of a fn has the types of its signature.
                let Kind::Function(id) = self.terms.kind(ty.term()) else {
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

    /// Can `a` be named wherever `b` can? Both are what `vis` says of an item.
    fn is_as_open(&self, a: ModId, b: ModId) -> bool {
        let of_block = |mut m: ModId| {
            while m != ModId::TOP && self.modules[m].block {
                m = self.modules[m].parent
            }
            m
        };
        self.is_visible(of_block(a), of_block(b))
    }
    /// Where a trait of this crate can be named, by its text.
    fn openness_of_trait(&self, tr: TraitId) -> ModId {
        let of = &self.traits[tr];
        let name = crate::lex::tok(k::IDENT, of.name);
        let word = (1..of.tok).rev().find(|q| self.tok(*q) == name && self.tok(q - 1) == crate::lex::kw(s::TRAIT));
        let word = word.expect("a trait has a name");
        crate::visible::vis_at(self, of.module, &mut crate::attr::head_of(self, word))
    }
    /// The types and traits of this crate that `term` names, each with what it is, its name and where it can be named.
    fn each_own_name(&self, term: Term, f: &mut impl FnMut(&'static str, String, ModId)) {
        let w = &self.terms;
        let name = |name: u32| self.name(name).to_string();
        Terms::new(w).visit(term, &mut |part| {
            match w.kind(part) {
                Kind::Adt(id) if AdtId::at(id.0) >= self.base.adts => {
                    let adt = &self.adts[AdtId::at(id.0)];
                    f("type", name(adt.name), adt.vis)
                }
                Kind::Trait(id) | Kind::DynTrait(id, _) if TraitId::at(id.0) >= self.base.traits => {
                    let of = &self.traits[TraitId::at(id.0)];
                    f("trait", name(of.name), self.openness_of_trait(TraitId::at(id.0)))
                }
                Kind::Assoc(id) => {
                    let item = &self.atys[ATyId::at(id.0)];
                    if let Some(tr) = item.of.peek().as_trait().filter(|tr| *tr >= self.base.traits) {
                        let of = &self.traits[tr];
                        f("associated type", format!("{}::{}", self.name(of.name), self.name(item.name)), self.openness_of_trait(tr))
                    }
                }
                _ => {}
            }
            true
        })
    }
    /// Where whoever sees all that the head of an impl names can stand. rustc: `Visibility::of_impl`.
    fn openness_of_impl(&self, head: Term) -> ModId {
        let mut least = ModId::TOP;
        self.each_own_name(head, &mut |_, _, vis| {
            if self.is_as_open(least, vis) {
                least = vis
            }
        });
        least
    }
    /// What an associated type is, is seen by all who see the impl or trait that says it: does `value` name something
    /// that they may not? E0446. rustc: `PrivateItemsInPublicInterfacesChecker`.
    fn leaks(&self, value: Term, to: ModId, at: u32) -> Option<CompileError> {
        let mut found = None;
        self.each_own_name(value, &mut |what, name, vis| {
            if found.is_none() && !self.is_as_open(vis, to) {
                found = Some(CompileError::new(at, format!("private {what} `{name}` in public interface")).with_code(446))
            }
        });
        found.map(|error: CompileError| error.label("can't leak private item"))
    }
    pub(super) fn leak_of_impl(&self, head: Term, value: Term, at: u32) -> Option<CompileError> {
        self.leaks(value, self.openness_of_impl(head), at)
    }
    pub(super) fn leak_of_trait(&self, tr: TraitId, value: Term, at: u32) -> Option<CompileError> {
        self.leaks(value, self.openness_of_trait(tr), at)
    }
}

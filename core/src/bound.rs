//! Bounds in the rows of items: clauses of the solver, whose terms they are.
use crate::glob::*;
use derust_traits::ids;
use derust_traits::term::Kind;

/// What holds or is asked, as the solver has it: a `Kind::Trait` with `Self` and the parameters of the trait, or a
/// `Kind::Equal` of an associated type and what it is. Without lifetimes. `G::parts_of_bound` takes it apart.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Bound {
    clause: Ty,
}
impl Bound {
    /// The clause, which is no type of a value.
    #[inline]
    pub fn clause(self) -> Ty {
        self.clause
    }
}
/// The parts of a bound.
#[derive(Clone, Copy)]
pub enum Says<'a> {
    /// The first of the types has the trait, whose parameters the others are.
    Trait(TraitId, &'a [Ty]),
    /// This associated type, for arguments that it has in there, is that type.
    Item(ATyId, Ty, Ty),
}
impl G {
    /// `all[0]: Trait<all[1..]>`
    pub fn bound(&self, tr: TraitId, all: &[Ty]) -> Bound {
        Bound { clause: self.make(Kind::Trait(ids::TraitId(tr.bits())), all) }
    }
    /// The same of what a question about a trait has as `args`.
    pub fn bound_on(&self, tr: TraitId, args: Ty) -> Bound {
        self.bound(tr, self.trargs(tr, &args))
    }
    /// `itself`, an associated type, `== is`
    pub fn bound_is(&self, itself: Ty, is: Ty) -> Bound {
        Bound { clause: self.make(Kind::Equal, &[itself, is]) }
    }
    pub fn parts_of_bound(&self, b: Bound) -> Says<'_> {
        let parts = self.children(b.clause);
        match self.terms.kind(b.clause.term()) {
            Kind::Trait(id) => Says::Trait(TraitId::at(id.0), parts),
            Kind::Equal => match self.terms.kind(parts[0].term()) {
                Kind::Assoc(id) => Says::Item(ATyId::at(id.0), parts[0], parts[1]),
                other => unreachable!("a bound says nothing of {other:?}"),
            },
            other => unreachable!("no bound: {other:?}"),
        }
    }
    /// The trait that it is about, unless it says what an associated type is.
    pub fn trait_of_bound(&self, b: Bound) -> Option<TraitId> {
        self.trait_in(b).map(|says| says.0)
    }
    /// The same with `Self` and the parameters.
    pub fn trait_in(&self, b: Bound) -> Option<(TraitId, &[Ty])> {
        match self.parts_of_bound(b) {
            Says::Trait(tr, all) => Some((tr, all)),
            Says::Item(..) => None,
        }
    }
    /// What it says of an associated type: which, that type for its arguments, and what it is.
    pub fn item_in(&self, b: Bound) -> Option<(ATyId, Ty, Ty)> {
        match self.parts_of_bound(b) {
            Says::Trait(..) => None,
            Says::Item(it, itself, is) => Some((it, itself, is)),
        }
    }
    /// The trait that it is about, or that of the associated type of which it says what it is, with `Self` and the
    /// parameters.
    pub fn about_trait(&self, b: Bound) -> (TraitId, &[Ty]) {
        match self.parts_of_bound(b) {
            Says::Trait(tr, all) => (tr, all),
            Says::Item(it, itself, _) => {
                let tr = self.trait_of(it);
                (tr, &self.children(itself)[..self.traits[tr].np as usize])
            }
        }
    }
    /// A bound that asks for a trait, for `me` instead of its `Self`.
    pub fn bound_about(&self, b: Bound, me: Ty) -> Bound {
        let (tr, all) = self.trait_in(b).expect("it asks for a trait");
        self.bound(tr, &[&[me], &all[1..]].concat())
    }
    /// The bound for these arguments. The associated type stays one: what it is stands beside it.
    pub fn bound_for(&self, b: Bound, with: &[Ty]) -> Bound {
        let told = |ty: &Ty| self.subst(*ty, with);
        match self.parts_of_bound(b) {
            Says::Trait(tr, all) => self.bound(tr, &all.iter().map(told).collect::<Vec<_>>()),
            Says::Item(it, itself, is) => {
                let of: Vec<Ty> = self.children(itself).iter().map(told).collect();
                self.bound_is(self.proj_ty(it, &of), told(&is))
            }
        }
    }
    /// The bound with `to` for `from`.
    #[cold]
    pub fn bound_swapped(&self, b: Bound, from: Ty, to: Ty) -> Bound {
        Bound { clause: self.swap(b.clause, from, to) }
    }
    /// As a question: the trait or associated type, and the arguments as `holds` takes them.
    pub fn question(&self, b: Bound) -> (Asks, Ty) {
        match self.parts_of_bound(b) {
            Says::Trait(tr, all) => (tr.into(), self.on_self(all[0], &all[1..])),
            Says::Item(it, itself, is) => (Asks::item(it), self.intern_tuple(&[itself, is])),
        }
    }
}
crate::zeroed! { Bound { clause } }

//! The numbers of things. Whoever implements `Items` gives them out; the solver only compares them. Nothing that leaves
//! the compiler may depend on them, as some differ from run to run.
use crate::tables::Held;
use derust_holding::{holds_nothing, Holds};

macro_rules! numbers {
    ($($(#[$doc:meta])* $name:ident)*) => {
        $($(#[$doc])* #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)] pub struct $name(pub u32);)*
    };
}
numbers! {
    TraitId
    /// An associated type or constant of a trait, as the trait declares it.
    AssocId
    AdtId
    /// An `extern type`.
    ForeignId
    OpaqueId
    FnId
    ClosureId
    /// An `async` closure.
    AsyncClosureId
    CoroutineId
    /// A constant whose value is not worked out yet.
    ConstId
    /// A type alias or an inherent associated type that is not replaced by what it stands for.
    AliasId
    ImplId
    CrateId
    /// A set of bounds, see `Envs`.
    EnvId
    /// An answer in one of the tables of `Known`.
    AnswerId
    /// A text, see `Global::text`.
    TextId
}

// What nobody counts. An answer is counted, but its number says too little: see `Held::Answer`.
holds_nothing!(
    TraitId,
    AssocId,
    AdtId,
    ForeignId,
    OpaqueId,
    FnId,
    ClosureId,
    AsyncClosureId,
    CoroutineId,
    ConstId,
    AliasId,
    ImplId,
    CrateId,
);
impl<T: From<Held>> Holds<T> for EnvId {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        found(Held::Env(*self).into())
    }
}
impl<T: From<Held>> Holds<T> for TextId {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        found(Held::Text(*self).into())
    }
}

/// Anything that has a crate and a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Item {
    Trait(TraitId),
    Assoc(AssocId),
    Adt(AdtId),
    Foreign(ForeignId),
    Opaque(OpaqueId),
    Function(FnId),
    Closure(ClosureId),
    AsyncClosure(AsyncClosureId),
    Coroutine(CoroutineId),
    Const(ConstId),
    Alias(AliasId),
    Impl(ImplId),
}

/// The crates that a crate sees: itself and those it uses, directly or not.
#[derive(Clone, Debug, Default)]
pub struct Crates(Vec<bool>);

impl Crates {
    pub fn contains(&self, one: CrateId) -> bool {
        self.0.get(one.0 as usize).copied().unwrap_or(false)
    }
}

impl FromIterator<CrateId> for Crates {
    fn from_iter<I: IntoIterator<Item = CrateId>>(all: I) -> Self {
        let mut seen = vec![];
        for CrateId(i) in all {
            let i = i as usize;
            if seen.len() <= i {
                seen.resize(i + 1, false);
            }
            seen[i] = true;
        }
        Crates(seen)
    }
}

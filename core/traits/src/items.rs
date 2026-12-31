//! What the solver asks about items, and in what form it wants the answers.
use crate::tables::Held;
use crate::{env::Envs, heads::Bucket, heads::Head, ids::*, known::Known, known::Mode, known::Rules, term::*};
use derust_holding::{holds, holds_nothing};
use rustc_hash::FxHashMap;

/// All that the solver knows of the project comes through this.
///
/// - Answers do not change while `self` is lent. A row may be made when it is first asked for.
/// - `None` says that there is no such thing.
/// - All impls, traits and types of what a crate sees are there before anything of the crate is asked: an answer "no"
///   rests on that.
/// - The solver itself notes what it has read, see `Answer::reads`.
pub trait Items: Sync {
    /// The project's table of terms.
    fn terms(&self) -> &Global;
    /// What is noted beside these terms as long as the declarations are what they are now.
    fn notes(&self) -> &Notes;
    fn envs(&self) -> &Envs;
    /// The table of answers with the number `Known::index(rules, mode)`.
    fn known(&self, rules: Rules, mode: Mode) -> &Known;

    fn trait_(&self, id: TraitId) -> Option<&Trait>;
    /// Whether there are objects of this trait. rustc: `is_dyn_compatible`.
    fn allows_objects(&self, id: TraitId) -> bool {
        self.trait_(id).is_some_and(|t| t.is_dyn_compatible)
    }
    fn assoc(&self, id: AssocId) -> Option<&Assoc>;
    fn adt(&self, id: AdtId) -> Option<&Adt>;
    /// How a type depends on each of its arguments; one that is not there is `Invariant`. That of a constant is so, too,
    /// also if no field has it. It hangs on the fields of all types within it, so it is not part of the row for those
    /// who work it out when it is asked for.
    fn variances(&self, id: AdtId) -> &[Variance] {
        self.adt(id).map_or(&[], |adt| &adt.variances)
    }
    fn opaque(&self, id: OpaqueId) -> Option<&Opaque>;
    /// The type behind it, if that is known by now: it may come while bodies are read.
    fn hidden(&self, id: OpaqueId) -> Option<Scheme> {
        self.opaque(id).and_then(|opaque| opaque.hidden)
    }
    /// What the trait's own fn gives where its result has `impl Trait`, for impls that leave the fn out: known once
    /// that body is read. `None`: this associated type stands for nothing of the kind.
    fn given_by_default_fn(&self, _: AssocId) -> Option<Option<Scheme>> {
        None
    }
    fn signature(&self, id: FnId) -> Option<&FnItem>;
    fn coroutine(&self, id: CoroutineId) -> Option<&Coroutine>;
    /// The types that it keeps while it rests, if they are known by now: they may come while bodies are read.
    fn resting(&self, id: CoroutineId) -> Option<&[Scheme]> {
        self.coroutine(id).map(|coroutine| &coroutine.hidden[..])
    }
    /// `Dst: TransmuteFrom<Src, ASSUME>`, of which these are the three. That hangs on layouts.
    fn may_transmute(&self, _: &[Term]) -> bool {
        false
    }
    /// `#![recursion_limit = ".."]`, at least 128.
    fn recursion_limit(&self) -> u16 {
        128
    }
    fn impl_(&self, id: ImplId) -> &Impl;
    /// What an associated type is for an impl. `None`: at most an impl that it specialises says that. Asked apart from
    /// the impl, as the length of an array in it may need that impl.
    fn value_of_impl(&self, id: ImplId, of: AssocId) -> Option<&AssocValue> {
        self.impl_(id).values.get(&of)
    }
    /// The impls of a trait whose `Self` begins with this head; `None`: those for any type.
    fn impls(&self, of: TraitId, head: Option<Head>) -> &Bucket;
    /// Whether some impl of the trait specialises another.
    fn has_special(&self, of: TraitId) -> bool;
    fn lang(&self) -> &Lang;
    /// For the question whether another crate may add an impl.
    fn crate_of(&self, item: Item) -> CrateId;

    /// For traces only: no answer depends on it.
    fn name(&self, item: Item) -> String {
        format!("{item:?}")
    }
}

/// A term of a declaration, in which `Kind::Param` and `Kind::Named` stand for its parameters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Scheme {
    /// With `Erased` for every free lifetime.
    pub erased: Term,
    /// With the lifetimes as they are written.
    pub written: Term,
}
holds! { impl<T: From<Held>> Holds<T> for struct Scheme { erased, written } }

/// The items that the solver itself has to find.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lang {
    pub sized: Option<TraitId>,
    pub copy: Option<TraitId>,
    pub future: Option<TraitId>,
    /// `Future::Output`
    pub future_output: Option<AssocId>,
    /// `core::ptr::DynMetadata`.
    pub dyn_metadata: Option<AdtId>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ParamKind {
    Lifetime,
    Type,
    Const,
}

/// A trait for which the compiler has rules of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangTrait {
    Sized,
    MetaSized,
    Copy,
    Clone,
    Fn(ClosureKind),
    AsyncFn(ClosureKind),
    AsyncFnKindHelper,
    Future,
    Iterator,
    FusedIterator,
    AsyncIterator,
    Coroutine,
    DiscriminantKind,
    Pointee,
    Tuple,
    FnPtr,
    Destruct,
    Unsize,
    /// `BikeshedGuaranteedNoDrop`.
    NoDrop,
    Transmute,
    Field,
    TryAsDyn,
    Unpin,
}

/// How a closure may be called. One that is `Fn` is `FnMut` and `FnOnce` as well.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ClosureKind {
    Fn,
    FnMut,
    FnOnce,
}

/// An associated type of which the compiler itself knows the value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LangAssoc {
    FnOnceOutput,
    FutureOutput,
    CoroutineYield,
    CoroutineReturn,
    Metadata,
    Discriminant,
    AsyncFnOutput,
    CallOnceFuture,
    CallRefFuture,
    /// `AsyncFnKindHelper::Upvars`, which only rustc itself names.
    OfAsyncFn,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Trait {
    pub is_auto: bool,
    /// A question that comes up again within itself holds.
    pub is_coinductive: bool,
    /// `#[marker]`: its impls may overlap.
    pub is_marker: bool,
    /// The compiler implements it by looking at the type.
    pub is_implicit: bool,
    /// `#[fundamental]`: a new impl of it breaks others, so nobody may count on there being none.
    pub is_fundamental: bool,
    pub is_dyn_compatible: bool,
    pub is_alias: bool,
    pub lang: Option<LangTrait>,
    /// `Self` first.
    pub params: Box<[ParamKind]>,
    /// The bounds that `Self` has, supertraits among them.
    pub supers: Vec<Scheme>,
    /// All bounds of the declaration.
    pub clauses: Vec<Scheme>,
    pub items: Vec<AssocId>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Trait {
    is_auto, is_coinductive, is_marker, is_implicit, is_fundamental, is_dyn_compatible, is_alias, lang, params, supers,
    clauses, items,
} }

#[derive(Clone, PartialEq, Debug)]
pub struct Assoc {
    pub of: TraitId,
    pub lang: Option<LangAssoc>,
    /// Not a constant.
    pub is_type: bool,
    /// Those of the trait, then its own.
    pub params: Box<[ParamKind]>,
    /// What its declaration promises about the type itself.
    pub bounds: Vec<Scheme>,
    /// What it promises about types within it.
    pub inner_bounds: Vec<Scheme>,
    /// What it demands of its arguments.
    pub clauses: Vec<Scheme>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Assoc { of, lang, is_type, params, bounds, inner_bounds, clauses } }

/// How a type depends on one of its arguments.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variance {
    /// Not at all.
    Bivariant,
    Covariant,
    Contravariant,
    Invariant,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Adt {
    pub is_struct: bool,
    /// `PhantomData`.
    pub is_phantom: bool,
    pub is_manually_drop: bool,
    pub has_unsafe_fields: bool,
    /// `#[fundamental]`, like `Box`: for the question whose type it is, its first type argument counts as well.
    pub is_fundamental: bool,
    pub params: Box<[ParamKind]>,
    /// For whoever asks by `Items::variances`, if it is kept here.
    pub variances: Box<[Variance]>,
    /// What must be `Sized` for it to be so.
    pub sized: Option<Scheme>,
    /// The same for `MetaSized`.
    pub meta_sized: Option<Scheme>,
    /// The type of its discriminant.
    pub discriminant: Option<Term>,
    /// The type of the last field, for a struct.
    pub last: Option<Scheme>,
    /// The types of the fields of all variants, each once.
    pub fields: Vec<Scheme>,
    pub clauses: Vec<Scheme>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Adt {
    is_struct, is_phantom, is_manually_drop, has_unsafe_fields, is_fundamental, params, variances, sized, meta_sized,
    discriminant, last, fields, clauses,
} }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Opaque {
    /// The type behind it, if that is known.
    pub hidden: Option<Scheme>,
    /// What its declaration promises about the type itself.
    pub bounds: Vec<Scheme>,
    /// What it promises about types within it.
    pub inner_bounds: Vec<Scheme>,
    /// What it demands of its arguments.
    pub clauses: Vec<Scheme>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Opaque { hidden, bounds, inner_bounds, clauses } }

#[derive(Clone, PartialEq, Debug)]
pub struct FnItem {
    /// Whether its type has the traits `Fn`: it is safe and has no target features of its own.
    pub is_callable: bool,
    /// A function pointer.
    pub signature: Scheme,
    pub clauses: Vec<Scheme>,
}
holds! { impl<T: From<Held>> Holds<T> for struct FnItem { is_callable, signature, clauses } }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoroutineKind {
    Coroutine,
    Async,
    Gen,
    AsyncGen,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Coroutine {
    pub kind: CoroutineKind,
    /// Not `static`: it is `Unpin`.
    pub is_movable: bool,
    /// The types that it keeps while it rests.
    pub hidden: Vec<Scheme>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Coroutine { kind, is_movable, hidden } }

#[derive(Clone, PartialEq, Debug)]
pub struct Impl {
    pub krate: CrateId,
    pub of: TraitId,
    /// `impl !Trait for ..`.
    pub is_negative: bool,
    /// `default impl`.
    pub is_default: bool,
    /// Its type can never be `Sized`, so that items may be left out.
    pub is_for_unsized: bool,
    pub params: Box<[ParamKind]>,
    /// The goal that it proves.
    pub head: Scheme,
    pub clauses: Vec<Scheme>,
    /// The impls that it specialises.
    pub wider: Vec<ImplId>,
    pub values: FxHashMap<AssocId, AssocValue>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Impl {
    krate, of, is_negative, is_default, is_for_unsized, params, head, clauses, wider, values,
} }

/// What an associated type or constant is for an impl.
#[derive(Clone, PartialEq, Debug)]
pub struct AssocValue {
    /// `None`: it is missing, or a constant that is not worked out.
    pub value: Option<Scheme>,
    /// No narrower impl may say something else.
    pub is_final: bool,
    /// It stands in the impl itself, and not in the trait or in a wider impl.
    pub is_own: bool,
}
holds_nothing!(ParamKind, LangTrait, LangAssoc, Variance, CoroutineKind);
holds! { impl<T: From<Held>> Holds<T> for struct AssocValue { value, is_final, is_own } }

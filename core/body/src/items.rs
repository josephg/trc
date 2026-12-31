//! What a body is told of the things outside of it: names, signatures, types, traits and impls, as rows. `door.rs` says
//! how it asks for them.

use crate::token::Symbol;
use crate::types::{AssocId, ClosureItem, Ty};
use derust_traits::items::{CoroutineKind, Scheme};
use derust_traits::solve::Own;
use derust_traits::term::{Global, Kind as TermKind};
use std::ops::Range;

pub use derust_traits::heads::Head;
pub use derust_traits::ids::{AdtId, AliasId, ConstId, CrateId, EnvId, FnId, ImplId, TraitId};
pub use derust_traits::items::ParamKind;

id!(ScopeId, BodyId, ModuleId);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Space {
    Types,
    Values,
    Lifetimes,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Def {
    Fn(FnId),
    Adt(AdtId),
    Variant(AdtId, u32),
    Trait(TraitId),
    Const(ConstId),
    Module(ModuleId),
    Alias(AliasId),
    /// A plain type; or `Self` within an impl.
    Type(Scheme),
    /// `Self(..)`: the struct that this type is.
    SelfCtor(Ty),
    /// A lifetime with a name, but for those that a `for<..>` in the body binds.
    Lifetime(Ty),
    /// A parameter of the item, for a type or a constant.
    Param(u32),
    ConstParam(u32),
}

/// Parameters are numbered through: those of the impl or trait first (in a trait, 0 is `Self`), then the item's own.
#[derive(Default, Clone, Debug)]
pub struct Generics {
    /// Lifetimes have numbers, too.
    pub kinds: Box<[ParamKind]>,
    pub outer: usize,
    /// How many at the end stand for `impl Trait` in a parameter.
    pub unnamed: usize,
    pub consts: Box<[ConstParam]>,
}
impl Generics {
    pub fn const_type(&self, param: usize) -> Option<Ty> {
        self.consts.iter().find(|c| c.number as usize == param).map(|c| c.ty)
    }
}
/// The type of a parameter that is a constant, by the number that it has among all. Its lifetimes are erased, as in all
/// types of a body: in the text they can only be `'static`.
#[derive(Clone, Copy, Debug)]
pub struct ConstParam {
    pub number: u32,
    pub ty: Ty,
}
/// Out of the bounds of an item: each constant parameter has one that says its type.
pub fn const_params(terms: &Global, bounds: &[Scheme]) -> Box<[ConstParam]> {
    let type_of = |bound: &Scheme| match (terms.kind(bound.erased), terms.children(bound.erased)) {
        (TermKind::ConstHasType, [param, ty]) => match terms.kind(*param) {
            TermKind::Param(number) => Some(ConstParam { number, ty: *ty }),
            _ => None,
        },
        _ => None,
    };
    bounds.iter().filter_map(type_of).collect()
}

/// How a method takes its receiver, compared with `Self`: a property of its declaration, which no lookup need try out.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Receiver {
    /// It is no method.
    #[default]
    None,
    Value,
    Ref {
        mutable: bool,
    },
    /// `self: Rc<Self>` and the like.
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Container {
    None,
    Impl(ImplId),
    Trait(TraitId),
    Constructor(AdtId, u32),
}

pub struct Func {
    pub name: Symbol,
    pub generics: Generics,
    /// All lifetimes are erased. With them, and with what is demanded of them, they are in `Items::signature`.
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub receiver: Receiver,
    pub container: Container,
    /// The module within which it is visible; none: wherever the trait or type is that it belongs to.
    pub within: Option<ModuleId>,
    pub variadic: bool,
    /// `#[rustc_promotable]`: a call with constants is a constant behind a `&`.
    pub is_promotable: bool,
    /// `#[rustc_legacy_const_generics(..)]`: at these places a call may have its constant arguments among the others.
    pub consts_as_args: Box<[u32]>,
    /// A call needs `unsafe`. One of a fn that is safe but wants features of the processor needs it, too, unless the
    /// caller has them.
    pub is_unsafe: bool,
    pub has_features: bool,
    /// `#[rustc_deprecated_safe_2024]`: until that edition a call without `unsafe` is only advised against.
    pub was_safe: bool,

    /// The feature that a crate must name to use it from outside, also if the attribute stands on its impl or trait.
    pub unstable: Option<Symbol>,
    /// What its use demands, without `T: Sized` and lifetimes; and whose parameters must be `Sized`.
    pub needs: Vec<Scheme>,
    pub sized: Vec<u32>,
}

/// What a fn says of itself with all its lifetimes. Its parameters are all of its text, those of the impl or trait
/// first, and in each of the two lists the lifetimes first: more than `Func::generics` has.
#[derive(Clone, Copy)]
pub struct Said<'a> {
    pub kinds: &'a [ParamKind],
    pub clauses: &'a [Ty],
    /// `Self`
    pub me: Option<Ty>,
    /// In an impl of a trait: that trait for its type.
    pub of: Option<Ty>,
    /// A pointer to it, which binds the lifetimes that each call chooses.
    pub pointer: Ty,
    /// Their names, `None` where one is left out, and those that the pointer does not have. A body has the `n`-th of
    /// these as `Named` with that number behind all parameters.
    pub late: &'a [Option<Symbol>],
    /// Of an `async fn` the type in its text.
    pub gives: Option<Ty>,
    /// Asked for its body: the bounds in scope with their lifetimes.
    pub env: Option<EnvId>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Unit,
    Tuple,
    Named,
}

pub struct Field {
    pub name: Symbol,
    pub ty: Scheme,
    /// As with a function.
    pub within: Option<ModuleId>,
}
pub struct Variant {
    pub name: Symbol,
    pub shape: Shape,
    /// Its number is written.
    pub is_numbered: bool,
    /// `#[non_exhaustive]` in another crate: more fields may come, so nobody makes one or names them all.
    pub is_open: bool,
    pub fields: Vec<Field>,
    pub constructor: Option<FnId>,
}
pub struct Adt {
    pub name: Symbol,
    pub generics: Generics,
    pub is_enum: bool,
    pub is_union: bool,
    /// An enum with `#[non_exhaustive]` in another crate: more variants may come.
    pub is_open: bool,
    /// An enum with `#[non_exhaustive]`, also of this crate. For what a closure takes, it counts as one of several
    /// variants.
    pub is_non_exhaustive: bool,
    pub krate: CrateId,
    pub variants: Vec<Variant>,
    pub needs: Vec<Scheme>,
    /// There is a value of it, whatever its arguments are.
    pub inhabited: bool,
}
pub struct Trait {
    pub name: Symbol,
    pub generics: Generics,
    pub fns: Vec<(Symbol, FnId)>,
    pub consts: Vec<(Symbol, ConstId)>,
    pub assocs: Vec<(Symbol, AssocId)>,
    /// Itself, then all above it, for its own parameters.
    pub supers: Vec<(TraitId, Ty)>,
    /// Those that a `for<..>` stands around, with it: `trait A: for<'a> Fn(&'a u8)`. In `supers` its lifetimes are
    /// erased.
    pub supers_for: Vec<(TraitId, Ty)>,
}
/// An `impl` without a trait.
pub struct Inherent {
    pub generics: Generics,
    pub self_ty: Scheme,
    pub needs: Vec<Scheme>,
    /// `T: 'static`, `'a: 'b`. Those of functions and types are in `Items::signature` and `Items::adt`.
    pub outlives: Vec<Scheme>,
    pub krate: CrateId,
}
pub struct Const {
    pub ty: Scheme,
    pub generics: Generics,
    pub is_static: bool,
    /// `static mut`
    pub is_mut: bool,
    /// Its use needs `unsafe`: `static mut`, or a foreign one that is not said to be safe.
    pub is_unsafe: bool,
    pub container: Container,
    pub within: Option<ModuleId>,
    /// As with a function.
    pub unstable: Option<Symbol>,
}
/// Where in a body a constant without a name stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unnamed {
    /// The length of an array type.
    Length,
    /// That in `[x; n]`. It may name type parameters, if its value does not depend on them.
    Repeat,
    /// An argument of a type or fn: in braces, a literal or a name.
    Argument,
}
/// What a constant is worth, as far as a pattern with its name can tell. rustc: `ValTree`.
#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    /// Of an integer, `bool` or `char`, in the order of the type's values: those of `u128` are moved down by half, as
    /// not all of them are an `i128`.
    Number(i128),
    /// A tuple or struct with its fields, or a reference with what it leads to.
    One(Vec<Value>),
    Variant(u32, Vec<Value>),
    Elements(Vec<Value>),
    /// A text, a float, a pointer: something that patterns can't list.
    Other,
    /// It lies in a static that the program or somebody else may change.
    Changeable,
}
/// What the value of a constant has in it. rustc: `mir_const_qualif`, by the constant's own body.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Qualities {
    /// Something that can be changed behind a `&`.
    pub cell: bool,
    pub drops: bool,
}
impl Qualities {
    pub fn and(self, other: Qualities) -> Qualities {
        Qualities { cell: self.cell || other.cell, drops: self.drops || other.drops }
    }
}
pub struct Alias {
    pub ty: Scheme,
    pub generics: Generics,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner {
    Fn,
    Const,
}

/// Something that a method or a path may mean, found by the head of a type and a name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Member {
    Fn(FnId),
    Const(ConstId),
}

pub struct Body {
    pub owner: Owner,
    /// An `unsafe fn`, or for the lab nobody knows: nothing in it needs `unsafe { .. }`.
    pub is_unsafe: bool,
    pub scope: ScopeId,
    pub toks: Range<u32>,
    pub params: Vec<Param>,
    pub ret: Scheme,
    /// Of a fn that is all a coroutine: which kind, and the type of the value of an `async` one, or of what the others
    /// give each time. `ret` is that of the coroutine.
    pub coroutine: Option<(CoroutineKind, Scheme)>,
    pub env: EnvId,
    /// What its item demands of lifetimes, which `env` leaves out.
    pub outlives: Vec<Scheme>,
    pub generics: Generics,
    /// In an impl of a trait: that trait for this type.
    pub own_trait: Option<(TraitId, Ty)>,
    /// The opaque types whose hidden type it tells, and its coroutines.
    pub own: Vec<Own>,
    /// Those of them that an alias without parameters names: they may stand anywhere in the body.
    pub aliases: Vec<Ty>,
    /// By where their text begins.
    pub closures: Vec<(u32, ClosureItem)>,
}
pub struct Param {
    pub pattern: Range<u32>,
    pub ty: Scheme,
}

macro_rules! lang {
    (traits { $($trait_:ident: $trait_path:literal,)* } types { $($adt:ident: $adt_path:literal,)* }
     of_alloc { $($above:ident: $above_path:literal,)* }) => {
        /// The items that the language itself knows.
        #[derive(Clone, Copy, Debug)]
        pub struct Lang {
            $(pub $trait_: TraitId,)*
            $(pub $adt: AdtId,)*
            $(pub $above: Option<AdtId>,)*
        }
        impl Lang {
            /// Finds them by where they stand. `Err`: the one that is not there. Those of alloc may be missing: core
            /// itself is read without them.
            pub fn by_path(find: impl Fn(&str) -> Option<u32>) -> Result<Lang, &'static str> {
                Ok(Lang {
                    $($trait_: TraitId(find($trait_path).ok_or($trait_path)?),)*
                    $($adt: AdtId(find($adt_path).ok_or($adt_path)?),)*
                    $($above: find($above_path).map(AdtId),)*
                })
            }
        }
    };
}

lang! {
    traits {
        copy: "core::marker::Copy",
        clone: "core::clone::Clone",
        drop: "core::ops::drop::Drop",
        default: "core::default::Default",
        from: "core::convert::From",
        deref: "core::ops::deref::Deref",
        deref_mut: "core::ops::deref::DerefMut",
        index: "core::ops::index::Index",
        index_mut: "core::ops::index::IndexMut",
        fn_once: "core::ops::function::FnOnce",
        fn_mut: "core::ops::function::FnMut",
        fn_: "core::ops::function::Fn",
        iterator: "core::iter::traits::iterator::Iterator",
        into_iterator: "core::iter::traits::collect::IntoIterator",
        eq: "core::cmp::PartialEq",
        ord: "core::cmp::PartialOrd",
        neg: "core::ops::arith::Neg",
        not: "core::ops::bit::Not",
        add: "core::ops::arith::Add",
        sub: "core::ops::arith::Sub",
        mul: "core::ops::arith::Mul",
        div: "core::ops::arith::Div",
        rem: "core::ops::arith::Rem",
        bit_and: "core::ops::bit::BitAnd",
        bit_or: "core::ops::bit::BitOr",
        bit_xor: "core::ops::bit::BitXor",
        shl: "core::ops::bit::Shl",
        shr: "core::ops::bit::Shr",
        add_assign: "core::ops::arith::AddAssign",
        sub_assign: "core::ops::arith::SubAssign",
        mul_assign: "core::ops::arith::MulAssign",
        div_assign: "core::ops::arith::DivAssign",
        rem_assign: "core::ops::arith::RemAssign",
        bit_and_assign: "core::ops::bit::BitAndAssign",
        bit_or_assign: "core::ops::bit::BitOrAssign",
        bit_xor_assign: "core::ops::bit::BitXorAssign",
        shl_assign: "core::ops::bit::ShlAssign",
        shr_assign: "core::ops::bit::ShrAssign",
        try_: "core::ops::try_trait::Try",
        from_residual: "core::ops::try_trait::FromResidual",
        residual: "core::ops::try_trait::Residual",
        sized: "core::marker::Sized",
        unsize: "core::marker::Unsize",
        coerce_unsized: "core::ops::unsize::CoerceUnsized",
        async_fn: "core::ops::async_function::AsyncFn",
        async_fn_mut: "core::ops::async_function::AsyncFnMut",
        async_fn_once: "core::ops::async_function::AsyncFnOnce",
        future: "core::future::future::Future",
        into_future: "core::future::into_future::IntoFuture",
        display: "core::fmt::Display",
        debug: "core::fmt::Debug",
        lower_hex: "core::fmt::LowerHex",
        upper_hex: "core::fmt::UpperHex",
        octal: "core::fmt::Octal",
        binary: "core::fmt::Binary",
        pointer: "core::fmt::Pointer",
        lower_exp: "core::fmt::LowerExp",
        upper_exp: "core::fmt::UpperExp",
    }
    types {
        option: "core::option::Option",
        result: "core::result::Result",
        arguments: "core::fmt::Arguments",
        argument: "core::fmt::rt::Argument",
        c_str: "core::ffi::c_str::CStr",
        range: "core::ops::range::Range",
        range_inclusive: "core::ops::range::RangeInclusive",
        range_from: "core::ops::range::RangeFrom",
        range_to: "core::ops::range::RangeTo",
        range_to_inclusive: "core::ops::range::RangeToInclusive",
        range_full: "core::ops::range::RangeFull",
        manually_drop: "core::mem::manually_drop::ManuallyDrop",
        phantom: "core::marker::PhantomData",
        unsafe_cell: "core::cell::UnsafeCell",
        control_flow: "core::ops::control_flow::ControlFlow",
        coroutine_state: "core::ops::coroutine::CoroutineState",
        poll: "core::task::poll::Poll",
        context: "core::task::wake::Context",
        pin: "core::pin::Pin",
    }
    of_alloc {
        box_: "alloc::boxed::Box",
        vec: "alloc::vec::Vec",
        string: "alloc::string::String",
    }
}

//! Everything outside of a body: names, signatures, types, traits and impls, from the files of `dump/`. It is not
//! changed while bodies are checked; what grows meanwhile are the solver's terms and answers.

use crate::token::{Symbol, Symbols, Tok};
use crate::types::{AssocId, IntTy, Ty, D};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::{Deref, Range};
use traits::env::EnvId;
use traits::term::{Global, K};
use traits::world::{ByItem, Sch};

id!(ScopeId, BodyId, FnId, AdtId, TraitId, ImplId, ConstId);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Space {
    Types,
    Values,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Def {
    Fn(FnId),
    Adt(AdtId),
    Variant(AdtId, u32),
    Trait(TraitId),
    Const(ConstId),
    Module(D),
    Alias(D),
    /// A plain type; or `Self` within an impl.
    Type(Ty),
    /// `Self(..)`: the struct that this type is.
    SelfCtor(Ty),
    /// A parameter of the item, for a type or a constant.
    Param(u32),
    ConstParam(u32),
}

/// The outermost part of a type, by which inherent impls are kept.
pub type Head = K;

/// Parameters are numbered through: those of the impl or trait first (in a trait, 0 is `Self`), then the item's own.
#[derive(Default, Debug)]
pub struct Generics {
    /// `r`, `t` or `c` for each: lifetimes have numbers, too.
    pub kinds: Box<[u8]>,
    pub outer: usize,
    /// How many at the end stand for `impl Trait` in a parameter.
    pub unnamed: usize,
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
    /// Free lifetimes are erased.
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub receiver: Receiver,
    pub container: Container,
    pub public: bool,
    pub variadic: bool,
    /// What its use demands, without `T: Sized` and lifetimes; and whose parameters must be `Sized`.
    pub needs: Vec<Sch>,
    pub sized: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Unit,
    Tuple,
    Named,
}

pub struct Field {
    pub name: Symbol,
    pub ty: Ty,
    pub public: bool,
}
pub struct Variant {
    pub name: Symbol,
    pub shape: Shape,
    pub fields: Vec<Field>,
    pub constructor: Option<FnId>,
}
pub struct Adt {
    pub name: Symbol,
    pub generics: Generics,
    pub is_enum: bool,
    pub is_union: bool,
    pub krate: u32,
    pub variants: Vec<Variant>,
    pub needs: Vec<Sch>,
    /// there is a value of it, whatever its arguments are
    pub inhabited: bool,
}
pub struct Trait {
    pub name: Symbol,
    pub generics: Generics,
    pub fns: Vec<(Symbol, FnId)>,
    pub consts: Vec<(Symbol, ConstId)>,
    pub assocs: Vec<(Symbol, AssocId)>,
    /// itself, then all above it, for its own parameters
    pub supers: Vec<(TraitId, Ty)>,
}
pub struct Inherent {
    pub generics: Generics,
    pub self_ty: Ty,
    pub needs: Vec<Sch>,
    pub krate: u32,
}
pub struct Const {
    pub ty: Ty,
    pub generics: Generics,
    pub is_static: bool,
    pub container: Container,
}
pub struct Alias {
    pub ty: Ty,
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
    pub d: D,
    pub owner: Owner,
    pub scope: ScopeId,
    pub toks: Range<u32>,
    pub params: Vec<Param>,
    pub ret: Ty,
    pub env: EnvId,
    pub generics: Generics,
    /// In an impl of a trait: that trait for this type.
    pub own_trait: Option<(TraitId, Ty)>,
    /// The opaque types whose hidden type it tells.
    pub own: Vec<D>,
    /// The types of constant parameters.
    pub const_params: Vec<(u32, Ty)>,
    /// By where their text begins.
    pub closures: Vec<(u32, D)>,
}
pub struct Param {
    pub pattern: Range<u32>,
    pub ty: Ty,
}

#[derive(Default)]
pub struct Scope {
    pub parent: Option<ScopeId>,
    pub names: FxHashMap<(Space, Symbol), Def>,
    /// The traits in scope that have an item of this name.
    pub traits: FxHashMap<Symbol, Vec<TraitId>>,
}

macro_rules! lang {
    (traits: $($t:ident $tn:literal)*; adts: $($a:ident $an:literal)*;) => {
        /// The items that the language itself knows.
        #[derive(Clone, Copy, Debug)]
        pub struct Lang { $(pub $t: TraitId,)* $(pub $a: AdtId,)* }
        impl Lang {
            pub(crate) fn find(def: impl Fn(&str) -> Option<D>) -> Result<Lang, String> {
                Ok(Lang {
                    $($t: TraitId(def($tn).ok_or(concat!("no trait ", $tn))?.0),)*
                    $($a: AdtId(def($an).ok_or(concat!("no type ", $an))?.0),)*
                })
            }
        }
    };
}

lang! {
    traits:
        copy "core::marker::Copy" clone "core::clone::Clone" drop "core::ops::drop::Drop" default "core::default::Default" from
            "core::convert::From"
        deref "core::ops::deref::Deref" deref_mut "core::ops::deref::DerefMut" index "core::ops::index::Index" index_mut
            "core::ops::index::IndexMut"
        fn_once "core::ops::function::FnOnce" fn_mut "core::ops::function::FnMut" fn_ "core::ops::function::Fn" iterator
            "core::iter::traits::iterator::Iterator" into_iterator
            "core::iter::traits::collect::IntoIterator"
        eq "core::cmp::PartialEq" ord "core::cmp::PartialOrd" neg "core::ops::arith::Neg" not "core::ops::bit::Not"
        add "core::ops::arith::Add" sub "core::ops::arith::Sub" mul "core::ops::arith::Mul" div "core::ops::arith::Div" rem
            "core::ops::arith::Rem"
        bit_and "core::ops::bit::BitAnd" bit_or "core::ops::bit::BitOr" bit_xor "core::ops::bit::BitXor" shl
            "core::ops::bit::Shl" shr
            "core::ops::bit::Shr"
        add_assign "core::ops::arith::AddAssign" sub_assign "core::ops::arith::SubAssign" mul_assign
            "core::ops::arith::MulAssign" div_assign
            "core::ops::arith::DivAssign" rem_assign
            "core::ops::arith::RemAssign"
        bit_and_assign "core::ops::bit::BitAndAssign" bit_or_assign "core::ops::bit::BitOrAssign" bit_xor_assign
            "core::ops::bit::BitXorAssign"
        shl_assign "core::ops::bit::ShlAssign" shr_assign "core::ops::bit::ShrAssign"
        try_ "core::ops::try_trait::Try" from_residual "core::ops::try_trait::FromResidual" sized "core::marker::Sized" unsize
            "core::marker::Unsize" coerce_unsized
            "core::ops::unsize::CoerceUnsized"
        display "core::fmt::Display" debug "core::fmt::Debug" lower_hex "core::fmt::LowerHex" upper_hex
            "core::fmt::UpperHex" octal
            "core::fmt::Octal" binary
            "core::fmt::Binary" pointer
            "core::fmt::Pointer" lower_exp
            "core::fmt::LowerExp" upper_exp
            "core::fmt::UpperExp";
    adts:
        box_ "alloc::boxed::Box" option "core::option::Option" result "core::result::Result" vec "alloc::vec::Vec" string
            "alloc::string::String" arguments
            "core::fmt::Arguments"
        range "core::ops::range::Range" range_inclusive "core::ops::range::RangeInclusive" range_from
            "core::ops::range::RangeFrom" range_to
            "core::ops::range::RangeTo" range_to_inclusive
            "core::ops::range::RangeToInclusive" range_full
            "core::ops::range::RangeFull"
        manually_drop "core::mem::manually_drop::ManuallyDrop" phantom "core::marker::PhantomData" control_flow
            "core::ops::control_flow::ControlFlow";
}

/// One thing that a body asked. A body lists all it relied on, those answered with "nothing" included.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Question {
    Name(ScopeId, Space, Symbol),
    Within(D, Space, Symbol),
    Fn(FnId),
    Adt(AdtId),
    Trait(TraitId),
    Const(ConstId),
    Inherent(Head, Symbol),
    TraitsWith(ScopeId, Symbol),
    /// An answer of the solver: its number.
    Answer(u32),
    /// The impls of a trait, for a question that was tried and came to nothing.
    Impls(TraitId),
}

pub struct World {
    /// What the solver knows.
    pub w: traits::world::World,
    pub text: String,
    pub symbols: Symbols,
    pub lang: Lang,
    pub krate: u32,
    pub sees: Vec<bool>,
    pub toks: Vec<Tok>,
    pub scopes: Vec<Scope>,
    pub modules: FxHashMap<(D, Space, Symbol), Def>,
    pub bodies: Vec<Body>,
    pub fns: ByItem<Func>,
    pub adts: ByItem<Adt>,
    pub traits: ByItem<Trait>,
    pub inherents: ByItem<Inherent>,
    pub consts: ByItem<Const>,
    pub aliases: ByItem<Alias>,
    pub inherent: FxHashMap<(Head, Symbol), Vec<Member>>,
    /// Names of methods that take `Self` in a way of their own, as `self: Rc<Self>`: a type may have such a method for
    /// the sake of what it leads to.
    pub odd_methods: FxHashSet<Symbol>,
    /// What a parameter is if it is left out.
    pub defaults: FxHashMap<(D, u32), Ty>,
    pub lengths: Vec<Ty>,
    pub edition: u32,
}
/// Of the solver's world, terms and items are used as they are there.
impl Deref for World {
    type Target = traits::world::World;
    fn deref(&self) -> &Self::Target {
        &self.w
    }
}

impl World {
    pub fn global(&self) -> &Global {
        &self.w.g
    }
    pub fn plain_int(&self, int: IntTy) -> Ty {
        self.w.prims[int.prim() as usize]
    }
    pub fn bodies(&self) -> impl ExactSizeIterator<Item = BodyId> + use<> {
        (0..self.bodies.len()).map(BodyId::new)
    }
    pub fn body(&self, body: BodyId) -> &Body {
        &self.bodies[body.index()]
    }
    pub fn toks(&self, range: &Range<u32>) -> &[Tok] {
        &self.toks[range.start as usize..range.end as usize]
    }
    pub fn text(&self, sym: Symbol) -> &str {
        self.symbols.text(sym)
    }

    // The questions. Each has a `Question` of the same name.

    /// What a name means in this scope and those around it, locals aside.
    pub fn name(&self, scope: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        self.up(scope).find_map(|scope| scope.names.get(&(space, name)).copied())
    }
    /// For `module::name`.
    pub fn within(&self, module: D, space: Space, name: Symbol) -> Option<Def> {
        self.modules.get(&(module, space, name)).copied()
    }
    pub fn func(&self, id: FnId) -> &Func {
        &self.fns[&D(id.0)]
    }
    pub fn adt(&self, id: AdtId) -> &Adt {
        &self.adts[&D(id.0)]
    }
    pub fn trait_(&self, id: TraitId) -> &Trait {
        &self.traits[&D(id.0)]
    }
    pub fn const_(&self, id: ConstId) -> &Const {
        &self.consts[&D(id.0)]
    }
    pub fn inherent(&self, head: Head, name: Symbol) -> &[Member] {
        self.inherent.get(&(head, name)).map_or(&[], |v| v)
    }
    pub fn traits_with(&self, scope: ScopeId, name: Symbol) -> &[TraitId] {
        self.up(scope).find_map(|scope| scope.traits.get(&name)).map_or(&[], |v| v)
    }

    /// The associated type `name` of a trait or of one above it: with the goal of the trait that has it, for the
    /// parameters of `of`.
    pub fn assoc_named(&self, of: TraitId, name: Symbol) -> Option<(AssocId, Ty)> {
        self.trait_(of).supers.iter().find_map(|(sup, goal)| {
            self.traits
                .get(&D(sup.0))?
                .assocs
                .iter()
                .find(|a| a.0 == name)
                .map(|a| (a.1, *goal))
        })
    }
    pub fn assoc_trait(&self, id: AssocId) -> TraitId {
        TraitId(self.w.assocs[&D(id.0)].of.0)
    }
    fn up(&self, scope: ScopeId) -> impl Iterator<Item = &Scope> {
        std::iter::successors(Some(&self.scopes[scope.index()]), |s| s.parent.map(|p| &self.scopes[p.index()]))
    }
}

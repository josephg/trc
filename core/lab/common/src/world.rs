//! Everything outside of a body: names, signatures, types, traits and impls. Filled before the first body is checked,
//! and never changed after that. `World` answers with what is *declared*; it infers, selects and proves nothing.

use crate::macros::Macro;
use crate::token::{Source, Symbol, Symbols, Tok};
use crate::types::{AssocId, IntTy, Ty, TyKind, Types, Tys};
use rustc_hash::FxHashMap;
use std::ops::Range;

pub use crate::fill::LIBRARY;

id!(ScopeId, BodyId, FnId, AdtId, TraitId, ImplId, ConstId, MacroId);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Space { Types, Values, Macros }

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Def {
    Fn(FnId),
    Adt(AdtId),
    /// In both spaces, whatever its shape.
    Variant(AdtId, u32),
    Trait(TraitId),
    Const(ConstId),
    Module(ScopeId),
    Macro(MacroId),
    /// A type parameter, by its number.
    Param(u32),
}

/// The outermost part of a type, by which impls and methods are kept.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Head {
    Bool, Char, Str, Never, Array, Slice, FnPtr, FnDef, Closure, Param,
    Ref { mutable: bool },
    Int(IntTy),
    Tuple(u32),
    Adt(AdtId),
    Dyn(TraitId),
}

/// What must hold for type parameters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bound {
    /// `args[0]: Trait<args[1..]>`
    Trait(TraitId, Tys),
    /// `<args[0] as Trait<args[1..]>>::Name == ty`
    Assoc(AssocId, Tys, Ty),
}

/// Parameters are numbered through: those of the impl or trait first (in a trait, 0 is `Self`), then the item's own.
#[derive(Clone, Default, Debug)]
pub struct Generics {
    pub names: Vec<Symbol>,
    /// How many come from the impl or trait around the item.
    pub outer: usize,
    /// How many at the end stand for `impl Trait` in a parameter, so cannot be written by a caller.
    pub unnamed: usize,
    /// `<Rhs = Self>`, by number.
    pub defaults: Vec<Option<Ty>>,
    /// As declared, with those of the impl or trait around the item. `Sized` is not looked at anywhere.
    pub bounds: Vec<Bound>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Container {
    None,
    Impl(ImplId),
    Trait(TraitId),
    /// It is the constructor of a struct or variant with `(..)`, used like a function: `.map(Some)`.
    Constructor(AdtId, u32),
}

pub struct Param {
    /// Tokens of the pattern. For `&self` it is `self`, for `mut self` both words.
    pub pattern: Range<u32>,
    pub ty: Ty,
}

pub struct Func {
    pub name: Symbol,
    pub generics: Generics,
    pub params: Vec<Param>,
    pub ret: Ty,
    /// It can be called as a method: the first parameter is `self`.
    pub has_self: bool,
    pub container: Container,
    /// `None`: a function of the library, or one that a trait only declares.
    pub body: Option<BodyId>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape { Unit, Tuple, Named }

pub struct Field { pub name: Symbol, pub ty: Ty }

pub struct Variant {
    pub name: Symbol,
    pub shape: Shape,
    pub fields: Vec<Field>,
    /// For `Shape::Tuple`: what its name is as a value. A direct call `Some(x)` is `Op::Make`.
    pub constructor: Option<FnId>,
}

pub struct Adt {
    pub name: Symbol,
    pub generics: Generics,
    pub is_enum: bool,
    /// One for a struct.
    pub variants: Vec<Variant>,
}

pub struct Trait {
    pub name: Symbol,
    pub generics: Generics,
    pub fns: Vec<FnId>,
    pub assocs: Vec<AssocId>,
    /// Supertraits and theirs, for the trait's own parameters.
    pub supers: Vec<Bound>,
}

pub struct Impl {
    pub generics: Generics,
    pub self_ty: Ty,
    /// Arguments with `Self` first.
    pub of: Option<(TraitId, Tys)>,
    pub fns: Vec<FnId>,
    pub assocs: Vec<(AssocId, Ty)>,
    /// From `#[derive]`: it has no functions to look at.
    pub derived: bool,
}

pub struct Const { pub name: Symbol, pub ty: Ty, pub body: Option<BodyId> }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner { Fn(FnId), Const(ConstId) }

pub struct Body {
    pub owner: Owner,
    /// What names mean in it: type parameters, `Self`, then what is around it.
    pub scope: ScopeId,
    /// A block with its brackets, or the expression of a constant.
    pub toks: Range<u32>,
}

#[derive(Default)]
pub(crate) struct Scope {
    pub parent: Option<ScopeId>,
    pub names: FxHashMap<(Space, Symbol), Def>,
    pub self_ty: Option<Ty>,
    pub bounds: Vec<Bound>,
    /// Methods of traits by name, with those of the scopes around. `None`: no trait here, look in the parent.
    pub methods: Option<FxHashMap<Symbol, Vec<FnId>>>,
    /// Its name, for the text of a question.
    pub path: String,
}

macro_rules! lang {
    (traits: $($t:ident $tn:literal)*; adts: $($a:ident $an:literal)*;) => {
        /// The items of the library that the language itself knows.
        #[derive(Clone, Copy, Debug)]
        pub struct Lang { $(pub $t: TraitId,)* $(pub $a: AdtId,)* }
        impl Lang {
            /// Until the library is read.
            pub(crate) const UNSET: Lang = Lang { $($t: TraitId(0),)* $($a: AdtId(0),)* };
            pub(crate) fn find(def: impl Fn(&str) -> Option<Def>) -> Result<Lang, String> {
                Ok(Lang {
                    $($t: match def($tn) { Some(Def::Trait(id)) => id, _ => return Err(format!("no trait {}", $tn)) },)*
                    $($a: match def($an) { Some(Def::Adt(id)) => id, _ => return Err(format!("no type {}", $an)) },)*
                })
            }
        }
    };
}

lang! {
    traits:
        copy "Copy" clone "Clone" drop "Drop" default "Default" from "From"
        deref "Deref" deref_mut "DerefMut" index "Index" index_mut "IndexMut"
        fn_once "FnOnce" fn_mut "FnMut" fn_ "Fn" iterator "Iterator" into_iterator "IntoIterator"
        eq "PartialEq" ord "PartialOrd" neg "Neg" not "Not"
        add "Add" sub "Sub" mul "Mul" div "Div" rem "Rem" bit_and "BitAnd" bit_or "BitOr" bit_xor "BitXor" shl "Shl" shr "Shr"
        add_assign "AddAssign" sub_assign "SubAssign" mul_assign "MulAssign" div_assign "DivAssign" rem_assign "RemAssign"
        bit_and_assign "BitAndAssign" bit_or_assign "BitOrAssign" bit_xor_assign "BitXorAssign"
        shl_assign "ShlAssign" shr_assign "ShrAssign"
        try_ "Try" from_residual "FromResidual";
    adts:
        box_ "Box" option "Option" result "Result" vec "Vec" string "String"
        range "Range" range_inclusive "RangeInclusive" range_from "RangeFrom" range_to "RangeTo" range_full "RangeFull" control_flow "ControlFlow";
}

/// One thing that a body asked. A body lists all it relied on, those answered with "nothing" included.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Question {
    Name(ScopeId, Space, Symbol),
    BlockScope(BodyId, u32),
    Bounds(ScopeId),
    Fn(FnId),
    Adt(AdtId),
    Trait(TraitId),
    Impl(ImplId),
    Const(ConstId),
    Macro(MacroId),
    Inherent(Head, Symbol),
    TraitFns(ScopeId, Symbol),
    Impls(TraitId, Option<Head>),
}

pub struct World {
    pub source: Source,
    pub symbols: Symbols,
    pub lang: Lang,
    /// So many types are the library's.
    pub library_adts: usize,
    /// The same for fns and traits.
    pub library_fns: usize,
    pub library_traits: usize,
    pub(crate) toks: Vec<Tok>,
    pub(crate) types: Types,
    pub(crate) scopes: Vec<Scope>,
    pub(crate) bodies: Vec<Body>,
    pub(crate) fns: Vec<Func>,
    pub(crate) adts: Vec<Adt>,
    pub(crate) traits: Vec<Trait>,
    pub(crate) impls: Vec<Impl>,
    pub(crate) consts: Vec<Const>,
    pub(crate) macros: Vec<Macro>,
    pub(crate) assocs: Vec<(TraitId, Symbol)>,
    pub(crate) block_scopes: FxHashMap<u32, ScopeId>,
    pub(crate) inherent: FxHashMap<(Head, Symbol), Vec<FnId>>,
    pub(crate) impls_of: FxHashMap<TraitId, Vec<ImplId>>,
    pub(crate) impls_by_head: FxHashMap<(TraitId, Head), Vec<ImplId>>,
    pub(crate) blanket: FxHashMap<TraitId, Vec<ImplId>>,
}

#[cfg(feature = "count")]
mod count {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const KINDS: [&str; 12] = ["name", "block scope", "bounds", "fn", "adt", "trait", "impl", "const", "macro", "inherent", "trait fns", "impls"];
    pub static ASKED: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];
    pub fn add(kind: usize) { ASKED[kind].fetch_add(1, Relaxed); }
}
#[cfg(not(feature = "count"))]
mod count {
    #[inline(always)]
    pub fn add(_: usize) {}
}

/// Questions put to the tables since the last call, by kind. Empty without the feature `count`.
pub fn take_counts() -> Vec<(&'static str, u64)> {
    #[cfg(feature = "count")]
    return count::KINDS.into_iter().zip(count::ASKED.iter().map(|n| n.swap(0, std::sync::atomic::Ordering::Relaxed))).collect();
    #[cfg(not(feature = "count"))]
    Vec::new()
}

impl World {
    /// All bodies of the case, in the order of the text. The library has none.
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
    /// Types that signatures name. A lookup needs no lock.
    pub fn types(&self) -> &Types {
        &self.types
    }

    // The questions. Each has a `Question` of the same name.

    /// What a name means in this scope and those around it, locals aside. The library is outermost.
    pub fn name(&self, scope: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        count::add(0);
        self.up(scope).find_map(|scope| scope.names.get(&(space, name)).copied())
    }
    /// The scope of a block that has items, by the place of its `{` in the tokens of the body (0 is the body's own).
    /// Its items win over all locals outside of the block, also above their text. Those that a macro gives are in it.
    /// Blocks that a macro writes are not in the tables; cases have no items there.
    pub fn block_scope(&self, body: BodyId, open: u32) -> Option<ScopeId> {
        count::add(1);
        self.block_scopes.get(&(self.body(body).toks.start + open)).copied()
    }
    /// What holds for the type parameters in this scope, supertraits included.
    pub fn bounds(&self, scope: ScopeId) -> &[Bound] {
        count::add(2);
        self.up(scope).find(|s| !s.bounds.is_empty()).map_or(&[], |s| &s.bounds)
    }
    pub fn func(&self, id: FnId) -> &Func {
        count::add(3);
        &self.fns[id.index()]
    }
    pub fn adt(&self, id: AdtId) -> &Adt {
        count::add(4);
        &self.adts[id.index()]
    }
    pub fn trait_(&self, id: TraitId) -> &Trait {
        count::add(5);
        &self.traits[id.index()]
    }
    pub fn impl_(&self, id: ImplId) -> &Impl {
        count::add(6);
        &self.impls[id.index()]
    }
    pub fn const_(&self, id: ConstId) -> &Const {
        count::add(7);
        &self.consts[id.index()]
    }
    pub fn macro_(&self, id: MacroId) -> &Macro {
        count::add(8);
        &self.macros[id.index()]
    }
    /// Functions of this name in inherent impls for types with this head. The impl's own type may be narrower.
    pub fn inherent(&self, head: Head, name: Symbol) -> &[FnId] {
        count::add(9);
        self.inherent.get(&(head, name)).map_or(&[], |v| v)
    }
    /// Functions of this name in all traits that are in scope.
    pub fn trait_fns(&self, scope: ScopeId, name: Symbol) -> &[FnId] {
        count::add(10);
        self.up(scope).find_map(|scope| scope.methods.as_ref()).and_then(|m| m.get(&name)).map_or(&[], |v| v)
    }
    /// Impls of a trait whose `Self` may have this head, those for any `T` included; all, if the head is not known.
    /// What the language gives without an impl is in the README ("Impls without a text").
    pub fn impls(&self, of: TraitId, head: Option<Head>) -> &[ImplId] {
        count::add(11);
        match head {
            None => self.impls_of.get(&of),
            Some(head) => self.impls_by_head.get(&(of, head)).or_else(|| self.blanket.get(&of)),
        }
        .map_or(&[], |v| v)
    }

    // For tools: all there is.

    pub fn all_fns(&self) -> impl Iterator<Item = FnId> + use<> {
        (0..self.fns.len()).map(FnId::new)
    }
    pub fn all_adts(&self) -> impl Iterator<Item = AdtId> + use<> {
        (0..self.adts.len()).map(AdtId::new)
    }
    pub fn all_traits(&self) -> impl Iterator<Item = TraitId> + use<> {
        (0..self.traits.len()).map(TraitId::new)
    }
    pub fn all_consts(&self) -> impl Iterator<Item = ConstId> + use<> {
        (0..self.consts.len()).map(ConstId::new)
    }

    // Parts of names. Not questions: an id has them for good.

    /// `Self` in this scope.
    pub fn self_ty(&self, scope: ScopeId) -> Option<Ty> {
        self.up(scope).find_map(|scope| scope.self_ty)
    }
    pub fn assoc(&self, id: AssocId) -> (TraitId, Symbol) {
        self.assocs[id.index()]
    }
    /// Only what is in this module itself: for `module::name`.
    pub fn name_in(&self, scope: ScopeId, space: Space, name: Symbol) -> Option<Def> {
        count::add(0);
        self.scopes[scope.index()].names.get(&(space, name)).copied()
    }
    /// The associated type `name` of a trait or its supertraits, with the arguments of the trait that has it.
    /// `args` are those of `of`, but the result counts for the trait's own parameters: substitute.
    pub fn assoc_named(&self, of: TraitId, name: Symbol) -> Option<(AssocId, Option<Tys>)> {
        let own = |id: TraitId| self.traits[id.index()].assocs.iter().copied().find(|a| self.assoc(*a).1 == name);
        own(of).map(|assoc| (assoc, None)).or_else(|| {
            self.traits[of.index()].supers.iter().find_map(|bound| match *bound {
                Bound::Trait(sup, args) => own(sup).map(|assoc| (assoc, Some(args))),
                Bound::Assoc(..) => None,
            })
        })
    }
    pub fn head(&self, kind: TyKind) -> Option<Head> {
        Some(match kind {
            TyKind::Bool => Head::Bool,
            TyKind::Char => Head::Char,
            TyKind::Str => Head::Str,
            TyKind::Never => Head::Never,
            TyKind::Int(int) => Head::Int(int),
            TyKind::Tuple(tys) => Head::Tuple(tys.len),
            TyKind::Array(..) => Head::Array,
            TyKind::Slice(_) => Head::Slice,
            TyKind::Ref { mutable, .. } => Head::Ref { mutable },
            TyKind::Adt(adt, _) => Head::Adt(adt),
            TyKind::Param(_) | TyKind::Assoc(..) => Head::Param,
            TyKind::FnDef(..) => Head::FnDef,
            TyKind::FnPtr(_) => Head::FnPtr,
            TyKind::Closure(_) => Head::Closure,
            TyKind::Dyn(of, _) => Head::Dyn(of),
            TyKind::Error | TyKind::Var(_) => return None,
        })
    }
    /// `push`, or `Trait::name` for a function that a trait declares.
    pub fn fn_name(&self, id: FnId) -> String {
        let func = &self.fns[id.index()];
        match func.container {
            Container::Trait(of) => format!("{}::{}", self.text(self.traits[of.index()].name), self.text(func.name)),
            _ => self.text(func.name).to_string(),
        }
    }

    pub(crate) fn up(&self, scope: ScopeId) -> impl Iterator<Item = &Scope> {
        std::iter::successors(Some(&self.scopes[scope.index()]), |s| s.parent.map(|p| &self.scopes[p.index()]))
    }
}

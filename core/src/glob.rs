//! `G`, the tables of the whole program, and what is in them. They are written in serial phases or under a lock, and
//! then read by all threads without one.
//!
//! A thing is a number: its index in the table of its kind. Most tables are indexed by a type of their own, see
//! `keys!`, so none of them is read with the number of something else. Modules, instances, objects, scopes and symbols
//! are still `u32`. What there is:
//!
//! | Table in `G`                       | Row        | Its number is in |
//! |------------------------------------|------------|------------------|
//! | `tys`                              | `Tk`       | `Ty::base`       |
//! | `modules`                          | `Module`   | `Def`, `module`, `vis` (0: visible everywhere), `parent` |
//! | `adts` structs, enums, unions      | `Adt`      | `Def`, `Tk::Struct`, `Enum`, `App`, `Variant::adt` |
//! | `variants`, `fields`               |            | `Def`; `Adt::variants` and `fields` are where a run begins |
//! | `fns`                              | `Func`     | `Def`, `Tk::FnDef`, `Instance::f`, `CodeRef` |
//! | `consts` and statics               | `Konst`    | `Def`, `KInst::c`, `Obj::own` |
//! | `aliases`, `traits`                |            | `Def`; of a trait also `Bound::tr`, `Func::home`  |
//! | `atys` associated and opaque types | `AType`    | `Def`, `Tk::Proj` |
//! | `bounds`                           | `Bound`    | `b0` and `nb` of an item: a run |
//! | `impls`, of any kind, in the text  | `Impl`     | `Func::imp`, by `G::impl_at` |
//! | `timpls`, of traits                | `TImpl`    | `Impl::id`, `Chosen::im`, `Func::home`               |
//! | `insts` fns for certain types      | `Instance` | `CodeRef`, index of `pbatch` |
//! | `kinsts` constants likewise        | `KInst`    | `kmap` |
//! | `clos` closures                    | `Clo`      | `Tk::Closure`, `Instance::f` |
//! | `objs` bytes in the program        | `Obj`      | `obj` (0: none), `Obj::relocs`, `Reloc::target` with `ROBJ` |
//! | `tylist` lists of types            | `Ty`       | `Tk::Tuple` and `App`: a `List` |
//!
//! Two more are places and not rows: a token (`tok`, `sig`, `body`, `gt`: a position in `toks`, 0 is none), and a
//! symbol (`name`, `sym`: a name in `syms`).
//!
//! Many numbers have something in their upper bits:
//! - `Ty`: the lower 23 bits are the index, `LOCAL` marks one of the body that is being checked, and above are two
//!   levels of pointers, see types.rs. It is a type of its own, which is asked by methods. `G::tys[t]` is only right
//!   without these: `mods(t) == 0`, or `g.base(t)`;
//! - `Len`: the length of an array type, a number or the type that stands for it, see types.rs;
//! - `Def`: the kind in the upper 4 bits (`d`, `dk`), the index below (`di`). It is a type of its own;
//! - `CodeRef`, what a call or a pointer to a fn refers to: a fn or an instance, for example. It is a type of its own.
//!   `Reloc::target` is that or an object, and says in its upper 2 bits what is meant, see `cg::RelocTarget`;
//! - `Instance::f`: a fn or a closure, see `keys::Callable`; below `NBF` a fn that the compiler makes, as `FDROP`;
//! - `Bound::tr`: a trait or an associated type, see `keys::Asked`;
//! - `vis`: a module, in a `Vis` with a mark or without;
//! - `Owner`, whose a name in `Names` is: a module, a type or a trait. See there for `BLOCK`, `HEAD`, `SCOPE` and
//!   `EXT`.
//!
//! Where 0 is a number like others, a field that may have none is one more than the number ("+ 1"), or is `NONE`.
//!
//! What one can ask of these tables is in modules by subject: types.rs, layouts.rs (sizes, and where fields are),
//! needsdrop.rs, calls.rs (how values are passed), insts.rs (instances and code), assoc.rs (associated types),
//! traits.rs (which impl it is), lookup.rs (names and what is visible), heads.rs (generics in the text), ids.rs (the
//! hash tables), builtin.rs (what the compiler knows by number), fail.rs (errors).
pub use crate::atoms::Words;
pub use crate::told::{Told, ToldRef};
pub use crate::{
    builtin::*, calls::*, fail::*, ids::*, insts::CodeRef, keys::*, layouts::*, lookup::*, traits::*, types::*,
    unstable::Feature,
};
use crate::{
    column::{ByType, Column},
    layout::*,
    lex::*,
    mac::*,
    util::*,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8};
use std::sync::{Arc, Mutex};

/// In the token of a generic parameter list: there is a `const` in it.
pub const GC: u32 = 1 << 31;
/// No number, whatever the table. Of types: nothing is expected.
pub const NONE: u32 = u32::MAX;

/// What a name may stand for: the kind (`d`) in the top 4 bits, below it the number in the table of that kind, or 0 for
/// nothing. A type of its own, so that it is not taken for such a number, nor for a `Ty`.
#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Def(u32);
impl Def {
    /// There is no such definition. Its kind is none of `d`.
    pub const NONE: Def = Def(0);
    #[inline(always)]
    pub const fn new(kind: u32, number: u32) -> Def {
        Def(kind << 28 | number)
    }
    #[inline(always)]
    pub const fn kind(self) -> u32 {
        self.0 >> 28
    }
    #[inline(always)]
    pub const fn number(self) -> u32 {
        self.0 & 0xfff_ffff
    }
    #[inline(always)]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
    #[inline(always)]
    pub const fn is_some(self) -> bool {
        self.0 != 0
    }
    /// The struct, enum or primitive type that it is: for `d::TYPE` only. Of `NONE` it is `()`, which has no items.
    #[inline(always)]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn ty(self) -> Ty {
        debug_assert!(self.kind() == d::TYPE || self.is_none(), "a definition is taken for a type: {self:?}");
        Ty::at(self.number())
    }
    /// The definition that lies `n` rows behind this one in its table.
    #[inline(always)]
    pub const fn nth(self, n: u32) -> Def {
        Def(self.0 + n)
    }
    /// For images, hashes, and where it lies in a word with something else.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    /// The way back from `bits`.
    #[inline(always)]
    pub const fn of_bits(bits: u32) -> Def {
        Def(bits)
    }
}
crate::zeroed_by! {
    Def = Def::NONE;
}
pub mod d {
    pub const MOD: u32 = 1;
    pub const TYPE: u32 = 2;
    pub const VARIANT: u32 = 3;
    pub const ALIAS: u32 = 4;
    pub const FN: u32 = 5;
    pub const CONST: u32 = 6;
    pub const CTOR: u32 = 7;
    pub const IMPORT: u32 = 8;
    /// Associated items of one name on one type, from impls for different arguments: head of a list in `G::cands`.
    pub const CANDS: u32 = 9;
    pub const TRAIT: u32 = 10;
    /// Associated type: of a trait, index in `G::atys`; as item of an impl, the token of its value.
    pub const ATYPE: u32 = 11;
    /// Index in `mac::Shared::list`.
    pub const MACRO: u32 = 12;
}
/// `Def::new`, `Def::kind` and `Def::number` in short: they are asked everywhere.
#[inline(always)]
pub const fn mkdef(k: u32, i: u32) -> Def {
    Def::new(k, i)
}
#[inline(always)]
pub const fn dk(x: Def) -> u32 {
    x.kind()
}
#[inline(always)]
pub const fn di(x: Def) -> usize {
    x.number() as usize
}

#[derive(Clone, Copy)]
pub struct Cand {
    pub def: Def,
    pub next: u32, // + 1
}
/// Module 0 stands above all crates: what is visible in it is visible everywhere, and `::x` looks there, see
/// `G::outside`. The roots of all crates are below it.
#[derive(Clone, Copy, Default)]
pub struct Module {
    // a block with items in it, see walk/bodies.rs; `parent` is what it is in, which may be another one
    pub block: bool,
    // one of `Collect::veiled`: `tok` is where its expansion begins
    pub veiled: bool,
    // `#![no_implicit_prelude]`
    pub bare: bool,
    pub name: u32,
    // of its name or `{`, in the crate that is compiled
    pub tok: u32,
    pub parent: ModId,
    pub globs: u32, // head of glob list + 1
    pub open: u32,  // glob imports not resolved yet
}
#[derive(Clone, Copy)]
pub struct Glob {
    pub target: Def,
    pub vis: ModId,
    pub next: u32,
}
#[derive(Clone)]
pub struct Field {
    pub name: u32,
    pub ty: Ty,
    pub off: Told<u32>,
    pub vis: Vis,
    /// Where its type stands.
    pub tok: u32,
}
/// What can be said of types that are not known to their end. The order counts: the least of several is what is said of
/// all together.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Answer {
    No,
    /// That depends on what is not known yet, or on parameters.
    Maybe,
    Yes,
}
impl Answer {
    /// `Yes` or `No`.
    #[inline(always)]
    pub fn sure(yes: bool) -> Answer {
        if yes {
            Answer::Yes
        } else {
            Answer::No
        }
    }
    /// `Maybe` or `No`.
    #[inline(always)]
    pub fn maybe(may: bool) -> Answer {
        if may {
            Answer::Maybe
        } else {
            Answer::No
        }
    }
}
/// How far the list of fields of an `Adt` is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum FieldsAre {
    Unread,
    Reading,
    Read,
}
crate::zeroed_by! {
    FieldsAre = FieldsAre::Unread;
}
/// How far the bounds of a `Trait` are, those on its associated types, too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum BoundsAre {
    Unread,
    Reading,
    Read,
}
crate::zeroed_by! {
    BoundsAre = BoundsAre::Unread;
}
/// How far `Variant::disc` is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum DiscIs {
    Unknown,
    Evaluating,
    Known,
    /// Of 128 bits: `disc` is the type that stands for the number.
    KnownWide,
}
impl DiscIs {
    pub fn is_known(self) -> bool {
        matches!(self, DiscIs::Known | DiscIs::KnownWide)
    }
}
crate::zeroed_by! {
    DiscIs = DiscIs::Unknown;
}
/// How far the value of a `Konst` is, or with parameters its IR. Others may be waiting for it: in ceval/named.rs it is
/// told to other threads: what the rest of the row says is there with `Known`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum ValueIs {
    Unknown,
    Evaluating,
    Known,
}
crate::zeroed_by! {
    ValueIs = ValueIs::Unknown;
}
/// How far an `Alias` is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum AliasIs {
    Unread,
    Reading,
    Read,
    /// It has an error that is told only where the alias is used, as by rustc.
    NotWellFormed,
}
crate::zeroed_by! {
    AliasIs = AliasIs::Unread;
}
/// May values of a struct or enum travel as one of its fields, and why? See `G::inner`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Thin {
    No,
    /// `repr(transparent)`
    Transparent,
    /// An enum like `Option`: one variant may have a value that is never null, the other nothing.
    LikeOption,
    Box,
}
crate::zeroed_by! {
    Thin = Thin::No;
}
/// How the fields of a struct, a union or a variant are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Form {
    /// `{ a: A }`
    Named,
    /// `(A)`
    Tuple,
    /// Without any list.
    Unit,
    /// Of an `Adt`: it is an enum, whose variants have the fields.
    Enum,
}
crate::zeroed_by! {
    Form = Form::Named;
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum ConstKind {
    Const,
    Static,
    StaticMut,
}
impl ConstKind {
    /// Is it a static, one that can be changed or not?
    pub fn is_static(self) -> bool {
        self != ConstKind::Const
    }
}
crate::zeroed_by! {
    ConstKind = ConstKind::Const;
}
#[derive(Clone, Copy)]
pub struct Adt {
    pub tail: Ty, // `G::tail_type`, in terms of its own parameters: known with the fields
    pub name: u32,
    pub module: ModId,
    pub tok: u32,
    pub ty: Ty,
    pub fields: FieldId,
    pub nfields: u32,
    pub kind: Form,
    pub thin: Thin,
    pub state: FieldsAre,
    pub lang: LangBits,
    pub der: u8,    // per `DERIVES`
    pub derive: u8, // bit per builtin trait: derived; from `HAND` on: implemented by hand
    pub repr: u32,  // see `attr::repr`
    pub variants: VariantId,
    pub nvariants: u32,
    pub gt: u32, // token of `<`, or 0
    pub lt: u32, // the same, if there are lifetimes in the list
    pub np: u32,
    /// How many of these are lifetimes: the first ones.
    pub nl: u32,
    pub f0: FieldId,
    pub nf: u32, // all fields of all variants
    pub wh: u32, // token of `where`, or 0
    pub b0: BoundId,
    pub nb: u32,
    pub drop: Maybe<TImplId>, // its impl of `Drop`
    pub vis: ModId,
    /// Where in `G::tylist` the types like `T::A` in its fields are, and how many: a derived `Copy` or `Clone` needs
    /// these to have it, too, see `derives::asks`.
    pub asks: List,
}
impl Adt {
    /// Has it types or constants as parameters?
    pub fn is_generic(&self) -> bool {
        self.np != self.nl
    }
    /// Not one of those that only the compiler knows, which have no text.
    pub fn is_written(&self) -> bool {
        self.tok != 0
    }
    /// The type of the discriminant, if `#[repr(..)]` says one.
    #[inline]
    pub fn int_type(&self) -> Option<Ty> {
        Some(Ty::of_bits((self.repr & crate::attr::INT_TYPE) >> crate::attr::INT)).filter(|t| *t != t::UNIT)
    }
    /// `struct name;`, in the crate that is first of all.
    pub fn unit(name: u32) -> Adt {
        Adt {
            tail: t::UNIT,
            name,
            module: ModId::TOP,
            tok: 0,
            ty: t::UNIT,
            fields: FieldId::default(),
            nfields: 0,
            kind: Form::Unit,
            thin: Thin::No,
            state: FieldsAre::Unread,
            lang: LangBits::NONE,
            der: 0,
            derive: 0,
            repr: 0,
            variants: VariantId::default(),
            nvariants: 0,
            gt: 0,
            lt: 0,
            np: 0,
            nl: 0,
            f0: FieldId::default(),
            nf: 0,
            wh: 0,
            b0: BoundId::default(),
            nb: 0,
            drop: Maybe::NONE,
            vis: ModId::TOP,
            asks: List::EMPTY,
        }
    }
    #[inline(always)]
    pub fn is_enum(&self) -> bool {
        self.kind == Form::Enum
    }
    #[inline(always)]
    pub fn is(&self, lang: La) -> bool {
        self.lang.is(lang)
    }
}
/// What `G::note_life` is told about, each with the table that the number is of.
#[derive(Clone, Copy)]
pub enum LifeIn {
    /// `G::impls`
    Impl,
    /// `G::adts`
    Adt,
    /// `G::fns`
    Fn,
    /// `G::consts`
    Const,
}
/// `TestFn::flags`.
pub const IGNORE: u32 = 1;
pub const SHOULD_PANIC: u32 = 2;
pub const BENCH: u32 = 4;
#[derive(Clone)]
pub struct Variant {
    pub name: u32,
    pub adt: AdtId,
    pub disc: Told<i64>, // see `G::disc`
    pub fields: FieldId,
    pub nfields: u32,
    pub tok: u32, // after the `=`, or 0
    pub kind: Form,
    // of `disc`: 0 not known, 1 being evaluated, 2 known, 3 known and of 128 bits: `disc` is the type that stands for
    // the number
    pub state: Told<DiscIs>,
    pub dflt: bool, // that of `derive(Default)`
    pub open: bool, // `#[non_exhaustive]`
}
#[derive(Clone, Copy)]
pub struct Func {
    pub name: u32,
    pub module: ModId,
    pub self_ty: Ty,
    pub sig: u32,
    pub code: FnCodeBits,
    pub params: List,
    pub ret: Ty,
    pub igt: u32,
    pub gt: u32, // generics of the impl and of the fn: token of `<`, or 0

    pub home: HomeBits,
    pub b0: BoundId,
    pub nb: u16, // bounds: the impl's, then its own
    pub nig: u16,
    pub nib: u16, // of an inherent impl: how many of the bounds are its own
    /// Parameters: of the impl, in total. In each of the two lists the lifetimes come first, behind the `Self` of a
    /// trait. Those that a call chooses are not among them.
    pub np: u16,
    pub nil: u16, // lifetimes: of the impl, in total
    pub nl: u16,
    pub has_self: bool,
    pub sized: bool, // `where Self: Sized`
    pub cabi: bool,  // `extern "C"`
    pub win: bool,   // `cabi`, but as Windows has it, see `G::win_abi`
    pub vari: bool,  // `...` after its parameters
    pub unsaf: bool,
    pub feat: bool, // safe, but with features: a call needs these, or `unsafe`
    pub asyn: bool,
    pub inner: bool, // there are items in its body
    pub konst: bool,
    pub track: bool,           // `#[track_caller]`
    pub anon: bool,            // the last of its parameters are `impl Trait`
    pub opaques: Maybe<ATyId>, // the last opaque type in its result, see `AType::before`
    pub inl: u8,               // `inline::HINT_` or `NEVER`
    pub intr: u8,              // in `INTRINSICS`, + 1; else 0

    /// The impl it is in.
    pub imp: Maybe<WrittenId>,
    pub gives: bool, // of core: one who calls it may get a value that needs drop, see `names_that_drop`
    pub abi: u8,     // if `cabi`: what its `extern` says, by its number in `ABIS`

    pub vis: Vis, // of an inherent impl: where it is visible; else everywhere
}
/// A macro of this crate: its fn, where its attribute is, 1 `proc_macro`, 2 `proc_macro_attribute`, 3
/// `proc_macro_derive`; its name and helper attributes.
pub struct MacFn {
    pub f: FnId,
    pub at: u32,
    pub kind: u32,
    pub name: String,
    pub helpers: Vec<String>,
}
/// A `#[test]` fn; its attribute is at `at`. `flags`: 1 for `#[ignore]`, 2 for `#[should_panic]`, 4 for `#[bench]`.
pub struct TestFn {
    pub f: FnId,
    pub at: u32,
    pub name: String,
    pub flags: u32,
    pub why: Vec<u8>,
    pub expected: Vec<u8>,
    pub file: String,
    pub line: usize,
    pub col: usize,
    /// Column behind the name.
    pub end: usize,
}
/// In `G::patsym`: the name of a method with an unusual `self`, see `G::odd_self`.
pub const ODD: u8 = 4;
/// In `G::patsym`: a name of our core that leads to types that need drop.
pub const DROPS: u8 = 128;
impl Func {
    /// Has it types or constants as parameters, so that there is code only for certain ones?
    pub fn is_generic(&self) -> bool {
        self.np != self.nl
    }
    /// Is parameter `n` a lifetime?
    pub fn is_lifetime(&self, n: u32) -> bool {
        let (n, outer) = (n as u16, self.nig);
        if n < outer {
            let first = self.home.as_trait().is_some() as u16;
            (first..first + self.nil).contains(&n)
        } else {
            n - outer < self.nl - self.nil
        }
    }
    /// Its parameters as arguments of itself.
    pub fn own_params(&self) -> Vec<Ty> {
        (0..self.np as u32).map(|n| if self.is_lifetime(n) { t::ERASED } else { Ty::param(n) }).collect()
    }
    /// Is it in no impl for a type, but free or in a trait?
    pub fn has_no_type(&self) -> bool {
        self.self_ty == Ty::NONE
    }
    /// The token of its `{`, or the place of the head of one that the compiler makes; 0 if it has no body.
    #[inline]
    pub fn body(&self) -> u32 {
        match (self.code.text(), self.code.get()) {
            (Some(at), _) | (_, FnCode::Start(at)) => at,
            _ if self.code.is_made() => self.sig,
            _ => 0,
        }
    }
    #[inline(always)]
    pub fn has_body(&self) -> bool {
        self.code.has_body()
    }
    /// Is it the compiler that makes its body?
    #[inline(always)]
    pub fn derived(&self) -> bool {
        self.code.is_made()
    }
    /// Is all there is to know of it in its text, as far as that goes?
    #[inline]
    pub fn is_written(&self) -> bool {
        self.code.is_written()
    }
    /// The struct or variant whose constructor this is.
    #[inline]
    pub fn constructs(&self) -> Option<Def> {
        match self.code.get() {
            FnCode::Constructor(x) => Some(x),
            _ => None,
        }
    }
    /// The trait that declares this fn.
    #[inline]
    pub fn of_trait(&self) -> Option<TraitId> {
        self.home.as_trait()
    }
}
/// A trait's parameter 0 is `Self`. Its fns, consts and types are consecutive in their tables. Bounds: `ns`
/// supertraits, then others.
#[derive(Clone, Copy)]
pub struct Trait {
    pub lang: LangBits,
    pub name: u32,
    pub module: ModId,
    pub gt: u32,
    pub lt: u32,
    pub tok: u32, // after the parameters
    pub np: u32,
    pub nl: u32, // how many of them are lifetimes
    pub f0: FnId,
    pub nf: u32,
    pub c0: ConstId,
    pub nc: u32,
    pub t0: ATyId,
    pub nt: u32,
    pub b0: BoundId,
    pub ns: u32,
    pub na: u32, // `ns` and those on associated types in these, `A<X: B>`
    pub nb: u32,
    pub state: BoundsAre,
    pub sized: bool, // `Self: Sized` is written
    pub auto: bool,  // the type decides, without an impl: `auto trait`, and `FnPtr`
    pub uns: bool,   // `unsafe trait`
    pub konst: bool,
    // 1 for `SpecializationMarker`, 2 for `SpecializationTrait`, 3: an alias, `trait A = B;`; or with 4 for `Marker`, 8
    // for `Coinductive`
    pub spec: u8,
}
impl Trait {
    #[inline(always)]
    pub fn is(&self, lang: La) -> bool {
        self.lang.is(lang)
    }
    /// `trait A = B;`
    #[inline(always)]
    pub fn is_alias(&self) -> bool {
        self.spec == 3
    }
    /// Impls may specialize on it, and it has no items: `Attribute::SpecializationMarker`.
    #[inline(always)]
    pub fn is_mark(&self) -> bool {
        self.spec & 3 == 1
    }
    /// The same, but it may have items, and `Fx::applies_always` looks at each impl of it:
    /// `Attribute::SpecializationTrait`.
    #[inline(always)]
    pub fn is_always(&self) -> bool {
        self.spec & 3 == 2
    }
    /// `#[marker]`
    #[inline(always)]
    pub fn may_overlap(&self) -> bool {
        self.spec & 4 != 0
    }
    /// A type implements it also if that needs itself: `Attribute::Coinductive`.
    #[inline(always)]
    pub fn is_coinductive(&self) -> bool {
        self.spec & 8 != 0
    }
}
/// Associated type of a trait, with the bounds on it. Also an opaque type, the `impl Trait` in the result of a fn: `of`
/// says of which, `tok` where it is and `name` the one before it in the same result, + 1. Its arguments are the tuple
/// of all parameters of the fn.
#[derive(Clone)]
pub struct AType {
    pub name: u32, // or, of an opaque type, a link: `before`
    pub of: Told<GiverBits>,
    pub tok: u32, // after the name
    pub b0: BoundId,
    pub nb: u32,
    /// Of an opaque type the one that the body returns, once that is checked; while bodies are read see `G::hid_of`. Of
    /// an item of a trait its default, see `Fx::default_type`.
    pub hid: Told<Option<Ty>>,
    /// Of the item that an `impl Trait` in the result of a trait's fn stands for: the opaque type that the body of that
    /// fn defines, see `G::defined`.
    pub defines: Maybe<ATyId>,
    /// Of an `impl Trait + ?Sized`: what values of it end in, as `G::size_end` says it. Unlike `hid` it is kept
    /// for other crates, so that nobody has to read the body to know what a pointer to it has.
    pub end: Told<Option<Ty>>,

    /// `<` of its own parameters, or 0, how many of these are types or constants, and the bounds on them, see gat.rs
    pub gt: u32,
    pub np: u32,
    pub w0: BoundId,
    pub nw: u32,
    pub rlx: bool,   // `?Sized`
    pub sized: bool, // `where Self: Sized`
    /// It is an `impl Trait` without `?Sized`: what a body makes it must have a size.
    pub has_size: bool,
    pub stands: StandsBits,
    /// With `Stands::Alias`: that alias, if it has parameters. `w0` and `nw` are what it asks of these, see
    /// `opaque::link`.
    pub alias: Maybe<AliasId>,
}
impl AType {
    /// Of an opaque type: the one before it in the result of the same fn.
    #[inline]
    pub fn before(&self) -> Option<ATyId> {
        Maybe::of_bits(self.name).get()
    }
}
/// `args: tr`. `args` is `Self`, or the tuple `(Self, parameters..)` if the trait has any.
#[derive(Clone, Copy, PartialEq)]
pub struct Bound {
    pub tr: Asks,
    pub args: Ty,
}
/// Impl of a trait, over its own parameters. `items`: start in `G::iitems` of its definition of each fn, const and type
/// (+ 1) of the trait, or 0.
#[derive(Default, Clone, Copy)]
pub struct TImpl {
    pub tr: TraitId,
    pub args: Ty,
    pub np: u32,
    pub b0: BoundId,
    pub nb: u32,
    pub items: u32,
    pub head: u32, // `HEAD | G::head` of the type that it is for
    pub tok: u32,
    pub neg: bool,  // `impl !Trait`, of an auto trait: others are not listed
    pub part: bool, // `default impl`: implements nothing and is not listed; those that specialize it have its items
    pub konst: bool,
    pub rlx: u64,                  // parameters with `?Sized`
    pub dfl: bool,                 // some items are `default`: behind `items` is one more word for each, 1 if it is
    pub par: Maybe<TImplId>,       // the impl it specializes most closely
    pub shown: bool,               // the copy of one for an opaque type, for what is behind that: see `reveal_impls`
    pub written: Maybe<WrittenId>, // where its text is, if it has one
}
impl TImpl {
    pub fn is_derived(&self) -> bool {
        self.rlx == !0
    }
    /// `rlx`, but of a derived impl, where that is not known, nothing.
    pub fn rlx_said(&self) -> u64 {
        if self.is_derived() {
            0
        } else {
            self.rlx
        }
    }
}
/// A trait item, listed by name.
#[derive(Clone, Copy)]
pub struct TItem {
    pub def: Def,
    pub tr: TraitId,
    pub name: u32,
    pub n: u32, // how many there are from here on
}
/// The impl that proves something of concrete types, and its arguments (a tuple), see `G::select`.
#[derive(Clone, Copy)]
pub struct Chosen {
    pub im: TImplId,
    pub iargs: Ty,
    /// What it is for: the arguments of the trait.
    pub args: Ty,
}
/// Memoised: what is known of `args: tr`. Only traits.rs reads it, others ask `G::select`.
#[derive(Clone, Copy)]
pub struct Sel {
    pub tr: TraitId,
    pub args: Ty,
    pub im: ProofBits,
    pub iargs: Ty,
}
/// A closure expression. Types are in terms of the parameters of the fn it is in. `caps`: those of its captures.
/// `params` is a tuple. Complete once that fn has been checked.
#[derive(Clone)]
pub struct Clo {
    /// In the source: the memory of what macros make is used again for the next body.
    pub tok: u32,
    pub st: Told<u32>, // `CORO`: the field with its state, behind the captures
    pub caps: Told<List>,
    pub inner: Told<List>, // `CORO`: what is there at some `.await`
    pub at: Told<u32>, // and for each field behind the state the only state that needs it, or `NONE`: in `G::states`
    /// Its type within its own fn, once its body is checked.
    pub ty: Told<Ty>,
    pub real: Told<List>, // the same with what a captured reference points to: `caps` has `&()` for it
    pub kind: Told<CloKind>,
    pub params: Told<Ty>,
    pub ret: Told<Ty>,
    pub kept: ToldRef<crate::ir::Kept>,
    pub konst: bool,             // `const || ..`
    pub up: Told<Option<CloId>>, // the closure around it
    pub asy: bool,               // the future of an `async` closure
    pub within: Told<CloInBits>,
    // how many of those before it are in the same closure, or in none like it: a part of its name
    pub sibling: Told<u32>,

    /// Of an `async` closure: the one that stands for it if it is called by value, or by the traits `Fn`.
    pub whole: Told<Option<CloId>>,
    /// Of an `async` closure: does its future refer to what it holds?
    pub lends: Told<bool>,
}
impl Clo {
    /// A closure at `tok` of the source, of which nothing else is known yet.
    pub fn unread(tok: u32, konst: bool) -> Clo {
        Clo {
            tok,
            konst,
            st: Told::new(0),
            inner: Told::new(List::EMPTY),
            at: Told::new(0),
            caps: Told::new(List::EMPTY),
            real: Told::new(List::EMPTY),
            ty: Told::new(Ty::NONE),
            kind: Told::new(CloKind::Unread),
            params: Told::new(t::UNIT),
            ret: Told::new(t::UNIT),
            kept: ToldRef::new(None),
            within: Told::new(CloInBits::OTHER),
            up: Told::new(None),
            asy: false,
            sibling: Told::new(0),
            whole: Told::new(None),
            lends: Told::new(false),
        }
    }
}
/// What a row of `G::clos` is. The order counts: closures, blocks, coroutines.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum CloKind {
    /// A closure of a body that has not been checked to its end.
    Unread,
    FnOnce,
    FnMut,
    Fn,
    /// An async block, which is no closure: `Clo::caps` has the captures, the state, and what lives across an `.await`.
    /// `Clo::ret`: the value.
    Async,
    /// A `gen` block.
    Gen,
    AsyncGen,
    /// A `#[coroutine]` closure, for which `Clo::ret` has what it yields and returns.
    Coroutine,
    /// One that is `static`.
    StaticCoroutine,
}
impl CloKind {
    /// Is it no closure, but something that is resumed?
    #[inline(always)]
    pub fn is_block(self) -> bool {
        self >= CloKind::Async
    }
    #[inline(always)]
    pub fn is_coroutine(self) -> bool {
        self >= CloKind::Coroutine
    }
    /// How it is called, if it is a closure of which that is known.
    #[inline(always)]
    pub fn call(self) -> Option<CallBy> {
        match self {
            CloKind::FnOnce => Some(CallBy::FnOnce),
            CloKind::FnMut => Some(CallBy::FnMut),
            CloKind::Fn => Some(CallBy::Fn),
            _ => None,
        }
    }
}
impl From<CallBy> for CloKind {
    fn from(x: CallBy) -> Self {
        match x {
            CallBy::FnOnce => CloKind::FnOnce,
            CallBy::FnMut => CloKind::FnMut,
            CallBy::Fn => CloKind::Fn,
        }
    }
}
crate::zeroed_by! {
    CloKind = CloKind::Unread;
}
/// A monomorphic instance of a generic fn; `args` is a tuple type.
#[derive(Clone, Copy)]
pub struct Instance {
    pub f: CallableBits,
    pub args: Ty,
    pub depth: u32,
}
/// An `Instance` in `G::insts`. Whoever has its number may be looking while another thread still fills it: `depth` is
/// told last, + 1, see `G::inst_at`. In images it is what is noted of it, see pre.rs.
pub struct InstRow {
    pub f: Told<CallableBits>,
    pub args: Told<Ty>,
    pub depth: Told<u32>,
}
#[derive(Clone)]
pub struct Konst {
    pub name: u32,
    pub module: ModId,
    pub self_ty: Ty,
    pub tok: u32, // at `:`
    pub ty: Told<Ty>,
    pub state: Told<ValueIs>,
    pub kind: ConstKind,
    pub unsaf: bool,
    pub val: Told<i64>,
    pub obj: Told<u32>,
    pub scalar: Told<bool>,
    /// Promoted, but an operator overflows: its place panics.
    pub over: Told<bool>,
    pub holds: Told<Holds>,

    pub igt: u32,
    pub home: HomeBits,
    pub np: u32,
    pub nl: u32, // how many of them are lifetimes
    pub b0: BoundId,
    pub nb: u32,          // as in `Func`; with parameters, only instances have a value
    pub vis: Told<ModId>, // likewise

    pub import: ExternalBits, // `val` 1: see `G::weaks`

    /// The impl that it is in, as `Func::imp` has it.
    pub imp: Maybe<WrittenId>,
    /// `#[thread_local]`: `obj` has the value that the copy of each thread begins with.
    pub tls: bool,
}
impl Konst {
    /// Has it types or constants as parameters? Then it has a value only for certain ones.
    pub fn is_generic(&self) -> bool {
        self.np != self.nl
    }
    /// Is it a promoted constant?
    pub fn is_promoted(&self) -> bool {
        self.name == crate::lex::s::REF
    }
    /// The value, if it is known and a number.
    pub fn number(&self) -> Option<i64> {
        self.scalar.peek().then(|| self.val.peek())
    }
}
/// Value of a const with parameters for the arguments `args` (a tuple); `obj` 0 = none yet.
#[derive(Clone)]
pub struct KInst {
    pub c: ConstId,
    pub args: Ty,
    pub scalar: bool,
    pub over: bool, // promoted, but an operator overflows: its place panics
    pub holds: Holds,
    pub val: i64,
    pub obj: Told<u32>,
}
impl KInst {
    /// The value, if it is a number.
    pub fn number(&self) -> Option<i64> {
        self.scalar.then_some(self.val)
    }
}
/// What is in the value of a constant, not what its type allows: `NONE` of an `Option<Cell<_>>` has no cell. If there
/// is nothing, all uses can share the value: `&NONE` is `'static`. rustc looks at the expressions instead and knows
/// less, but where it differs nobody can tell.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct Holds(u8);
impl Holds {
    pub const NOTHING: Holds = Holds(0);
    /// An `UnsafeCell`.
    pub const CELL: Holds = Holds(1);
    /// Something that needs drop.
    pub const DROP: Holds = Holds(2);
    pub fn bits(self) -> u8 {
        self.0
    }
    pub fn of_bits(bits: u8) -> Holds {
        Holds(bits)
    }
    pub fn and(self, other: Holds) -> Holds {
        Holds(self.0 | other.0)
    }
    /// This, if `is_there`.
    pub fn when(self, is_there: bool) -> Holds {
        if is_there {
            self
        } else {
            Holds::NOTHING
        }
    }
    /// Is all of `other` among this?
    pub fn has(self, other: Holds) -> bool {
        other.0 & !self.0 == 0
    }
}
crate::zeroed_by! { Holds = Holds(0); }
crate::plain_keys! {
    Holds: u8;
}
#[derive(Clone)]
pub struct Alias {
    pub module: ModId,
    pub tok: u32,
    pub ty: Told<Ty>, // over its parameters
    pub state: Told<AliasIs>,
    pub gt: u32, // token of `<`, or 0
    pub lt: u32,
    pub np: u32,
    pub bad: Told<Ty>, // what has no size and needs one, which is wrong only where the alias is used; or 0

    /// It names `dyn` types, see `G::aldyns`.
    pub dy: Told<bool>,
}
/// One name in the path of a `use`, after step `up` (+ 1; 0: it is the first). Imports in braces share the path before
/// them.
#[derive(Clone, Copy)]
pub struct Step {
    pub up: u32,
    pub sym: u32,
    pub tok: u32,
}
/// `use up::sym as name`.
#[derive(Clone, Copy)]
pub struct Import {
    pub module: ModId,
    pub up: u32,
    pub sym: u32,
    pub tok: u32, // of `sym`
    pub name: u32,
    pub vis: ModId,
    pub flags: u8,
}
/// `use up::sym::*`; only types and modules count.
pub const GLOB: u8 = 1;
pub const TYPE_ONLY: u8 = 2;
/// It is an `extern crate`.
pub const XCRATE: u8 = 4;
/// `items`: start of its `n` items in `G::assoc`; `id`: of a trait, else row 0.
#[derive(Clone, Copy)]
pub struct Impl {
    pub module: ModId,
    pub gt: u32,
    pub lt: u32,
    pub ty_tok: u32,
    pub for_tok: u32, // of a trait: token of `for`, else 0
    pub items: u32,
    pub n: u32,
    pub id: TImplId,
    pub neg: bool,
    /// `default impl`
    pub part: bool,
    pub uns: bool,
    pub konst: bool,
    /// Its own number, as `Func::imp` has it.
    pub written: Maybe<WrittenId>,
}

impl Obj {
    /// A constant without a size is nowhere in the program. As with rustc its address is its alignment; statics have
    /// places of their own.
    pub fn nowhere(&self) -> bool {
        self.bytes.is_empty() && self.own.is_none() && self.val && !self.var && self.align != 0
    }

    /// The address at `off`.
    pub fn reloc(&self, off: usize) -> Option<&(u32, u32, u32)> {
        self.relocs
            .binary_search_by_key(&off, |r| r.0 as usize)
            .ok()
            .map(|i| &self.relocs[i])
    }

    /// Is one of the `n` bytes from `at` on not set?
    pub fn is_unset(&self, at: u32, n: u32) -> bool {
        !self.unset.is_empty()
            && self
                .unset
                .get(self.unset.partition_point(|r| r.1 <= at))
                .is_some_and(|r| r.0 < at + n)
    }
}
/// Static data object (string, static, promoted constant).
#[derive(Clone)]
pub struct Obj {
    pub bytes: Vec<u8>,
    pub unset: Vec<(u32, u32)>,       // from, to: which of them are not set, in order
    pub relocs: Vec<(u32, u32, u32)>, // off, target obj, addend; in this order
    pub align: u32,                   // 0: a static that is not evaluated yet, `own`
    pub cst: bool,                    // value of a `const`
    pub var: bool,                    // in a `static`: must be in memory that can be written to
    pub own: Option<ConstId>,         // the static whose value this is
    pub val: bool,                    // the value of a constant, or what one points to: see `link::equal_constants`
}
impl Obj {
    /// A text, which has no value of its own.
    pub fn text(bytes: Vec<u8>) -> Obj {
        Obj {
            unset: vec![],
            bytes,
            relocs: vec![],
            align: 1,
            cst: false,
            own: None,
            var: false,
            val: false,
        }
    }
    /// These bytes, all set and without addresses: the value of a constant, or what that points to.
    pub fn constant(bytes: Vec<u8>, align: u32) -> Obj {
        Obj {
            bytes,
            unset: vec![],
            relocs: vec![],
            align,
            cst: true,
            var: false,
            own: None,
            val: true,
        }
    }
    /// The value of static `c`, of these bytes.
    pub fn of_static(c: ConstId, bytes: Vec<u8>, align: u32) -> Obj {
        Obj {
            bytes,
            unset: vec![],
            relocs: vec![],
            align,
            cst: false,
            var: true,
            own: Some(c),
            val: false,
        }
    }
    /// The `n` (up to 8) bytes at `at`, whatever they are.
    pub fn word(&self, at: u32, n: u32) -> u64 {
        let mut word = [0; 8];
        word[..n as usize].copy_from_slice(&self.bytes[at as usize..(at + n) as usize]);
        u64::from_le_bytes(word)
    }
    /// The `n` (up to 8) bytes at `o` as a number, if they are one and stay the same.
    pub fn number(&self, o: u32, n: u32) -> Option<u64> {
        if self.var
            || self.unset.iter().any(|r| r.0 < o + n && o < r.1)
            || self.relocs.iter().any(|r| r.0 < o + n && o < r.0 + 8)
        {
            return None;
        }
        ((o + n) as usize <= self.bytes.len()).then(|| self.word(o, n))
    }
}
/// The bounds in scope with all that follows from them, and which of these only a trait says, as in `Fx::saids`.
pub type Gathered = std::sync::Arc<(Vec<Bound>, Vec<u32>)>;

/// Which vtable it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct VtableKey {
    /// The type that it is for.
    pub of: Ty,
    /// The trait, and the arguments of that behind `Self`.
    pub asks: Option<Asks>,
    pub args: Ty,
    /// See `pre::Other::overflow`.
    pub other_overflow: bool,
}
pub struct G {
    // ---- What is compiled, and for what: options and the target.
    pub path: String,
    pub opt: crate::opt::Opt,
    /// Bodies of up to so many tokens are read first and only get code if a call of them is left; 0: none.
    pub short: u32,
    pub target: &'static crate::target::Target,
    /// What the target has, or the options say.
    pub features: Vec<String>,
    /// Those of them that code is made for, see `features::isa`.
    pub isa: u32,
    /// Of the target: size of a pointer, scalar kind of `usize` and thin pointers.
    pub pw: u32,
    pub pk: u8,
    pub cfg: crate::cfg::Cfg,
    /// `-Z layout-seed`: see `link::Gaps`.
    pub layout: Option<u64>,
    /// May a panic be caught? Then `ask_unwind` notes the instances of what the linker needs for that: `La::UNWSTART`
    /// and those behind it.
    pub unwind: bool,
    /// Could it be, on this target?
    pub unwinds: bool,
    /// `Opts::aborts`.
    pub aborts: bool,
    /// `Opts::loud`
    pub loud: bool,
    /// Only the metadata is asked for: what rustc finds while it makes code is not told.
    pub codeless: bool,
    /// The program has a table with the names of its fns, see `symbols.rs`.
    pub symbols: bool,
    /// And one with its lines, see `lines.rs`.
    pub lines: bool,
    /// Do these go into the file? In a project all code has them if any program wants them.
    pub debug: bool,
    /// Is the library made with the optimisations of `-O`?
    pub libopt: bool,
    /// `-C debug-assertions`, for `ub_checks()` and `ubchk.rs`.
    pub ub: bool,
    /// The routines of the runtime are made, which may have no objects.
    pub rt: bool,

    /// The second go over a crate with an error in a declaration.
    pub explaining: crate::explaining::Explaining,

    // ---- The text: tokens, symbols, macros.
    /// Not that of any other `G` of this process, unlike the address of `toks`: for what a thread keeps from one call
    /// to the next.
    pub id: usize,
    /// In a project: which part of the tables is its own, which others it sees, and the lists that all enter things in.
    pub win: crate::shared::Window,
    pub sees: Phase<crate::shared::Sees>,
    /// In a project the crates that this one stands on, in the order of `sees`: as long as it is there, they are. No
    /// crate holds one above it, so what an edit has replaced goes with the last crate that stood on it.
    pub below: Vec<Arc<G>>,
    /// The library, as an empty crate that stands on it: all others begin with what it has. Not for itself.
    pub ground: Option<Arc<G>>,
    /// Once its signatures are known.
    pub left: std::sync::OnceLock<crate::project::Left>,
    /// Of the ground: see `G::ground_declared`.
    pub all_declared: std::sync::OnceLock<[Vec<u32>; 2]>,
    /// What `core/body` and `core/traits` have been told: see `G::answers`.
    pub doors: crate::door::Doors,
    pub core_tally: crate::fx::lowering::Tally,
    pub lists: Option<crate::shared::One<crate::shared::Lists>>,
    pub env: Option<&'static crate::project::Env>,
    pub orders: std::sync::Arc<crate::opts::Given>,
    /// See `Job::only_lib`.
    pub only_lib: bool,
    /// In a project: see `shared::Codes`. By instance, what is known of its code; what all of that refers to:
    /// instances, and objects with `OBJECT`; by object, the bits of the code that it stands for, + 1.
    pub codes: SetOnce<crate::shared::One<crate::shared::Codes>>,
    pub made: SetOnce<crate::shared::Stages>,
    pub calls: SetOnce<VArr<u32>>,
    pub objcode: VArr<u32>,
    /// Who has read whose body to make code, see `shared::Taken`; calls of `line!()` and `column!()`.
    pub taken: SetOnce<crate::shared::One<crate::shared::Taken>>,
    pub lined: Mutex<Vec<u32>>,
    /// Objects that are a `Location`, with the token that it is of.
    pub located: crate::shared::One<Mutex<Vec<(u32, u32)>>>,
    /// The imports among the statics of this program, see `G::cells`.
    pub own_cells: Mutex<Vec<(u32, ConstId)>>,
    /// By declared fn, or static as in `LinkedBits`, of any crate below: what `Func::code` would say if only
    /// this program had the row. Of a project: see `G::connect`.
    pub connected: SetOnce<HashMap<LinkedBits, External, Bh>>,
    /// Objects of others that are something else in this program, see `G::change_object`.
    pub changed_objs: Changed,
    /// See `Job::drops`: found too late.
    pub late_drops: AtomicBool,
    pub files: crate::load::Files,
    /// If the crate is read from an image and not from files: their text.
    pub given: Option<std::collections::HashMap<String, &'static [u8]>>,
    pub src: crate::atoms::Text,
    pub toks: Words,
    pub syms: Phase<Syms>,
    /// Number of symbols in the source.
    pub nsym: Told<usize>,
    pub mac: Box<Shared>,
    /// Macros: tokens from position `X0` on are expansions, each with a word beside it. See side.rs.
    pub side: SetOnce<Words>,
    /// With `lines`: for each token from `X0` on that a macro wrote, where that was written; else 0.
    pub sources: SetOnce<Words>,

    // ---- The tables of items. The map on top says what refers to them.
    pub modules: VArr<Module, ModId>,
    pub globs: VArr<Glob>,
    pub names: Phase<Names>,
    pub imports: VArr<Import>,
    pub steps: VArr<Step>,
    pub adts: VArr<Adt, AdtId>,
    pub variants: VArr<Variant, VariantId>,
    pub fields: VArr<Field, FieldId>,
    pub fns: VArr<Func, FnId>,
    pub consts: VArr<Konst, ConstId>,
    pub aliases: VArr<Alias, AliasId>,
    pub traits: VArr<Trait, TraitId>,
    pub atys: VArr<AType, ATyId>,
    pub bounds: VArr<Bound, BoundId>,
    pub impls: VArr<Impl, ImplId>,
    /// Those of the crates below, whose `items` are not there any more.
    pub lib_impls: VArr<Impl, ImplId>,
    /// Items of impls: name and definition, of a type the token of its value; and where it is visible.
    pub assoc: VArr<(u32, Def, ModId)>,
    pub timpls: VArr<TImpl, TImplId>,
    /// By impl of a trait the next one in its list, + 1. A column of its own: in a project other crates enter theirs
    /// while a row is read. Only `G::list_impl` writes it, and `G::next_impl` reads it.
    pub impl_links: VArr<Told<u32>, TImplId>,
    pub iitems: VArr<ImplItem>,
    /// Where the value of an associated type in an impl is, a token: such a `Def` has its number here, as positions
    /// have more bits than there is room for.
    pub type_at: VArr<u32>,
    /// Per symbol: list of the trait items with that name in `titems` (index + 1).
    pub tsym: VArr<Told<u32>>,
    pub titems: VArr<TItem>,
    /// The same for trait items of one name: `G::list_item`, `G::next_item`.
    pub item_links: VArr<Told<u32>>,
    pub cands: VArr<Cand>,
    pub crowds: crate::crowd::Crowds,
    /// See `Fx::at_rest`; `Order`, in bodies.rs.
    pub watched: bool,
    pub body_order: crate::bodies::Order,
    pub core_tells: crate::opts::CoreTells,
    /// Per symbol: 1 = names a const/unit struct/unit variant (or any import) somewhere, so patterns must look it up; 2
    /// = an inherent impl of core on a type that is not a struct or enum has it.
    pub patsym: VArr<Told<u8>>,

    // ---- Types, and what is known of each: these are indexed by its base, as `tys`.
    /// All types, see `Term`.
    pub terms: derust_traits::term::Global,
    /// Per type: what is in it.
    pub natures: ByType<Told<Nature>>,
    pub lay: ByType<Told<Layout>>, // computed on demand by any worker
    /// Per type, by what it is: of an `App`, a tuple or a closure with a layout where the offsets of its fields begin
    /// in `offs`, see `G::first_offset`; of a `Proj` what it was found to be, see `G::projected`.
    pub found: ByType<Told<u32>>,
    pub offs: VArr<u32>,
    /// See `Clo::at`.
    pub states: VArr<u32>,
    /// Per type, once it has a layout, `publish`ed before that: place in `lxs`, + 1, if there is something to say.
    pub lxi: ByType<Told<u32>>,
    pub lxs: VArr<LxKept>,
    /// Per type: `nd` + 1, or 0 if not known yet, in the lowest two bits; above them the same for `has_glue`,
    /// `cells` and `flat`. One atomic byte; workers that race write the same.
    pub nds: Column<AtomicU8>,
    /// The same for `inner`.
    pub inners: Column<AtomicU32>,
    /// See `G::tail`; 0: not asked yet.
    pub tails: Column<AtomicU8>,
    /// Per type, memoised (`publish`): `drop_target` + 1. The second is for `pre::quiet`; what differs in the checks
    /// for overflow has none.
    pub dtarget: [ByType<Told<crate::telling::DropCode>>; 2],
    /// Per type, memoised: the address of the list `dyn_bounds`.
    pub dynb: ByType<ToldRef<Box<[Bound]>>>,

    // ---- Instances, the bodies of fns, and memoised answers.
    pub insts: VArr<InstRow>,
    pub instmap: crate::shared::One<Ids<16>>,
    /// The code of each instance, by its number.
    pub pbatch: SetOnce<VArr<crate::link::Batch>>,
    pub clos: VArr<Clo, CloId>,
    /// IR of generic fns, indexed by fn.
    pub gbodies: VArr<crate::waits::Slot<crate::ir::Kept>, FnId>,
    /// The second bodies of generic fns, see `Fx::wide`, made by whoever needs one first.
    pub wbodies: crate::shared::One<Mutex<HashMap<(u32, Ty), std::sync::Arc<crate::waits::Slot<crate::ir::Kept>>>>>,
    /// The closures of second bodies: (fn, number there).
    pub wclos: crate::shared::One<Mutex<HashMap<(FnId, u32, Ty), CloId>>>,
    /// The closures of first bodies, of those fns that may have a second one. For those of the image see `nth_closure`.
    pub first_clos: crate::shared::One<Mutex<HashMap<(FnId, u32), CloId>>>,
    pub done: SetOnce<crate::shared::One<[crate::inline::Done; crate::inline::SORTS]>>,
    pub arena: VArr<u64>,
    pub sels: VArr<Sel>,
    pub selmap: Ids,
    /// See `ctor_fn`.
    pub ctors: Mutex<HashMap<Def, FnId>>,
    /// Endless recursion was found: no more instances.
    pub halt: std::sync::atomic::AtomicBool,
    /// Instances that need a constant without a value, and fns that lack a feature, and the error: it is
    /// one if the program needs them.
    pub unsure: crate::shared::One<Mutex<Vec<(CodeRef, CompileError)>>>,

    // ---- Constants, and the objects with their bytes.
    pub kinsts: VArr<KInst, KInstId>,
    pub kmap: crate::shared::One<Ids>,
    pub kbodies: VArr<ToldRef<crate::ir::Kept>, ConstId>,
    /// The IR of `const fn`s that constants have called.
    pub cbodies:
        crate::shared::One<Mutex<std::collections::HashMap<(CallableBits, Option<Ty>), &'static crate::ir::Kept>>>,
    /// Instances of constants by the numbers that they depend on, see `ceval::instances`.
    pub cnums: crate::shared::One<Mutex<std::collections::HashMap<(ConstId, Vec<i64>), KInstId>>>,
    /// Statics that have an object but no value yet, see `ceval::turn`.
    pub declared: Mutex<Vec<ConstId>>,
    pub objs: VArr<ToldRef<Obj>>,
    pub objlock: crate::shared::One<Mutex<()>>,
    pub strs: crate::shared::One<Mutex<HashMap<(u32, bool), u32, Bh>>>,
    pub vtabs: crate::shared::One<Mutex<HashMap<VtableKey, u32>>>,
    /// Objects that stand for the code of a fn, and the way back.
    pub fnobjs: crate::shared::One<Mutex<(Vec<(u32, CodeRef)>, HashMap<CodeRef, u32, Bh>)>>,
    /// Objects that stand for the slot where the loader puts the address of a static from an `extern` block, and that
    /// static.
    pub cells: crate::shared::One<Mutex<Vec<(u32, ConstId)>>>,
    /// From here on objects are made by constants and statics that are computed, from `nstr1` on by bodies.
    pub nstr0: Told<u32>,
    pub nstr1: Told<u32>,

    // ---- Crates: this one, those it stands on, and the library.
    /// The root module of the crate being compiled. Those with lower numbers belong to crates it depends on.
    pub root: Told<ModId>,
    /// All crates, the one being compiled last.
    pub crates: Phase<Vec<crate::image::Crate>>,
    /// What was there before this crate.
    pub base: Phase<crate::image::Base>,
    /// See pre.rs.
    pub old: Phase<crate::pre::Old>,
    /// Our core, if there is one: its module and those in it.
    pub core: Told<ModuleRun>,
    /// The module of its prelude.
    pub prel: Told<Option<ModId>>,
    /// The preludes of core and of std, by edition, as bodies of other crates are compiled here too; the same if std
    /// is a part of core.
    pub prelc: [Told<Option<ModId>>; 4],
    pub prels: [Told<Option<ModId>>; 4],
    /// What has a `lang` attribute, by `La`: an index in the table of its kind, or 0.
    pub lang: [Told<u32>; LANGS.len()],
    /// `core::intrinsics`, which other crates may not use without its feature.
    pub intrm: Told<Option<ModId>>,
    pub unseen: SetOnce<Unseen>,
    /// May names of crates be in the root besides those of the library: was this one given others, or stands on some?
    pub others: Told<bool>,
    /// The modules up to here are of crates that say of their items what is unstable: the library, or all other crates.
    pub staged: Told<ModId>,
    /// Do crates before this one declare fns in `extern` blocks?
    pub has_externs: Told<bool>,
    /// Edition 2015, in which `use a::b` and `::a::b` start at the root: is this crate of it, and is any crate?
    pub e15: SetOnce<(bool, bool)>,
    /// Has this crate an `extern crate alloc`? Only then does it know the name.
    pub alloc: AtomicBool,
    /// Or one under any name? Then the methods in it are there.
    pub allocs: AtomicBool,
    /// And std?
    pub std: AtomicBool,

    // ---- How far we are.
    /// 0 impls are being read, 1 their headers and bounds are known, 2 associated types too, 3 fields, discriminants
    /// and layouts too.
    pub ready: Told<u8>,
    /// Have the signatures of all fns been read? Before that a constant reads those that it needs, see `early_sig`.
    pub sigs: Told<bool>,
    /// Have the results of all fns been looked through for opaque types, so that these have their rows?
    pub opaques_made: Told<bool>,
    /// Has some impl a type for `impl Trait` in a fn of its trait? The answers from before that was known don't count.
    pub has_unnamed: Told<bool>,
    /// The optimiser may look behind opaque types of libraries while bodies are still checked: no code of theirs gets
    /// to one of this crate, see `main::seen`.
    pub seen: std::sync::atomic::AtomicBool,
    /// From here on a reference to a fn is one to its code: it is of this crate, and not declared in an `extern` block
    /// for another one of the program.
    pub direct: Told<FnId>,
    /// The first fn without text of this crate, see `Func::derived`.
    pub dfn0: Told<FnId>,
    /// Fns without parameters that have to do with opaque types, see `Fx::opqs`.
    pub lates: Mutex<Vec<FnId>>,
    /// Types with a value of an opaque type in them that a fn defines: laid out after the bodies.
    pub later: Mutex<Vec<Ty>>,

    // ---- What there is none of in most programs, so that these do not pay for it.
    /// Must bodies look for values whose drop has no end, see growing.rs?
    pub growing: Told<bool>,
    /// Is there any impl of `Drop`? If not, no table or list about drops is ever touched.
    pub dr: Told<bool>,
    /// May a value that needs drop occur in the bodies of this crate? Our core has such types; whoever names nothing
    /// through which one gets at them, see `names_that_drop`, does not pay for it.
    pub mayd: Told<bool>,
    /// While core is made: its types with an impl of `Drop` that does something.
    pub noisy: Mutex<Vec<AdtId>>,
    /// Is any struct `repr(packed)`?
    pub packed: AtomicBool,
    /// Is there a union in this crate?
    pub unions: AtomicBool,
    /// Is `Copy` or `Clone` implemented other than by both or the latter being derived? If not, `clone` always copies
    /// the bits.
    pub hc: Told<bool>,
    /// Do any structs or enums have bounds?
    pub adtb: Told<bool>,
    /// Does a type outside of bodies apply one that has such, and is of a crate before this one?
    pub wfs: AtomicBool,
    /// Is a struct or enum of this crate too big to have values?
    pub bigs: AtomicBool,
    /// Does this crate write `extern "custom"`?
    pub customs: AtomicBool,

    // ---- Opaque types.
    /// Is there an `impl Trait` in an alias or an associated type of an impl?
    pub aliased: std::sync::atomic::AtomicBool,
    /// `#[define_opaque(..)]`: where what is in the brackets begins.
    pub definers: Mutex<Vec<u32>>,
    /// Fns with an alias that they name in `#[define_opaque(..)]`, by its name.
    pub uses: Mutex<Vec<(FnId, u32)>>,
    /// Which consts and statics define which opaque types.
    pub kdefs: Mutex<Vec<(ConstId, ATyId)>>,
    /// The impls of other crates for opaque types of aliases.
    pub oimpls: Mutex<Vec<TImplId>>,
    /// Has this crate made copies of impls, see `reveal_impls`?
    pub reveals: AtomicBool,
    /// The bodies that define opaque types, with the thread that reads each now (`waits::me`), or none once it is read.
    pub reading: crate::shared::One<Mutex<HashMap<FnId, Option<u32>>>>,
    /// Bodies to be read once more when all others are read, see `opaque::AGAIN`.
    pub put_off: Mutex<Vec<FnId>>,
    /// Auto traits of types in which there are opaque ones, asked for in bodies: token, trait, type, bounds in scope.
    /// See `leaked`.
    pub leaks: std::sync::Mutex<Vec<(u32, Asks, Ty, Vec<Bound>)>>,

    // ---- Noted while the items are read, for checks that come later.
    /// Tokens of lifetimes named in bodies.
    pub lifes: Mutex<Vec<u32>>,
    /// What `note_life` was told, per `LifeIn`.
    pub lifeq: Mutex<[Vec<u32>; LifeIn::Const as usize + 1]>,
    /// Names in `pub(in ..)` that are imports: token, module it is looked up in, module that it should be.
    pub vispaths: std::sync::Mutex<Vec<(u32, ModId, ModId)>>,
    /// Where the `default` items of this crate are: of fns `sig`, of consts `tok`, of types the token behind the name.
    pub dflts: Mutex<Vec<u32>>,
    /// Bounds on the parameters of associated types in impls: impl, item; and which of these may have no size.
    pub wheres: Mutex<Vec<(TImplId, ATyId, Vec<Bound>, u64)>>,
    /// Bounds written with `for<'a>`.
    pub binders: Mutex<Vec<(Bound, u32)>>,
    /// see cond.rs
    pub cmarks: Mutex<Vec<(u32, bool, Bound)>>,
    /// Bounds on types without parameters, see `Fx::closed_bounds`.
    pub flats: Mutex<Vec<(u32, Bound)>>,
    /// Associated types outside of bodies with arguments without parameters: item, arguments, where.
    pub gats: Mutex<Vec<(ATyId, Ty, u32)>>,
    /// Bounds (first, how many) of the inherent impls without a fn, and where their type is: those of others are looked
    /// at with a fn of theirs.
    pub no_fns: Mutex<Vec<(BoundId, u32, Ty, u32)>>,
    /// The `dyn` types that aliases of this crate name, as (alias, shape): whether their traits allow that is asked
    /// where the alias is used.
    pub aldyns: Mutex<Vec<(AliasId, u32)>>,
    /// Types written after `self:` that are not `Self` or a reference to it: token, type, `Self`.
    pub odds: Mutex<Vec<(u32, Ty, Ty)>>,
    /// Items of impls for a type with an associated type in it, which is not known yet.
    pub selfj: Mutex<Vec<Def>>,
    pub headers: Mutex<crate::decls::HeadersOfImpls>,
    /// Traits and the aliases that stand for them.
    pub stands: SetOnce<Vec<(TraitId, TraitId)>>,
    /// The attributes about lints: name and end.
    pub lintat: Mutex<Vec<(u32, u32)>>,
    /// The names of macros in `#[doc = name!()]`.
    pub docmacs: Mutex<Vec<u32>>,
    /// What `#[stable]` and `#[unstable]` say of features: 1 for an unstable one, 2 for one that implies another; since
    /// when, or that; where.
    pub stabs: Mutex<Vec<(String, u8, Vec<u8>, u32)>>,
    /// Attributes that `attrform::later` looks at.
    pub marks: Mutex<Vec<(crate::attributes::Late, crate::attributes::AttrText)>>,
    /// The parameter lists of fns with `#[rustc_force_inline]`.
    pub forced: Mutex<Vec<u32>>,
    /// Where the bodies of naked fns begin.
    pub nakeds: Mutex<Vec<u32>>,
    /// What long lists of bounds came to, see `Fx::gather`, and is there any?
    pub gathered: std::sync::RwLock<HashMap<Vec<u32>, Gathered>>,
    pub gathers: AtomicBool,
    /// `#[rustc_dump_layout(..)]`: the attribute, the item.
    pub dumps: Mutex<Vec<(u32, u32)>>,
    /// The statics that assembly defines, in sections of its own: their names, and the objects.
    pub asm_statics: crate::shared::One<Mutex<std::collections::BTreeMap<String, u32>>>,
    /// Of each `global_asm!` with more than one name, by its token: see `Fx::asm_entry`.
    pub entries: Mutex<HashMap<u32, crate::fx::Entries>>,
    /// see lint.rs
    pub lint: Phase<crate::lint::Lints>,
    /// See `mention::strict` and `mention::note`.
    pub strict: Told<bool>,
    pub said: Mutex<Vec<crate::mention::Item>>,
    /// See `Fx::lax`.
    pub lax: std::sync::OnceLock<bool>,
    /// The static that is the `#[global_allocator]`, or 0, known when code is generated.
    /// Errors in declarations, with which all else can be read. They are told with those of the bodies.
    pub wrong: Mutex<Vec<CompileError>>,
    /// Something that is declared has an error: only what else is wrong is looked for now, nothing is made.
    pub broken: Told<bool>,
    /// The types of which a field could not be read.
    pub spoiled: Mutex<Vec<AdtId>>,
    /// Errors that rustc only looks for if there are no others.
    pub lasts: Mutex<Vec<CompileError>>,

    // ---- What the program begins with, and what the linker needs.
    pub main: Told<Option<FnId>>,
    /// Room for the fn that calls `main` if that has a result, or `NONE`.
    pub start: Told<Option<FnId>>,
    /// Statics with fns that are called before `main`, and which come first, see `Fx::before_main`; those in other
    /// sections, and the bounds of these.
    pub firsts: Mutex<Vec<(ConstId, u32)>>,
    /// Pairs of fns and constants with one name, in two impls that may be for the same type.
    pub same_names: Mutex<Vec<(Def, Def)>>,
    /// The root modules of the crates that this one has looked for by their names, see `drive::unnamed`.
    pub named_crates: std::sync::RwLock<std::collections::BTreeSet<ModId>>,
    /// `--crate-type proc-macro`
    pub procmac: Told<bool>,
    /// With `--test`.
    pub testing: Told<bool>,
    /// The attributes of tests, by the flags of `TestFn`, and of macros, see `mac_fns`: where they are, and which.
    pub tests: Mutex<Vec<(u32, u32)>>,
    /// The static that is the `#[global_allocator]`, or 0, known when code is generated.
    pub galloc: std::sync::atomic::AtomicU32,
    /// With one, in a project: the IR of the fns that call it, see `instances::is_of_allocator`.
    pub own_allocs: [crate::waits::Once<&'static crate::ir::Kept>; 4],
    /// Fns with a name for the linker, see `attr::symbol`.
    pub exports: Mutex<Vec<(LinkedBits, u32)>>,
    /// Declared intrinsics without a body, see `collect::intrinsics`.
    pub bare: Mutex<Vec<FnId>>,
    /// Were there some?
    pub owned: AtomicBool,
    /// Libraries that `#[link]` names, see `link::LibKind`, and where.
    pub libs: Mutex<Vec<(u32, String, crate::link::LibKind)>>,
    /// Are there static libraries, which may call fns of ours?
    pub has_static: Told<bool>,
    /// By `unwind::part`: these instances, or `NONE`.
    pub unwind_fns: [AtomicU32; 4],
    /// The instance of `routines::REPORT`, if any code may need it.
    pub report: AtomicU32,

    // ---- Places in the source, for panics and debug info.
    /// With `loud`: the objects with the paths of files.
    pub paths: crate::shared::One<Mutex<HashMap<u64, u32>>>,
    /// See `places::record`.
    pub recs: crate::shared::One<Mutex<HashMap<(u32, u32, u32), u32>>>,
    /// See `G::of_core`.
    pub told: std::sync::OnceLock<Box<crate::lines::Known>>,
    /// With `lines`: where the bodies of fns begin that are in no image, in order, and whose they are.
    pub bodies: std::sync::OnceLock<Vec<(u32, FnId)>>,
    /// With `lines`: of the images.
    pub ready_lines: std::sync::OnceLock<Vec<crate::lines::Ready>>,
}

/// Objects by number that are something else in one program. Hardly any has some.
#[derive(Default)]
pub struct Changed {
    any: AtomicBool,
    objs: std::sync::RwLock<HashMap<u32, &'static Obj, Bh>>,
}
impl Changed {
    /// From now on `i` is `x`. What somebody has got of it before stays as it was.
    pub fn insert(&self, i: u32, x: Obj) {
        self.objs.write().unwrap().insert(i, Box::leak(Box::new(x)));
        self.any.store(true, std::sync::atomic::Ordering::Release);
    }
    #[inline]
    pub fn get(&self, i: u32) -> Option<&'static Obj> {
        if !self.any.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        self.objs.read().unwrap().get(&i).copied()
    }
}
impl G {
    #[inline]
    pub fn tok(&self, i: u32) -> u32 {
        self.toks.get(i as usize)
    }
    #[inline]
    pub fn toks_at(&self, a: u32, b: u32) -> impl Iterator<Item = u32> {
        self.toks.part(a as usize, (b - a) as usize)
    }
    /// Writes a text where macros put theirs, at a place that was just taken for it.
    pub fn put_text(&self, at: usize, text: &[u8]) {
        self.src.put(at, text);
    }
    pub fn name(&self, sym: u32) -> &str {
        if sym < s::NPRE {
            return PRE[sym as usize];
        }
        let l = self.lit(sym);
        let mut e = l.iter().position(|c| !c.is_ascii_alphanumeric() && *c != b'_').unwrap();
        if l[e] > 127 {
            e = crate::unicode::more(l);
            return std::str::from_utf8(&l[..e]).unwrap();
        }
        std::str::from_utf8(&l[..e]).expect("letters, digits and `_`")
    }
    /// The nominal type definition behind `t`, if any.
    pub fn adt(&self, t: Ty) -> Option<&Adt> {
        if mods(t) != 0 {
            return None;
        }
        match self.look(t) {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(&self.adts[a]),
            _ => None,
        }
    }
}
crate::zeroed! {
    Module { block veiled bare name tok parent globs open }
    Glob { target vis next }
    Field { name ty off vis tok }
    Adt { tail name module tok ty fields nfields kind thin state lang der derive repr variants nvariants gt lt np nl f0 nf wh
        b0 nb drop vis asks }
    Variant { name adt disc fields nfields tok kind state dflt open }
    Func { name module self_ty sig code params ret igt gt home b0 nb nig nib np nil nl has_self sized cabi win vari
        unsaf asyn inner konst track anon opaques intr inl imp gives abi vis feat }
    Impl { module gt lt ty_tok for_tok items n id neg part uns konst written }
    Clo { tok st caps inner at ty real kind params ret kept konst up asy within sibling whole lends }
    Konst { name module self_ty tok ty state kind unsaf val obj scalar over holds igt home np nl b0 nb vis import tls imp }
    Alias { module tok ty state gt lt np bad dy }
    Trait { lang name module gt lt tok np nl f0 nf c0 nc t0 nt b0 ns na nb state sized auto uns konst spec }
    AType { name of tok b0 nb hid defines end gt np w0 nw rlx sized has_size stands alias }
    TImpl { tr args np b0 nb items head tok neg part konst rlx dfl par shown written }
    KInst { c args scalar over holds val obj }
    TItem { def tr name n }
    Cand { def next }
    Bound { tr args }
    Sel { tr args im iargs }
    InstRow { f args depth }
    Import { module up sym tok name vis flags }
    Step { up sym tok }
}

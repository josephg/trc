//! Types, lifetimes, constants and goals are all terms: a kind and children. Equal terms have equal numbers.
//!  Terms without inference variables are global and shared by all threads (`Global`). A term with a variable belongs
//! to the body that owns the variable: its number has the top bit set and means something only in the `Terms` of that
//! body.
use crate::{arena::Arena, ids::*, shared::Entered, shared::SharedIds, tables::Held, trial::*};
use derust_holding::{holds, holds_nothing, Generation, Holds, Weak};
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::{
    hash::BuildHasher,
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering::Relaxed},
        Mutex, OnceLock,
    },
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Term {
    bits: u32,
    /// Of a term of the project.
    generation: Generation,
}
impl std::hash::Hash for Term {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.bits.hash(state);
    }
}
impl std::fmt::Debug for Term {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Term({})", self.bits)
    }
}
impl<T: From<Held>> Holds<T> for Term {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        found(Held::Term(*self).into())
    }
}

impl Term {
    const LOCAL: u32 = 1 << 31;

    /// Whether it has inference variables and so belongs to one body.
    #[inline]
    pub fn is_local(self) -> bool {
        self.bits & Self::LOCAL != 0
    }
    pub(crate) fn generation(self) -> Generation {
        self.generation
    }
    /// One of the project, by both.
    pub(crate) fn of_generation(number: u32, generation: Generation) -> Self {
        Term { bits: number, generation }
    }
    pub(crate) fn local(place: usize) -> Self {
        Term { bits: place as u32 | Self::LOCAL, generation: Generation::default() }
    }
    pub(crate) fn place(self) -> usize {
        (self.bits & !Self::LOCAL) as usize
    }
    /// For a place that has no room for more. `Terms::of_bits` leads back.
    pub(crate) fn bits(self) -> u32 {
        self.bits
    }
    /// Its place among the terms of the project, for tables beside those. Not of one that belongs to a body.
    #[inline]
    pub fn number(self) -> u32 {
        debug_assert!(!self.is_local());
        self.bits
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    // ---- lifetimes
    /// "Some lifetime": in an erased term, every free one.
    Erased,
    Static,
    /// A lifetime parameter of the item, numbered with its other parameters, or any other lifetime with a name.
    Named(u32),
    LifetimeVar(u32),
    /// Bound by the binder that is so many outwards, and which one of its lifetimes.
    Bound(u16, u16),
    /// A lifetime that `for<..>` has made a constant.
    Placeholder(u32),

    // ---- types. `Param` and the variables may be constants as well
    Primitive(Primitive),
    Adt(AdtId),
    Foreign(ForeignId),
    /// Of a type and a length.
    Array,
    Slice,
    /// Of a lifetime and a type.
    Ref(Mutability),
    Pointer(Mutability),
    Tuple,
    /// Of what it takes and, last, what it gives back; with the number of lifetimes that it binds.
    FnPointer(FnHeader, u16),
    /// The type of one function, of its arguments.
    Function(FnId),
    /// Of the arguments of what it stands in, then its kind, signature and captures.
    Closure(ClosureId),
    /// Like `Closure`; what its signature gives is the coroutine that refers to what the closure holds. One more at the
    /// end is for the `Fn` traits and a call by value: a tuple of how it may be called by these, written as a kind, and
    /// of the coroutine that they give, which has taken all with it.
    AsyncClosure(AsyncClosureId),
    /// Of the arguments of what it stands in, then its kind, what `resume` takes, what it yields and returns, captures.
    Coroutine(CoroutineId),
    /// What a coroutine keeps while it rests.
    Witness(CoroutineId),
    /// Of a lifetime, then `DynTrait`, `DynAssoc` and `DynAuto`.
    Dyn,
    /// The main trait of a `dyn` type without `Self`, and how many lifetimes its `for` binds.
    DynTrait(TraitId, u16),
    /// The value of an associated type, last, after its arguments without `Self`.
    DynAssoc(AssocId, u16),
    DynAuto(TraitId),
    /// `<A as Trait<..>>::Name`, of the arguments of the trait, then its own.
    Assoc(AssocId),
    Opaque(OpaqueId),
    Alias(AliasId),
    Param(u32),
    /// A type with a pattern that restricts it, by the text of the pattern.
    Pattern(TextId),
    UnsafeBinder(u16),
    /// The type of something that is wrong already. It equals everything.
    Error,

    // ---- inference variables
    TypeVar(u32),
    IntVar(u32),
    FloatVar(u32),
    ConstVar(u32),
    /// Stands for the n-th variable of a goal that is remembered within one body.
    Slot(VarKind, u32),

    // ---- constants
    /// By its text; the child is its type.
    Value(TextId),
    Unevaluated(ConstId),

    // ---- goals
    /// Of `Self` and the other arguments.
    Trait(TraitId),
    NotTrait(TraitId),
    /// `Assoc` first, then its value.
    Equal,
    /// Of two lifetimes, of which the first lives at least as long as the second.
    Outlives,
    TypeOutlives,
    ConstHasType,
    WellFormed,
    DynCompatible(TraitId),
    /// The first is a subtype of the second.
    Subtype,
    Coerce,
    ConstEqual,
    /// Can never be decided.
    Ambiguous,
    /// `for<..>` with so many lifetimes, of a goal.
    ForAll(u16),
    /// A goal that the solver does not handle.
    Other,
}

holds! { impl<T: From<Held>> Holds<T> for enum Kind {
    Erased, Static, Named(number), LifetimeVar(number), Bound(outwards, number), Placeholder(number),
    Primitive(which), Adt(id), Foreign(id), Array, Slice, Ref(mutability), Pointer(mutability), Tuple,
    FnPointer(header, lifetimes), Function(id), Closure(id), AsyncClosure(id), Coroutine(id), Witness(id), Dyn,
    DynTrait(id, lifetimes), DynAssoc(id, lifetimes), DynAuto(id), Assoc(id), Opaque(id), Alias(id), Param(number),
    Pattern(text), UnsafeBinder(lifetimes), Error,
    TypeVar(number), IntVar(number), FloatVar(number), ConstVar(number), Slot(kind, number),
    Value(text), Unevaluated(id),
    Trait(id), NotTrait(id), Equal, Outlives, TypeOutlives, ConstHasType, WellFormed, DynCompatible(id), Subtype,
        Coerce,
    ConstEqual, Ambiguous, ForAll(lifetimes), Other,
} }
holds! { impl<T: From<Held>> Holds<T> for struct FnHeader { abi, safe, variadic } }
holds_nothing!(Mutability, VarKind, Primitive, Flags, Params);

impl Kind {
    /// Whether the children stand inside a binder of this node.
    pub fn binds(self) -> bool {
        use Kind::*;
        matches!(
            self,
            FnPointer(..) | Function(_) | DynTrait(..) | DynAssoc(..) | DynAuto(_) | UnsafeBinder(_) | ForAll(_)
        )
    }
    pub fn is_lifetime(self) -> bool {
        use Kind::*;
        matches!(self, Erased | Static | Named(_) | LifetimeVar(_) | Bound(..) | Placeholder(_))
    }
    /// The number of an inference variable, which all kinds of variables share. Lifetimes are not among them.
    pub fn variable(self) -> Option<u32> {
        use Kind::*;
        match self {
            TypeVar(i) | IntVar(i) | FloatVar(i) | ConstVar(i) => Some(i),
            _ => None,
        }
    }
    /// Whether it is bound by the outermost binder that the walk has not passed.
    pub(crate) fn bound_at(self, depth: u16) -> Option<u16> {
        match self {
            Kind::Bound(outwards, i) if outwards == depth => Some(i),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mutability {
    Not,
    Mut,
}

/// What stands before the arguments of a function pointer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FnHeader {
    pub abi: TextId,
    pub safe: bool,
    pub variadic: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum VarKind {
    Type,
    Integer,
    Float,
    Const,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[rustfmt::skip]
pub enum Primitive {
    Bool, Char, Str, Never,
    I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize,
    F16, F32, F64, F128,
}

impl Primitive {
    #[rustfmt::skip]
    pub const ALL: [Primitive; 20] = {
        use Primitive::*;
        [Bool, Char, Str, Never, I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize, F16, F32, F64, F128]
    };
    const NAMES: [&'static str; 20] = [
        "bool", "char", "str", "!", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128",
        "usize", "f16", "f32", "f64", "f128",
    ];
    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
    pub fn is_integer(self) -> bool {
        (Primitive::I8..=Primitive::Usize).contains(&self)
    }
    pub fn is_float(self) -> bool {
        self >= Primitive::F16
    }
}

/// What occurs anywhere in a term.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flags(u16);

impl Flags {
    pub const NONE: Flags = Flags(0);
    /// An inference variable, but not one for a lifetime.
    pub const VAR: Flags = Flags(1);
    pub const PARAM: Flags = Flags(1 << 1);
    /// An associated type.
    pub const ASSOC: Flags = Flags(1 << 2);
    pub const OPAQUE: Flags = Flags(1 << 3);
    pub const PLACEHOLDER: Flags = Flags(1 << 4);
    /// A lifetime that is neither bound nor a placeholder.
    pub const LIFETIME: Flags = Flags(1 << 5);
    pub const NAMED: Flags = Flags(1 << 6);
    pub const ERROR: Flags = Flags(1 << 7);
    pub const LIFETIME_VAR: Flags = Flags(1 << 8);
    pub const SLOT: Flags = Flags(1 << 9);
    /// Something with a declaration that marks rest on: a type, a function, the trait of a `dyn` type.
    pub const DECLARED: Flags = Flags(1 << 10);

    pub const STATIC: Flags = Flags(1 << 11);
    /// `dyn Trait`.
    pub const OBJECT: Flags = Flags(1 << 12);
    /// Lifetimes that a term of a try that relates them may have where others have an erased one.
    pub const TOLD_LIFETIME: Flags = Flags::LIFETIME_VAR.or(Flags::NAMED).or(Flags::STATIC);

    pub const fn or(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }
    #[inline]
    pub const fn any_of(self, others: Flags) -> bool {
        self.0 & others.0 != 0
    }
    /// Only terms of a body can have one of these: what has a variable or slot in it is entered there, never in the
    /// project's table. So of any other term nobody need look for them.
    pub(crate) const OF_BODY: Flags = Flags::VAR.or(Flags::SLOT).or(Flags::LIFETIME_VAR);
    #[inline]
    pub(crate) const fn without(self, others: Flags) -> Flags {
        Flags(self.0 & !others.0)
    }

    fn of(kind: Kind) -> Flags {
        match kind {
            Kind::TypeVar(_) | Kind::IntVar(_) | Kind::FloatVar(_) | Kind::ConstVar(_) => Flags::VAR,
            Kind::Param(_) => Flags::PARAM,
            Kind::Assoc(_) => Flags::ASSOC,
            Kind::Opaque(_) => Flags::OPAQUE,
            Kind::Placeholder(_) => Flags::PLACEHOLDER,
            Kind::Named(_) => Flags::NAMED.or(Flags::LIFETIME),
            Kind::Erased => Flags::LIFETIME,
            Kind::Static => Flags::STATIC.or(Flags::LIFETIME),
            Kind::LifetimeVar(_) => Flags::LIFETIME_VAR.or(Flags::LIFETIME),
            Kind::Error => Flags::ERROR,
            Kind::Slot(..) => Flags::SLOT,
            Kind::Adt(_) | Kind::Function(_) | Kind::DynTrait(..) => Flags::DECLARED,
            Kind::Dyn => Flags::OBJECT,
            _ => Flags::NONE,
        }
    }
}

/// The parameters that something mentions, one bit for each; all from the 64th on share one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Params(u64);

impl Params {
    pub fn one(i: u32) -> Self {
        Params(1 << i.min(63))
    }
    pub fn and(self, other: Self) -> Self {
        Params(self.0 | other.0)
    }
    pub fn meets(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
    pub fn within(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }
    /// With the `i`-th, unless it shares its bit with others.
    pub fn with_single(self, i: u32) -> Self {
        if i < 63 {
            self.and(Self::one(i))
        } else {
            self
        }
    }
}

/// The children of a term. Up to five stand in the term itself, so that it fits a cache line together with the lock of
/// its place in the table.
#[derive(Clone, Debug)]
pub(crate) enum Children {
    Few(u8, [Term; Children::FEW]),
    Many(Box<[Term]>),
}

impl Children {
    const FEW: usize = 5;
}

impl From<&[Term]> for Children {
    fn from(all: &[Term]) -> Self {
        if all.len() > Self::FEW {
            return Children::Many(all.into());
        }
        let mut few = [Term::local(0); Self::FEW];
        few[..all.len()].copy_from_slice(all);
        Children::Few(all.len() as u8, few)
    }
}

impl std::ops::Deref for Children {
    type Target = [Term];
    #[inline]
    fn deref(&self) -> &[Term] {
        match self {
            Children::Few(n, few) => &few[..*n as usize],
            Children::Many(all) => all,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Node {
    pub kind: Kind,
    pub children: Children,
    pub params: Params,
    pub flags: Flags,
    /// How many binders outside of it it refers to.
    pub outer: u8,
    /// See `terms::Noted`.
    pub marks: AtomicU8,
    /// For a goal and an associated type: where its answer is, see `Known`. For any other type of the project: the
    /// references to it, see `Terms::reference`. For a term of a body: what it came to be, see `Terms::resolved`.
    /// The term holds nothing of it: what goes is taken out here.
    pub note: Weak<AtomicU64>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Node { kind, children, params, flags, outer, marks, note } }
impl<T: From<Held>> Holds<T> for Children {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        (**self).each_held(found);
    }
}

// With the lock around it a node takes one cache line.
const _: () = assert!(Generation::ARE_CHECKED || size_of::<OnceLock<Node>>() == 64);

impl Node {
    pub fn new<'a>(kind: Kind, children: &[Term], node_of: impl Fn(Term) -> &'a Node) -> Node {
        let (mut flags, mut outer, mut params) = (Flags::of(kind), 0, Params::default());
        for &child in children {
            let child = node_of(child);
            flags = flags.or(child.flags);
            outer = outer.max(child.outer);
            params = params.and(child.params);
        }
        match kind {
            Kind::Param(i) => params = Params::one(i),
            Kind::Bound(depth, _) => outer = depth as u8 + 1,
            _ if kind.binds() => outer = outer.saturating_sub(1),
            _ => {}
        }
        Node {
            kind,
            children: children.into(),
            params,
            flags,
            outer,
            marks: AtomicU8::new(0),
            note: Weak(AtomicU64::new(0)),
        }
    }
    pub fn is(&self, kind: Kind, children: &[Term]) -> bool {
        // One by one: most have one or two, for which a call that compares memory takes longer than the comparison.
        let same = |(a, b): (&Term, &Term)| a == b;
        self.kind == kind && self.children.len() == children.len() && self.children.iter().zip(children).all(same)
    }
}

pub(crate) fn hash_of(kind: Kind, children: &[Term]) -> u64 {
    FxBuildHasher.hash_one((kind, children))
}

/// The terms of the project.
pub struct Global {
    nodes: Arena<Node>,
    ids: SharedIds,
    texts: Mutex<Texts>,
    common: OnceLock<Common>,
}

#[derive(Default)]
struct Texts {
    numbers: FxHashMap<Box<str>, TextId>,
    /// Empty places have numbers that are free.
    all: Vec<Option<Box<str>>>,
    free: Vec<TextId>,
    /// Those that were given out since `take_new_texts` was called last.
    new: Vec<TextId>,
}

/// Terms that are asked for everywhere.
struct Common {
    erased: Term,
    unit: Term,
    primitives: [Term; Primitive::ALL.len()],
    error: Term,
    /// `&str` with an erased lifetime.
    str_ref: Term,
    /// By number: the lengths of arrays that are used most.
    lengths: Vec<Term>,
}
/// Lengths of arrays up to this one are known without a search.
const MOST_LENGTHS: u64 = 64;

impl Default for Global {
    fn default() -> Self {
        Self::new()
    }
}

impl Global {
    pub fn new() -> Self {
        Self::with_room(1 << 12)
    }
    /// With places for so many terms where they are read quickest. Making them writes to each, so it should be about as
    /// many as there will be.
    pub fn with_room(count: usize) -> Self {
        let terms = Global {
            nodes: Arena::new(count),
            ids: SharedIds::with_room(count),
            texts: Mutex::default(),
            common: OnceLock::new(),
        };
        let erased = terms.make(Kind::Erased, &[]);
        let unit = terms.make(Kind::Tuple, &[]);
        let primitives = Primitive::ALL.map(|p| terms.make(Kind::Primitive(p), &[]));
        let usize = primitives[Primitive::Usize as usize];
        let lengths = (0..=MOST_LENGTHS).map(|n| terms.new_length(usize, n)).collect();
        let error = terms.make(Kind::Error, &[]);
        let str_ref = terms.make(Kind::Ref(Mutability::Not), &[erased, primitives[Primitive::Str as usize]]);
        let _ = terms.common.set(Common { erased, unit, primitives, error, str_ref, lengths });
        terms
    }
    fn new_length(&self, usize: Term, n: u64) -> Term {
        self.make(Kind::Value(self.text(&format!("{n:x}/8"))), &[usize])
    }
    /// A number as the length of an array: a constant of the type `usize`.
    pub fn length(&self, n: u64) -> Term {
        let common = self.lengths_known().get(usize::try_from(n).unwrap_or(usize::MAX)).copied();
        common.unwrap_or_else(|| self.new_length(self.primitive(Primitive::Usize), n))
    }
    /// The number that a constant stands for. `None`: it is not known.
    pub fn length_of(&self, term: Term) -> Option<u64> {
        let Kind::Value(text) = self.kind(term) else {
            return None;
        };
        // They were made one after the other.
        let known = self.lengths_known();
        let place = term.bits.wrapping_sub(known[0].bits);
        if known.get(place as usize) == Some(&term) {
            return Some(u64::from(place));
        }
        u64::from_str_radix(self.text_of(text).split('/').next()?, 16).ok()
    }
    fn lengths_known(&self) -> &[Term] {
        &self.common().lengths
    }
    fn common(&self) -> &Common {
        self.common.get().expect("made by `new`")
    }
    pub fn erased(&self) -> Term {
        self.common().erased
    }
    pub fn error(&self) -> Term {
        self.common().error
    }
    /// `&str` with an erased lifetime.
    pub fn str_ref(&self) -> Term {
        self.common().str_ref
    }
    /// `()`.
    pub fn unit(&self) -> Term {
        self.common().unit
    }
    pub fn primitive(&self, which: Primitive) -> Term {
        self.common().primitives[which as usize]
    }
    /// Whether something with these flags is in a term of the table. Unlike `Terms::has` it also finds the variables
    /// that the tests write into the table, in the questions of a file and in what is compared: an `Asker` gets
    /// neither.
    pub fn has(&self, term: Term, flags: Flags) -> bool {
        self.node(term).flags.any_of(flags)
    }

    #[inline]
    /// Whether it names a lifetime of a binder that stands outside of it.
    pub fn is_open(&self, term: Term) -> bool {
        self.node(term).outer > 0
    }
    pub(crate) fn node(&self, term: Term) -> &Node {
        self.nodes.get_of(term.bits, term.generation)
    }
    #[inline]
    pub fn kind(&self, term: Term) -> Kind {
        self.node(term).kind
    }
    #[inline]
    pub fn children(&self, term: Term) -> &[Term] {
        &self.node(term).children
    }
    /// The term of this kind with these children, none of which belongs to a body.
    pub fn make(&self, kind: Kind, children: &[Term]) -> Term {
        let hash = hash_of(kind, children);
        let same = |i| self.nodes.get(i).is(kind, children);
        if let Some(there) = self.ids.find(hash, same) {
            return self.term(there);
        }
        let make = || self.nodes.push(Node::new(kind, children, |t| self.node(t)));
        match self.ids.enter(hash, same, make) {
            Entered::New(i) | Entered::There(i) => self.term(i),
        }
    }
    /// In test builds: panics if the number means another term by now.
    #[inline]
    pub(crate) fn check(&self, term: Term) {
        if Generation::ARE_CHECKED {
            self.nodes.get_of(term.bits, term.generation);
        }
    }
    /// The one that has this number now, and that is there.
    #[inline(always)]
    pub(crate) fn term(&self, number: u32) -> Term {
        Term { bits: number, generation: self.nodes.generation(number) }
    }
    /// The term with this number, as `Debug` shows it.
    pub fn nth(&self, number: u32) -> Option<Term> {
        self.nodes.find(number).map(|_| self.term(number))
    }
    /// How many terms there are.
    pub fn len(&self) -> u32 {
        self.nodes.count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn text(&self, text: &str) -> TextId {
        let mut texts = self.texts.lock().unwrap();
        if let Some(&there) = texts.numbers.get(text) {
            return there;
        }
        let new = match texts.free.pop() {
            Some(id) => {
                texts.all[id.0 as usize] = Some(text.into());
                id
            }
            None => {
                texts.all.push(Some(text.into()));
                TextId(texts.all.len() as u32 - 1)
            }
        };
        texts.numbers.insert(text.into(), new);
        texts.new.push(new);
        new
    }
    pub fn text_of(&self, id: TextId) -> String {
        let texts = self.texts.lock().unwrap();
        texts.all[id.0 as usize].as_deref().unwrap_or("?").to_string()
    }

    /// Makes room where terms are read quickest, for so many more than there are.
    pub fn settle(&mut self, more: usize) {
        self.nodes.settle(more);
    }
    /// Takes away all that was noted in terms because of answers and declarations. Goes together with new tables of
    /// `Known`, at a time when nobody asks.
    pub fn forget_notes(&self) {
        for (_, node) in self.nodes.iter() {
            node.marks.store(0, Relaxed);
            node.note.store(0, Relaxed);
        }
    }
}

// ---- giving terms up, see `tables.rs`
impl Global {
    /// Those that every project has.
    pub(crate) fn pinned(&self) -> impl Iterator<Item = Term> + '_ {
        let Common { erased, unit, primitives, error, str_ref, lengths } = self.common();
        [*erased, *unit, *error, *str_ref].into_iter().chain(primitives.iter().copied()).chain(lengths.iter().copied())
    }
    /// For tests: all that are there.
    pub fn all(&self) -> impl Iterator<Item = Term> + '_ {
        self.iter().map(|(term, _)| term)
    }
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Term, &Node)> {
        self.nodes.iter().map(|(i, node)| (self.term(i), node))
    }
    /// One more than the highest number.
    pub(crate) fn end(&self) -> u32 {
        self.nodes.len()
    }
    pub(crate) fn text_end(&mut self) -> usize {
        self.texts.get_mut().unwrap().all.len()
    }
    pub(crate) fn take_new(&mut self) -> Vec<Term> {
        let new = self.nodes.take_new();
        new.into_iter().map(|number| self.term(number)).collect()
    }
    /// `None`: it was given up.
    pub(crate) fn find_node(&self, term: Term) -> Option<&Node> {
        let node = self.nodes.find(term.bits)?;
        (self.nodes.generation(term.bits) == term.generation).then_some(node)
    }
    /// Gives a term up that nobody holds. Its children are still held by it.
    pub(crate) fn take(&mut self, term: Term, trial: Trial) -> Node {
        self.nodes.generation(term.bits).check(term.generation);
        let node = self.nodes.take(term.bits);
        self.ids.remove(hash_of(node.kind, &node.children), term.bits);
        // The type that it refers to knows the reference by its number.
        if let (Kind::Ref(mutability), &[_, to]) = (node.kind, &node.children[..]) {
            let shift = reference_shift(mutability);
            let is_goal = matches!(self.kind(to), Kind::Assoc(_));
            let note = self.nodes.get_mut(to.bits).note.get_mut();
            if !is_goal && (*note >> shift) as u32 == term.bits && !trial.has(Mistake::ReferenceStays) {
                *note &= !(0xFFFF_FFFF << shift);
            }
        }
        node
    }
    pub(crate) fn take_new_texts(&mut self) -> Vec<TextId> {
        std::mem::take(&mut self.texts.get_mut().unwrap().new)
    }
    pub(crate) fn has_text(&self, id: TextId) -> bool {
        self.texts
            .lock()
            .unwrap()
            .all
            .get(id.0 as usize)
            .is_some_and(|text| text.is_some())
    }
    /// Whether each reference that a type knows is there and is one to it.
    pub(crate) fn check_notes(&self) -> Result<(), String> {
        for (term, node) in self.iter() {
            let is_goal = matches!(node.kind, Kind::Assoc(_) | Kind::Trait(_) | Kind::NotTrait(_))
                || matches!(node.kind, Kind::ForAll(_) | Kind::WellFormed);
            let note = node.note.load(Relaxed);
            for mutability in [Mutability::Not, Mutability::Mut] {
                let known = (note >> reference_shift(mutability)) as u32;
                if is_goal || known == 0 {
                    continue;
                }
                let there = self.nodes.find(known);
                if !there.is_some_and(|n| n.is(Kind::Ref(mutability), &[self.erased(), term])) {
                    return Err(format!("the type {term:?} knows a reference {known} that is not one to it"));
                }
            }
        }
        Ok(())
    }
    pub(crate) fn text_count(&self) -> usize {
        self.texts.lock().unwrap().numbers.len()
    }
    pub(crate) fn take_text(&mut self, id: TextId) {
        let texts = self.texts.get_mut().unwrap();
        if let Some(text) = texts.all[id.0 as usize].take() {
            texts.numbers.remove(&text);
            texts.free.push(id);
        }
    }
    pub(crate) fn is_crowded(&self) -> bool {
        self.nodes.is_crowded()
    }
}
/// Where in the note of a type the reference to it stands.
pub(crate) fn reference_shift(mutability: Mutability) -> u32 {
    match mutability {
        Mutability::Not => 0,
        Mutability::Mut => 32,
    }
}

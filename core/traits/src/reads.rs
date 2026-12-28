//! What an answer, or whoever asks, has read: so that an edit can tell what may not hold any more.
//!
//! `Rows` stands between the solver and the implementation of `Items`, and notes each row that it hands out. The solver
//! has no other way to a row, so none can be forgotten.
use crate::{env::Envs, heads::*, ids::*, items::*, known::*, term::*};
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::{
    cell::{Cell, RefCell},
    hash::BuildHasher,
};

/// One thing that was read, in eight bytes, as there are several for each answer: what kind of thing, a number of 27
/// bits and one of 32.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Read(u64);

macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum ReadKind { $($(#[$doc])* $kind),* }
        impl ReadKind {
            const ALL: &'static [ReadKind] = &[$(ReadKind::$kind),*];
        }
    };
}
kinds! {
    /// The impls of a trait for types with some head. The second number is a hash of the head: two that collide cost a
    /// needless look.
    Bucket
    /// The impls of a trait for any type.
    Blanket
    /// Whether some impl of a trait specialises another.
    Special
    Impl
    Trait
    Assoc
    /// The declaration of a type: its parameters, bounds and what else is not in `Inside`.
    Adt
    /// See `items::Inside`.
    Inside
    Function
    /// The declaration of an opaque type.
    Opaque
    /// What is behind an opaque type.
    Hidden
    /// What a coroutine is.
    Coroutine
    /// What it keeps while it rests.
    Resting
    /// Another answer: the number of its table, and its own.
    Answer
    /// What another answer says about lifetimes.
    Lifetimes
    /// That a type is `Sized`, or makes sense, by all the declarations in it.
    Mark
    /// The same for all types that begin with this one, whatever its arguments.
    MarksOf
    /// Something that only the body which asks knows, or that is not known yet. What rests on it is not for others.
    Own
    /// All that was read for something that is remembered: see `Rows::group`.
    Group
}

impl Read {
    fn new(kind: ReadKind, small: u32, large: u32) -> Read {
        debug_assert!(small < 1 << 27);
        Read((kind as u64) << 59 | u64::from(small) << 32 | u64::from(large))
    }
    pub fn bucket(of: TraitId, head: Head) -> Read {
        Self::new(ReadKind::Bucket, of.0, (FxBuildHasher.hash_one(head) >> 32) as u32)
    }
    pub fn answer(table: usize, id: AnswerId) -> Read {
        Self::new(ReadKind::Answer, table as u32, id.0)
    }
    pub fn lifetimes(table: usize, id: AnswerId) -> Read {
        Self::new(ReadKind::Lifetimes, table as u32, id.0)
    }
    /// Anything that one number names.
    pub fn of(kind: ReadKind, number: u32) -> Read {
        Self::new(kind, 0, number)
    }
    pub(crate) const fn own() -> Read {
        Read((ReadKind::Own as u64) << 59)
    }

    pub fn kind(self) -> ReadKind {
        ReadKind::ALL[(self.0 >> 59) as usize]
    }
    pub fn number(self) -> u32 {
        self.0 as u32
    }
    /// The answer that was read, and the number of its table.
    pub fn as_answer(self) -> Option<(usize, AnswerId)> {
        (self.kind() == ReadKind::Answer).then(|| ((self.0 >> 32 & 0xF) as usize, AnswerId(self.number())))
    }
}
impl std::fmt::Debug for Read {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}({}, {})", self.kind(), self.0 >> 32 & 0x7FF_FFFF, self.number())
    }
}

/// What of the declaration of a type does not hang on what is in it, but for the variances.
#[derive(Clone, Copy)]
pub(crate) struct Declared<'w> {
    pub is_struct: bool,
    pub is_phantom: bool,
    pub is_manually_drop: bool,
    pub is_fundamental: bool,
    pub params: &'w [ParamKind],
    pub variances: &'w [Variance],
    pub clauses: &'w [Scheme],
}
/// What hangs on the fields of a type.
#[derive(Clone, Copy)]
pub(crate) struct Inside<'w> {
    pub has_unsafe_fields: bool,
    pub sized: Option<Scheme>,
    pub meta_sized: Option<Scheme>,
    pub discriminant: Option<Term>,
    pub last: Option<Scheme>,
    pub fields: &'w [Scheme],
}
/// What decides whether an impl may be about a goal. An edit that changes any of it removes the impl and adds another,
/// so it is covered by the lists of impls and is no read of its own.
#[derive(Clone, Copy)]
pub(crate) struct Header {
    pub krate: CrateId,
    pub is_negative: bool,
    pub is_default: bool,
    pub head: Scheme,
}

/// The rows of the project as the solver gets them.
pub(crate) struct Rows<'w, I> {
    items: &'w I,
    is_on: bool,
    is_quiet: Cell<bool>,
    reads: RefCell<Vec<Read>>,
    groups: RefCell<Groups>,
}

/// What was read for things that a body remembers and may use many times. Naming such a list takes one read; copying it
/// each time would grow without end in types that do.
#[derive(Default)]
struct Groups {
    all: Vec<Read>,
    /// Where each ends, and whether something in it is `Read::own`.
    ends: Vec<(u32, bool)>,
}
impl Groups {
    fn get(&self, i: u32) -> &[Read] {
        let i = i as usize;
        let start = if i == 0 { 0 } else { self.ends[i - 1].0 };
        &self.all[start as usize..self.ends[i].0 as usize]
    }
    fn is_own(&self, reads: &[Read]) -> bool {
        reads.iter().any(|read| match read.kind() {
            ReadKind::Own => true,
            ReadKind::Group => self.ends[read.number() as usize].1,
            _ => false,
        })
    }
    fn add(&mut self, reads: &mut [Read]) -> Option<Read> {
        if reads.len() <= 1 {
            return reads.first().copied();
        }
        reads.sort_unstable();
        let is_own = self.is_own(reads);
        let mut last = None;
        self.all.extend(reads.iter().filter(|&&read| last.replace(read) != Some(read)));
        self.ends.push((self.all.len() as u32, is_own));
        Some(Read::of(ReadKind::Group, self.ends.len() as u32 - 1))
    }
}

impl<'w, I: Items> Rows<'w, I> {
    pub fn new(items: &'w I) -> Self {
        Rows {
            items,
            is_on: false,
            is_quiet: Cell::new(false),
            reads: RefCell::default(),
            groups: RefCell::default(),
        }
    }
    pub fn switch(&mut self, on: bool) {
        self.is_on = on;
    }
    #[inline]
    pub fn is_on(&self) -> bool {
        self.is_on
    }
    #[inline]
    pub fn note(&self, read: Read) {
        if self.is_on && !self.is_quiet.get() {
            self.reads.borrow_mut().push(read);
        }
    }
    pub fn note_some(&self, read: Option<Read>) {
        if let Some(read) = read {
            self.note(read);
        }
    }
    fn note_one(&self, kind: ReadKind, number: u32) {
        self.note(Read::of(kind, number));
    }
    /// Until this is called again with what it gives back, nothing is noted: what is read stands for something that is
    /// noted as a whole.
    pub fn be_quiet(&self, quiet: bool) -> bool {
        self.is_quiet.replace(quiet)
    }
    /// How much was noted.
    pub fn read_count(&self) -> usize {
        self.reads.borrow().len()
    }
    /// What was noted, and from now on these instead.
    pub fn swap_reads(&self, others: Vec<Read>) -> Vec<Read> {
        self.reads.replace(others)
    }
    /// All that was noted since there were so many becomes one read, which is noted in its place. `None`: nothing was.
    pub fn group_since(&self, count: usize) -> Option<Read> {
        let mut reads = self.reads.borrow_mut();
        let read = self.groups.borrow_mut().add(&mut reads[count..])?;
        reads.truncate(count);
        reads.push(read);
        Some(read)
    }
    /// One read that stands for all of these.
    pub fn group(&self, mut reads: Vec<Read>) -> Option<Read> {
        self.groups.borrow_mut().add(&mut reads)
    }
    /// Whether something among them is only good for the body that asks.
    pub fn is_own(&self, reads: &[Read]) -> bool {
        self.groups.borrow().is_own(reads)
    }
    /// Each read once, and in the place of groups what is in them.
    pub fn tidy(&self, reads: &mut Vec<Read>) {
        let is_group = |read: &Read| read.kind() == ReadKind::Group;
        if reads.iter().any(is_group) {
            let groups = self.groups.borrow();
            let mut seen = FxHashSet::default();
            let mut todo: Vec<u32> = vec![];
            let mut sift = |read: &Read, todo: &mut Vec<u32>| {
                let is_group = is_group(read);
                if is_group && seen.insert(*read) {
                    todo.push(read.number());
                }
                !is_group
            };
            reads.retain(|read| sift(read, &mut todo));
            while let Some(group) = todo.pop() {
                reads.extend(groups.get(group).iter().copied().filter(|read| sift(read, &mut todo)));
            }
        }
        reads.sort_unstable();
        reads.dedup();
    }
    /// For another body.
    pub fn clear(&self) {
        self.reads.borrow_mut().clear();
        let mut groups = self.groups.borrow_mut();
        groups.all.clear();
        groups.ends.clear();
    }

    // ---- what never changes for a number, or is the solver's own
    pub fn terms(&self) -> &'w Global {
        self.items.terms()
    }
    pub fn envs(&self) -> &'w Envs {
        self.items.envs()
    }
    pub fn known(&self, rules: Rules, mode: Mode) -> &'w Known {
        self.items.known(rules, mode)
    }
    pub fn crate_of(&self, item: Item) -> CrateId {
        self.items.crate_of(item)
    }
    /// The items of core that the solver has to find: with another core nothing is kept.
    pub fn lang(&self) -> &'w Lang {
        self.items.lang()
    }
    pub fn name(&self, item: Item) -> String {
        self.items.name(item)
    }

    // ---- rows
    pub fn trait_(&self, id: TraitId) -> Option<&'w Trait> {
        self.note_one(ReadKind::Trait, id.0);
        self.items.trait_(id)
    }
    pub fn assoc(&self, id: AssocId) -> Option<&'w Assoc> {
        self.note_one(ReadKind::Assoc, id.0);
        self.items.assoc(id)
    }
    pub fn adt(&self, id: AdtId) -> Option<Declared<'w>> {
        self.note_one(ReadKind::Adt, id.0);
        self.items.adt(id).map(|a| Declared {
            is_struct: a.is_struct,
            is_phantom: a.is_phantom,
            is_manually_drop: a.is_manually_drop,
            is_fundamental: a.is_fundamental,
            params: &a.params,
            variances: &a.variances,
            clauses: &a.clauses,
        })
    }
    pub fn inside(&self, id: AdtId) -> Option<Inside<'w>> {
        self.note_one(ReadKind::Inside, id.0);
        self.items.adt(id).map(|a| Inside {
            has_unsafe_fields: a.has_unsafe_fields,
            sized: a.sized,
            meta_sized: a.meta_sized,
            discriminant: a.discriminant,
            last: a.last,
            fields: &a.fields,
        })
    }
    pub fn opaque(&self, id: OpaqueId) -> Option<Promised<'w>> {
        self.note_one(ReadKind::Opaque, id.0);
        self.items.opaque(id).map(|o| Promised {
            bounds: &o.bounds,
            inner_bounds: &o.inner_bounds,
            clauses: &o.clauses,
        })
    }
    /// The type behind an opaque type. Whoever finds none may have come too early.
    pub fn hidden(&self, id: OpaqueId) -> Option<Scheme> {
        self.note_one(ReadKind::Hidden, id.0);
        let hidden = self.items.opaque(id).and_then(|o| o.hidden);
        if hidden.is_none() {
            self.note(Read::own());
        }
        hidden
    }
    pub fn signature(&self, id: FnId) -> Option<&'w FnItem> {
        self.note_one(ReadKind::Function, id.0);
        self.items.signature(id)
    }
    pub fn coroutine(&self, id: CoroutineId) -> Option<CoroutineIs> {
        self.note_one(ReadKind::Coroutine, id.0);
        self.items
            .coroutine(id)
            .map(|c| CoroutineIs { kind: c.kind, is_movable: c.is_movable })
    }
    /// The types that a coroutine keeps while it rests.
    pub fn resting(&self, id: CoroutineId) -> Option<&'w [Scheme]> {
        self.note_one(ReadKind::Resting, id.0);
        self.items.coroutine(id).map(|c| &c.hidden[..])
    }
    pub fn impl_(&self, id: ImplId) -> &'w Impl {
        self.note_one(ReadKind::Impl, id.0);
        self.items.impl_(id)
    }
    pub fn header(&self, id: ImplId) -> Header {
        let &Impl { krate, is_negative, is_default, head, .. } = self.items.impl_(id);
        Header { krate, is_negative, is_default, head }
    }
    /// The impls of a trait that may fit a goal with this print, for types with these heads and for any type, one after
    /// the other as they are asked for.
    pub fn impls_like<H: Iterator<Item = Head> + Clone>(
        &self,
        of: TraitId,
        heads: H,
        goal: Print,
    ) -> impl Iterator<Item = ImplId> + use<'w, I, H> {
        if self.is_on {
            heads.clone().for_each(|head| self.note(Read::bucket(of, head)));
            self.note_one(ReadKind::Blanket, of.0);
        }
        let items = self.items;
        heads
            .map(move |head| items.impls(of, Some(head)))
            .chain(std::iter::once_with(move || items.impls(of, None)))
            .flat_map(move |bucket| bucket.fits(goal))
    }
    /// Whether there is any impl of a trait for types with this head, or for any type.
    pub fn has_impls(&self, of: TraitId, head: Option<Head>) -> bool {
        self.note(match head {
            Some(head) => Read::bucket(of, head),
            None => Read::of(ReadKind::Blanket, of.0),
        });
        !self.items.impls(of, head).is_empty()
    }
    pub fn has_special(&self, of: TraitId) -> bool {
        self.note_one(ReadKind::Special, of.0);
        self.items.has_special(of)
    }
}

/// What the declaration of an opaque type says.
#[derive(Clone, Copy)]
pub(crate) struct Promised<'w> {
    pub bounds: &'w [Scheme],
    pub inner_bounds: &'w [Scheme],
    pub clauses: &'w [Scheme],
}
#[derive(Clone, Copy)]
pub(crate) struct CoroutineIs {
    pub kind: CoroutineKind,
    pub is_movable: bool,
}

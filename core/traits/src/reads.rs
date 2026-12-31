//! What an answer, or whoever asks, has read: so that an edit can tell what may not hold any more.
//!
//! `Rows` stands between the solver and the implementation of `Items`, and notes each row that it hands out. The solver
//! has no other way to a row, so none can be forgotten.
use crate::{env::Envs, heads::*, ids::*, items::*, known::*, tables::Held, term::*, trial::*};
use derust_holding::{Generation, Holds};
use rustc_hash::{FxBuildHasher, FxHashSet};
use std::{
    cell::{Cell, RefCell},
    hash::BuildHasher,
};

/// One thing that was read, in eight bytes, as there are several for each answer: what kind of thing, a number of 27
/// bits and one of 32.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Read {
    bits: u64,
    /// Of a term.
    generation: Generation,
}

/// What kind of thing it is stands in the uppermost bits. A hash that multiplies carries bits only upwards, so there
/// they would be lost for whoever takes the upper half of it.
impl std::hash::Hash for Read {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.bits.rotate_left(5));
    }
}

macro_rules! kinds {
    ($($(#[$doc:meta])* $kind:ident)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum ReadKind { $($(#[$doc])* $kind),* }
        impl ReadKind { pub const ALL: &'static [ReadKind] = &[$(ReadKind::$kind),*];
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
    /// It hangs on what is only known while bodies are made, such as what is behind an opaque type.
    Late
}

impl Read {
    fn new(kind: ReadKind, small: u32, large: u32) -> Read {
        debug_assert!(small < 1 << 27);
        let bits = (kind as u64) << 59 | u64::from(small) << 32 | u64::from(large);
        Read { bits, generation: Generation::default() }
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
    /// See `ReadKind::Mark`.
    pub fn mark(term: Term) -> Read {
        Read { generation: term.generation(), ..Self::new(ReadKind::Mark, 0, term.number()) }
    }
    /// Any other thing that one number names.
    pub fn of(kind: ReadKind, number: u32) -> Read {
        Self::new(kind, 0, number)
    }
    pub(crate) fn own() -> Read {
        Self::new(ReadKind::Own, 0, 0)
    }
    pub(crate) fn late() -> Read {
        Self::new(ReadKind::Late, 0, 0)
    }

    pub fn kind(self) -> ReadKind {
        ReadKind::ALL[(self.bits >> 59) as usize]
    }
    pub fn number(self) -> u32 {
        self.bits as u32
    }
    /// What has to stay as long as somebody has read this: else its number would come to mean something else, and an
    /// edit of the new one would not find the reader.
    pub fn holds(self) -> Option<Held> {
        match self.kind() {
            ReadKind::Mark => Some(Held::Mark(Term::of_generation(self.number(), self.generation))),
            ReadKind::Answer => {
                let (table, id) = self.place_of_answer();
                Some(Held::Answer(table, id))
            }
            ReadKind::Lifetimes => {
                let (table, id) = self.place_of_answer();
                Some(Held::Lifetimes(table, id))
            }
            _ => None,
        }
    }
    /// The answer that was read, and the number of its table.
    pub fn as_answer(self) -> Option<(usize, AnswerId)> {
        (self.kind() == ReadKind::Answer).then(|| self.place_of_answer())
    }
    /// For those of an answer or its lifetimes.
    pub fn place_of_answer(self) -> (usize, AnswerId) {
        ((self.bits >> 32 & 0xF) as usize, AnswerId(self.number()))
    }
}
impl<T: From<Held>> Holds<T> for Read {
    fn each_held(&self, found: &mut dyn FnMut(T)) {
        self.holds().into_iter().for_each(|held| found(held.into()));
    }
}
impl std::fmt::Debug for Read {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}({}, {})", self.kind(), self.bits >> 32 & 0x7FF_FFFF, self.number())
    }
}

/// What of the declaration of a type does not hang on what is in it, but for `Reads::variances`.
#[derive(Clone, Copy)]
pub(crate) struct Declared<'w> {
    pub is_struct: bool,
    pub is_phantom: bool,
    pub is_manually_drop: bool,
    pub is_fundamental: bool,
    pub params: &'w [ParamKind],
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
    pub trial: Trial,
    is_on: bool,
    is_quiet: Cell<bool>,
    reads: RefCell<Vec<Read>>,
    /// Where the last one began to note.
    begun: Cell<usize>,
    groups: RefCell<Groups>,
    /// Late answers that were used in this body.
    touched: RefCell<FxHashSet<Read>>,
}

/// What was read for things that a body remembers and may use many times. Naming such a list takes one read; copying it
/// each time would grow without end in types that do.
#[derive(Default)]
struct Groups {
    all: Vec<Read>,
    ends: Vec<GroupEnd>,
}
/// Where a group ends in the list of all; it begins where the one before ends.
struct GroupEnd {
    at: usize,
    /// Something in it is `Read::own`.
    is_own: bool,
}
impl Groups {
    fn get(&self, i: u32) -> &[Read] {
        let i = i as usize;
        let start = i.checked_sub(1).map_or(0, |before| self.ends[before].at);
        &self.all[start..self.ends[i].at]
    }
    fn is_own(&self, reads: &[Read]) -> bool {
        reads.iter().any(|read| match read.kind() {
            ReadKind::Own => true,
            ReadKind::Group => self.ends[read.number() as usize].is_own,
            _ => false,
        })
    }
    fn add(&mut self, reads: &[Read]) -> Read {
        let is_own = self.is_own(reads);
        self.all.extend_from_slice(reads);
        self.ends.push(GroupEnd { at: self.all.len(), is_own });
        Read::of(ReadKind::Group, self.ends.len() as u32 - 1)
    }
}

impl<'w, I: Items> Rows<'w, I> {
    pub fn new(items: &'w I) -> Self {
        Rows {
            items,
            trial: Trial::default(),
            is_on: false,
            is_quiet: Cell::new(false),
            reads: RefCell::default(),
            begun: Cell::new(0),
            groups: RefCell::default(),
            touched: RefCell::default(),
        }
    }
    pub fn switch(&mut self, on: bool) {
        const AT_FIRST: usize = 256;
        self.is_on = on;
        if on {
            self.reads.get_mut().reserve(AT_FIRST);
        }
    }
    #[inline]
    pub fn is_on(&self) -> bool {
        self.is_on
    }
    #[inline]
    pub fn note(&self, read: Read) {
        // That an answer is not for others counts also if nobody wants to know what was read.
        let tells_own = matches!(read.kind(), ReadKind::Own | ReadKind::Group);
        if (self.is_on || tells_own) && !self.is_quiet.get() {
            if self.trial.has(Mistake::NotNoted(read.kind())) {
                return;
            }
            let mut reads = self.reads.borrow_mut();
            // Many ask the same thing twice in a row. But not if somebody else asked before.
            let is_first = reads.len() <= self.begun.get() && !self.trial.has(Mistake::BeginningForgotten);
            if is_first || reads.last() != Some(&read) {
                reads.push(read);
            }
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
    pub fn is_quiet(&self) -> bool {
        self.is_quiet.get()
    }
    /// Somebody begins to work on something, within what others are working on. All note into one list, the innermost
    /// last, so that no list has to grow. How much was noted before.
    pub fn begin(&self) -> usize {
        let count = self.reads.borrow().len();
        self.begun.set(count);
        count
    }
    /// All that was noted since there were so many becomes one read, which is noted in its place. `None`: nothing was.
    pub fn group_since(&self, count: usize) -> Option<Read> {
        let mut reads = self.reads.borrow_mut();
        if reads.len() > count + 1 {
            let read = self.groups.borrow_mut().add(&reads[count..]);
            reads.truncate(count);
            reads.push(read);
        }
        reads.get(count).copied()
    }
    /// Whether something noted since then is only good for the body that asks.
    pub fn is_own_since(&self, count: usize) -> bool {
        self.groups.borrow().is_own(&self.reads.borrow()[count..])
    }
    /// Takes out what was noted since there were so many: each read once but for `without`, and in the place of groups
    /// what is in them.
    pub fn take_since(&self, count: usize, without: &[Option<Read>]) -> Box<[Read]> {
        const FEW: usize = 16;
        let mut reads = self.reads.borrow_mut();
        if reads.len() == count {
            return Box::default();
        }
        let is_group = |read: &Read| read.kind() == ReadKind::Group;
        if reads[count..].iter().any(is_group) {
            let groups = self.groups.borrow();
            let mut seen = FxHashSet::default();
            let mut at = count;
            while let Some(&read) = reads.get(at) {
                if !is_group(&read) {
                    at += 1;
                    continue;
                }
                reads.swap_remove(at);
                if seen.insert(read) {
                    reads.extend_from_slice(groups.get(read.number()));
                }
            }
        }
        if reads.len() - count > FEW {
            reads[count..].sort_unstable();
        }
        let is_sorted = reads.len() - count > FEW;
        let mut end = count;
        for i in count..reads.len() {
            let read = reads[i];
            let is_there = if is_sorted {
                end > count && reads[end - 1] == read
            } else {
                reads[count..end].contains(&read)
            };
            if !is_there && !without.contains(&Some(read)) {
                reads[end] = read;
                end += 1;
            }
        }
        let taken = reads[count..end].into();
        reads.truncate(count);
        taken
    }
    /// For another body.
    pub fn clear(&self) {
        self.reads.borrow_mut().clear();
        self.touched.borrow_mut().clear();
        let mut groups = self.groups.borrow_mut();
        groups.all.clear();
        groups.ends.clear();
    }

    // ---- what never changes for a number, or is the solver's own
    pub fn terms(&self) -> &'w Global {
        self.items.terms()
    }
    pub fn notes(&self) -> &'w Notes {
        self.items.notes()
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
    /// See `Items::allows_objects`. The answer belongs to the trait's row.
    pub fn allows_objects(&self, id: TraitId) -> bool {
        self.trait_(id).is_some() && self.items.allows_objects(id)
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
            clauses: &a.clauses,
        })
    }
    /// See `Items::variances`. The answer belongs to the row of the type.
    pub fn variances(&self, id: AdtId) -> &'w [Variance] {
        self.note_one(ReadKind::Adt, id.0);
        self.items.variances(id)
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
    /// See `Items::given_by_default_fn`. Whoever finds no type may have come too early here, too.
    pub fn given_by_default_fn(&self, id: AssocId) -> Option<Option<Scheme>> {
        let given = self.items.given_by_default_fn(id)?;
        self.note(Read::late());
        if given.is_none() {
            self.note(Read::own());
        }
        Some(given)
    }
    /// The type behind an opaque type. Whoever finds none may have come too early.
    pub fn hidden(&self, id: OpaqueId) -> Option<Scheme> {
        self.note_one(ReadKind::Hidden, id.0);
        self.note(Read::late());
        let hidden = self.items.hidden(id);
        if hidden.is_none() {
            self.note(Read::own());
        }
        hidden
    }
    /// Asks again for what is only known while bodies are made, for the sake of an answer that somebody else has made
    /// of
    /// it: so that the owner of the items learns that this body hangs on it too.
    fn touch(&self, read: Read) {
        match read.kind() {
            ReadKind::Hidden => drop(self.items.opaque(OpaqueId(read.number()))),
            ReadKind::Resting => drop(self.items.resting(CoroutineId(read.number()))),
            _ => {}
        }
    }
    /// An answer, or what one says about lifetimes, is used and hangs on such things, itself or through others.
    pub fn use_late(&self, read: Read) {
        if !self.is_on {
            return;
        }
        self.note(Read::late());
        if self.trial.has(Mistake::LateUntouched) {
            return;
        }
        let mut todo = vec![read];
        while let Some(read) = todo.pop() {
            if !self.touched.borrow_mut().insert(read) {
                continue;
            }
            let (table, id) = read.place_of_answer();
            let (rules, mode) = Known::of_index(table);
            let Some(made) = self.items.known(rules, mode).get(id).made() else {
                continue;
            };
            let reads = match read.kind() {
                ReadKind::Lifetimes => made.lifetimes.get().filter(|found| found.is_late).map(|found| &found.reads),
                _ => Some(&made.reads).filter(|_| made.is_late),
            };
            for &read in reads.into_iter().flatten() {
                self.touch(read);
                if matches!(read.kind(), ReadKind::Answer | ReadKind::Lifetimes) {
                    todo.push(read);
                }
            }
        }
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
        self.note(Read::late());
        let resting = self.items.resting(id);
        if resting.is_none() {
            self.note(Read::own());
        }
        resting
    }
    pub fn may_transmute(&self, args: &[Term]) -> bool {
        self.items.may_transmute(args)
    }
    pub fn recursion_limit(&self) -> u16 {
        self.items.recursion_limit()
    }
    pub fn impl_(&self, id: ImplId) -> &'w Impl {
        self.note_one(ReadKind::Impl, id.0);
        self.items.impl_(id)
    }
    /// `Items::value_of_impl`.
    pub fn value_of_impl(&self, id: ImplId, of: AssocId) -> Option<&'w AssocValue> {
        self.note_one(ReadKind::Impl, id.0);
        self.items.value_of_impl(id, of)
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
            let is_whole = !self.trial.has(Mistake::IntegersForgotten);
            heads
                .clone()
                .take(if is_whole { usize::MAX } else { 0 })
                .for_each(|head| self.note(Read::bucket(of, head)));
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

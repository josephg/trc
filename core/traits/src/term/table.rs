//! The terms of the project: one table, in arrays that lie in an image as they are. Threads add to it at the same time,
//! and read what is there without a lock.
use super::*;
use crate::trial::*;
use derust_rows::{hash::Ids, key::Key, util::VArr};
use std::sync::{
    atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed},
    Arc, Mutex,
};

impl Key for Term {
    type New = Term;
    #[inline(always)]
    fn new(row: usize) -> Term {
        Term::first(row as u32)
    }
    #[inline(always)]
    fn row_of(new: Term) -> usize {
        new.bits as usize
    }
    #[inline(always)]
    fn of_row(row: usize) -> Term {
        Term::first(row as u32)
    }
    #[inline(always)]
    fn row(self) -> usize {
        self.number() as usize
    }
}

pub struct Global {
    nodes: VArr<Node, Term>,
    /// The children of those that have many.
    kids: VArr<Term>,
    ids: Arc<Ids<16>>,
    /// The texts, one behind the other; where each begins and how long it is.
    letters: VArr<u8>,
    texts: VArr<[u32; 2]>,
    text_ids: Arc<Ids<1>>,
    free: Arc<Free>,
}
/// What was given up, to be given out again.
#[derive(Default)]
struct Free {
    terms: Mutex<Numbers>,
    texts: Mutex<Numbers>,
    /// Rows of children, by how many.
    kids: Mutex<rustc_hash::FxHashMap<u32, Vec<u32>>>,
    /// Whether anything was given up at all: else nobody needs a lock.
    is_any: AtomicU32,
}
#[derive(Default)]
struct Numbers {
    free: Vec<u32>,
    /// Those that were given out again since somebody asked what is new.
    used: Vec<u32>,
    /// All below were there then.
    known: u32,
}
impl Numbers {
    fn take_new(&mut self, end: u32) -> Vec<u32> {
        let mut new = std::mem::take(&mut self.used);
        new.extend(self.known..end);
        self.known = end;
        new
    }
}

/// What is noted beside the terms of the project while questions are asked. Of one time in which nothing changes: with
/// other declarations or answers there are others.
pub struct Notes {
    /// See `terms::Noted`.
    marks: VArr<AtomicU8, Term>,
    /// For a goal and an associated type: where its answer is, see `Known`. For any other type: the references to it,
    /// see `Terms::reference`.
    notes: VArr<AtomicU64, Term>,
}
/// More terms than any project has.
const MOST: usize = 1 << 27;

impl Default for Notes {
    fn default() -> Self {
        Notes { marks: VArr::lent(MOST), notes: VArr::lent(MOST) }
    }
}
impl Notes {
    #[inline]
    pub(crate) fn marks(&self, of: Term) -> &AtomicU8 {
        self.marks.row(of)
    }
    #[inline]
    pub(crate) fn note(&self, of: Term) -> &AtomicU64 {
        self.notes.row(of)
    }
}

impl Default for Global {
    fn default() -> Self {
        Self::new()
    }
}

impl Global {
    /// Empty but for those that every project has.
    pub fn new() -> Self {
        let terms = Self::to_be_filled();
        terms.begin();
        terms
    }
    /// For what an image holds.
    pub fn to_be_filled() -> Self {
        Global {
            nodes: VArr::new(MOST),
            kids: VArr::new(MOST),
            ids: Arc::default(),
            letters: VArr::new(1 << 28),
            texts: VArr::new(1 << 24),
            text_ids: Arc::default(),
            free: Arc::default(),
        }
    }
    /// Makes those that every project has, if no image has brought them.
    pub fn begin(&self) {
        if !self.is_empty() {
            return;
        }
        assert_eq!(self.make(Kind::Erased, &[]), Term::ERASED);
        assert_eq!(self.make(Kind::Tuple, &[]), Term::UNIT);
        assert_eq!(self.make(Kind::Error, &[]), Term::ERROR);
        for p in Primitive::ALL {
            assert_eq!(self.make(Kind::Primitive(p), &[]), Term::primitive(p));
        }
        let str_ref = [Term::ERASED, Term::primitive(Primitive::Str)];
        assert_eq!(self.make(Kind::Ref(Mutability::Not), &str_ref), Term::STR_REF);
        for n in 0..=Term::MOST_LENGTHS {
            assert_eq!(self.new_length(n.into()), Term::first(Term::LENGTHS + n));
        }
    }
    /// The same terms, for somebody else, with all that will be there.
    pub fn shared(&self) -> Self {
        Global {
            nodes: self.nodes.shared(),
            kids: self.kids.shared(),
            ids: self.ids.clone(),
            letters: self.letters.shared(),
            texts: self.texts.shared(),
            text_ids: self.text_ids.clone(),
            free: self.free.clone(),
        }
    }

    fn new_length(&self, n: u64) -> Term {
        self.make(Kind::Value(self.text(&format!("{n:x}/8"))), &[Term::primitive(Primitive::Usize)])
    }
    /// A number as the length of an array: a constant of the type `usize`.
    pub fn length(&self, n: u64) -> Term {
        if n <= Term::MOST_LENGTHS.into() {
            Term::first(Term::LENGTHS + n as u32)
        } else {
            self.new_length(n)
        }
    }
    /// The number that a constant stands for. `None`: it is not known.
    pub fn length_of(&self, term: Term) -> Option<u64> {
        let place = term.bits.wrapping_sub(Term::LENGTHS);
        if place <= Term::MOST_LENGTHS {
            return Some(place.into());
        }
        let Kind::Value(text) = self.kind(term) else {
            return None;
        };
        u64::from_str_radix(self.text_of(text).split('/').next()?, 16).ok()
    }
    pub fn erased(&self) -> Term {
        Term::ERASED
    }
    pub fn error(&self) -> Term {
        Term::ERROR
    }
    /// `&str` with an erased lifetime.
    pub fn str_ref(&self) -> Term {
        Term::STR_REF
    }
    /// `()`.
    pub fn unit(&self) -> Term {
        Term::UNIT
    }
    pub fn primitive(&self, which: Primitive) -> Term {
        Term::primitive(which)
    }
    /// Whether something with these flags is in a term of the table. Unlike `Terms::has` it also finds the variables
    /// that the tests write into the table, in the questions of a file and in what is compared: an `Asker` gets
    /// neither.
    pub fn has(&self, term: Term, flags: Flags) -> bool {
        self.node(term).flags.any_of(flags)
    }
    /// Whether it names a lifetime of a binder that stands outside of it.
    #[inline]
    pub fn is_open(&self, term: Term) -> bool {
        self.node(term).outer > 0
    }
    #[inline]
    pub(crate) fn node(&self, term: Term) -> &Node {
        let node = self.nodes.row(term);
        if Generation::ARE_CHECKED {
            node.generation.check(term.generation);
        }
        node
    }
    #[inline]
    pub fn kind(&self, term: Term) -> Kind {
        self.node(term).kind
    }
    #[inline]
    pub fn children(&self, term: Term) -> &[Term] {
        self.children_of(self.node(term))
    }
    #[inline]
    pub(crate) fn children_of<'a>(&'a self, node: &'a Node) -> &'a [Term] {
        node.children(|first, count| self.kids.slice(first as usize, count as usize))
    }
    /// The term of this kind with these children, none of which belongs to a body.
    pub fn make(&self, kind: Kind, children: &[Term]) -> Term {
        let is_it = |n| {
            let node = self.nodes.row(Term::first(n));
            node.kind == kind && same(self.children_of(node), children)
        };
        let new = || {
            let node = Node::new(kind, children, |t| self.node(t).said(), |list| self.add_kids(list));
            self.add(node)
        };
        self.term(self.ids.get(hash_of(kind, children), is_it, new))
    }
    fn add(&self, node: Node) -> u32 {
        if self.free.is_any.load(Relaxed) != 0 {
            let mut terms = self.free.terms.lock().unwrap();
            if let Some(n) = terms.free.pop() {
                terms.used.push(n);
                let place = Term::first(n);
                self.nodes.set(place, Node { generation: self.nodes.row(place).generation, ..node });
                return n;
            }
        }
        self.nodes.add(node).bits
    }
    fn add_kids(&self, list: &[Term]) -> u32 {
        if self.free.is_any.load(Relaxed) != 0 {
            let there = self.free.kids.lock().unwrap().get_mut(&(list.len() as u32)).and_then(|all| all.pop());
            if let Some(first) = there {
                (first..).zip(list).for_each(|(n, term)| self.kids.set(n as usize, *term));
                return first;
            }
        }
        self.kids.extend(list)
    }
    /// In test builds: panics if the number means another term by now.
    #[inline]
    pub(crate) fn check(&self, term: Term) {
        if Generation::ARE_CHECKED {
            self.node(term);
        }
    }
    /// The one that has this number now, and that is there.
    #[inline(always)]
    pub(crate) fn term(&self, number: u32) -> Term {
        let term = Term::first(number);
        if Generation::ARE_CHECKED {
            return Term { generation: self.nodes.row(term).generation, ..term };
        }
        term
    }
    /// The term with this number, as `Debug` shows it.
    pub fn nth(&self, number: u32) -> Option<Term> {
        let is_there = (number as usize) < self.nodes.len();
        (is_there && !self.nodes.row(Term::first(number)).flags.any_of(Flags::GONE)).then(|| self.term(number))
    }
    /// How many terms there are.
    pub fn len(&self) -> u32 {
        self.nodes.len() as u32 - self.free.terms.lock().unwrap().free.len() as u32
    }
    pub fn is_empty(&self) -> bool {
        self.nodes.len() == 0
    }

    pub fn text(&self, text: &str) -> TextId {
        let hash = FxBuildHasher.hash_one(text);
        let new = || {
            let first = self.letters.extend(text.as_bytes());
            let place = [first, text.len() as u32];
            if self.free.is_any.load(Relaxed) != 0 {
                let mut texts = self.free.texts.lock().unwrap();
                if let Some(n) = texts.free.pop() {
                    texts.used.push(n);
                    self.texts.set(n as usize, place);
                    return n;
                }
            }
            self.texts.add(place)
        };
        TextId(self.text_ids.get(hash, |n| self.text_of(TextId(n)) == text, new))
    }
    pub fn text_of(&self, id: TextId) -> &str {
        let [first, len] = self.texts[id.0 as usize];
        std::str::from_utf8(self.letters.slice(first as usize, len as usize)).expect("it was a text")
    }
}

// ---- giving terms up, see `tables.rs`
impl Global {
    /// Those that every project has.
    pub(crate) fn pinned(&self) -> impl Iterator<Item = Term> + '_ {
        (0..Term::PINNED).map(Term::first)
    }
    /// For tests: all that are there.
    pub fn all(&self) -> impl Iterator<Item = Term> + '_ {
        (0..self.end()).filter_map(|n| self.nth(n))
    }
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Term, &Node)> {
        self.all().map(|term| (term, self.node(term)))
    }
    /// One more than the highest number.
    pub(crate) fn end(&self) -> u32 {
        self.nodes.len() as u32
    }
    pub(crate) fn text_end(&mut self) -> usize {
        self.texts.len()
    }
    pub(crate) fn take_new(&mut self) -> Vec<Term> {
        let new = self.free.terms.lock().unwrap().take_new(self.end());
        new.into_iter().map(|number| self.term(number)).collect()
    }
    /// `None`: it was given up.
    pub(crate) fn find_node(&self, term: Term) -> Option<&Node> {
        (self.nth(term.bits)? == term).then(|| self.nodes.row(term))
    }
    /// What it holds.
    pub(crate) fn parts(&self, term: Term) -> (Kind, &[Term]) {
        (self.kind(term), self.children(term))
    }
    /// Gives a term up that nobody holds: its kind and children, which are still held by it.
    pub(crate) fn free(&mut self, notes: &Notes, term: Term, trial: Trial) -> (Kind, Vec<Term>) {
        let node = *self.node(term);
        let children = self.children_of(&node).to_vec();
        self.ids.remove(hash_of(node.kind, &children), term.bits);
        let mut generation = node.generation;
        generation.end();
        let gone = Node { kind: Kind::Erased, count: 0, flags: Flags::GONE, generation, ..node };
        self.nodes.set(term, gone);
        self.free.is_any.store(1, Relaxed);
        self.free.terms.lock().unwrap().free.push(term.bits);
        if children.len() > Node::FEW {
            self.free.kids.lock().unwrap().entry(node.count).or_default().push(node.first);
        }
        notes.marks(term).store(0, Relaxed);
        notes.note(term).store(0, Relaxed);
        // The type that it refers to knows the reference by its number.
        if let (Kind::Ref(mutability), &[_, to]) = (node.kind, &children[..]) {
            let shift = reference_shift(mutability);
            let is_goal = matches!(self.kind(to), Kind::Assoc(_));
            let note = notes.note(to);
            let known = note.load(Relaxed);
            if !is_goal && (known >> shift) as u32 == term.bits && !trial.has(Mistake::ReferenceStays) {
                note.store(known & !(0xFFFF_FFFF << shift), Relaxed);
            }
        }
        (node.kind, children)
    }
    pub(crate) fn take_new_texts(&mut self) -> Vec<TextId> {
        let new = self.free.texts.lock().unwrap().take_new(self.texts.len() as u32);
        new.into_iter().map(TextId).collect()
    }
    pub(crate) fn has_text(&self, id: TextId) -> bool {
        (id.0 as usize) < self.texts.len() && self.texts[id.0 as usize] != Self::NO_TEXT
    }
    const NO_TEXT: [u32; 2] = [u32::MAX, 0];
    /// Whether each reference that a type knows is there and is one to it.
    pub(crate) fn check_notes(&self, notes: &Notes) -> Result<(), String> {
        for (term, node) in self.iter() {
            let is_goal = matches!(node.kind, Kind::Assoc(_) | Kind::Trait(_) | Kind::NotTrait(_))
                || matches!(node.kind, Kind::ForAll(_) | Kind::WellFormed);
            let note = notes.note(term).load(Relaxed);
            for mutability in [Mutability::Not, Mutability::Mut] {
                let known = (note >> reference_shift(mutability)) as u32;
                if is_goal || known == 0 {
                    continue;
                }
                let is_one = |n: Term| self.kind(n) == Kind::Ref(mutability) && self.children(n) == [Term::ERASED, term];
                if !self.nth(known).is_some_and(is_one) {
                    return Err(format!("the type {term:?} knows a reference {known} that is not one to it"));
                }
            }
        }
        Ok(())
    }
    pub(crate) fn text_count(&self) -> usize {
        self.texts.len() - self.free.texts.lock().unwrap().free.len()
    }
    pub(crate) fn free_text(&mut self, id: TextId) {
        if !self.has_text(id) {
            return;
        }
        self.text_ids.remove(FxBuildHasher.hash_one(self.text_of(id)), id.0);
        self.texts.set(id.0 as usize, Self::NO_TEXT);
        self.free.is_any.store(1, Relaxed);
        self.free.texts.lock().unwrap().free.push(id.0);
    }
}

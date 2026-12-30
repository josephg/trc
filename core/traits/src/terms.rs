//! The terms as one body sees them: those of the project and its own.
use crate::{ids::Item, term::*};
use hashbrown::HashTable;
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::atomic::Ordering::Relaxed;

/// Properties of a type that are worked out once and kept with it, by where their two bits stand in `Node::marks`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Noted {
    /// See `solve/marks.rs`.
    Sized = 0,
    Formed = 2,
    /// The solver does not use these: they are for who reads bodies.
    Copy = 4,
    NeedsDrop = 6,
}

const HOLDS: u8 = 1;
const HOLDS_NOT: u8 = 2;

/// Terms with the variables of one body.
#[derive(Default)]
struct Local {
    nodes: Vec<Node>,
    ids: HashTable<u32>,
}

impl Local {
    /// A table that one large body has blown up is not kept: emptying it would cost every later body.
    const KEPT: usize = 8000;

    fn clear(&mut self) {
        self.nodes.clear();
        if self.ids.capacity() > Self::KEPT {
            self.ids = HashTable::default();
        } else {
            self.ids.clear();
        }
    }
}

pub struct Terms<'w> {
    pub global: &'w Global,
    local: Local,
}

/// Walks remember the parts that they have seen only from so many steps on: most terms are small.
const SMALL: u32 = 64;

/// What parts of a term were replaced by, by the number of binders around them.
type Replaced = FxHashMap<(Term, u16), Term>;

impl<'w> Terms<'w> {
    pub fn new(global: &'w Global) -> Self {
        Terms { global, local: Local::default() }
    }
    /// Forgets the terms of the body.
    pub(crate) fn clear(&mut self) {
        self.local.clear();
    }

    #[inline]
    pub(crate) fn node(&self, term: Term) -> &Node {
        if term.is_local() {
            &self.local.nodes[term.place()]
        } else {
            self.global.node(term)
        }
    }
    #[inline]
    pub fn kind(&self, term: Term) -> Kind {
        self.node(term).kind
    }
    #[inline]
    pub fn children(&self, term: Term) -> &[Term] {
        &self.node(term).children
    }
    #[inline]
    pub fn kind_and_children(&self, term: Term) -> (Kind, &[Term]) {
        let node = self.node(term);
        (node.kind, &node.children)
    }
    #[inline]
    pub fn child(&self, term: Term, i: usize) -> Term {
        self.node(term).children[i]
    }
    #[inline(always)]
    pub fn has(&self, term: Term, flags: Flags) -> bool {
        let flags = if term.is_local() {
            flags
        } else {
            flags.without(Flags::OF_BODY)
        };
        flags != Flags::NONE && self.node(term).flags.any_of(flags)
    }
    /// Whether it names a lifetime of a binder that stands outside of it.
    pub fn is_open(&self, term: Term) -> bool {
        self.node(term).outer > 0
    }
    /// How many terms the body has of its own.
    pub fn own_len(&self) -> usize {
        self.local.nodes.len()
    }
    /// A goal without the `for<..>` around it.
    pub fn inside_for(&self, goal: Term) -> Term {
        match self.kind(goal) {
            Kind::ForAll(_) => self.child(goal, 0),
            _ => goal,
        }
    }

    // ---- what a term with variables came to be

    /// Of one that is there.
    #[inline]
    fn of_bits(&self, bits: u32) -> Term {
        let local = Term::local(bits as usize);
        if local.bits() == bits {
            local
        } else {
            self.global.term(bits)
        }
    }
    /// What the term was with all bindings put in, and how many bindings there had been then.
    pub(crate) fn resolved(&self, term: Term) -> (u32, Term) {
        if !term.is_local() {
            return (0, term);
        }
        let note = self.node(term).note.load(Relaxed);
        ((note >> 32) as u32, self.of_bits(note as u32))
    }
    pub(crate) fn set_resolved(&self, term: Term, bindings: u32, to: Term) {
        if term.is_local() {
            self.node(term)
                .note
                .store(u64::from(bindings) << 32 | u64::from(to.bits()), Relaxed);
        }
    }

    // ---- what others note with a type

    /// Whether the type has a property, if somebody has noted that.
    pub fn noted(&self, term: Term, what: Noted) -> Option<bool> {
        match self.node(term).marks.load(Relaxed) >> what as u8 & (HOLDS | HOLDS_NOT) {
            0 => None,
            bits => Some(bits == HOLDS),
        }
    }
    /// For a type with variables it is right only as long as it cannot change with them.
    pub fn note(&self, term: Term, what: Noted, holds: bool) {
        let bits = if holds { HOLDS } else { HOLDS_NOT };
        self.node(term).marks.fetch_or(bits << what as u8, Relaxed);
    }

    // ---- making terms

    /// The term of this kind with these children. Variables and slots are not made here, but by `Asker`.
    pub fn make(&mut self, kind: Kind, children: &[Term]) -> Term {
        debug_assert!(kind.variable().is_none() && !matches!(kind, Kind::Slot(..)), "made by number");
        if !matches!(kind, Kind::LifetimeVar(_)) && !children.iter().any(|t| t.is_local()) {
            debug_assert!(!children.iter().any(|&t| self.global.has(t, Flags::OF_BODY)), "a variable is in the table");
            return self.global.make(kind, children);
        }
        let hash = hash_of(kind, children);
        let nodes = &self.local.nodes;
        if let Some(&i) = self.local.ids.find(hash, |&i| nodes[i as usize].is(kind, children)) {
            return Term::local(i as usize);
        }
        let new = nodes.len();
        let node = Node::new(kind, children, |t| self.node(t));
        self.local.nodes.push(node);
        let nodes = &self.local.nodes;
        self.local.ids.insert_unique(hash, new as u32, |&i| {
            let node = &nodes[i as usize];
            hash_of(node.kind, &node.children)
        });
        Term::local(new)
    }
    /// A term of this kind with the children of another one.
    pub fn make_with_children_of(&mut self, kind: Kind, other: Term) -> Term {
        let children = self.node(other).children.clone();
        self.make(kind, &children)
    }
    /// A term of the body without children, which only the caller will find again.
    pub(crate) fn make_unlisted(&mut self, kind: Kind) -> Term {
        let node = Node::new(kind, &[], |t| self.node(t));
        self.local.nodes.push(node);
        Term::local(self.local.nodes.len() - 1)
    }
    /// `&to` or `&mut to`, with any lifetime. Asked for so often that a type of the project keeps both, where a goal
    /// has its answer.
    pub fn reference(&mut self, mutability: Mutability, to: Term) -> Term {
        let erased = self.global.erased();
        // An associated type is a type and a goal: its answer goes first.
        if to.is_local() || matches!(self.kind(to), Kind::Assoc(_)) {
            return self.make(Kind::Ref(mutability), &[erased, to]);
        }
        let note = &self.global.node(to).note;
        let shift = reference_shift(mutability);
        let there = (note.load(Relaxed) >> shift) as u32;
        // No reference is the very first term, so 0 says that there is none yet.
        if there != 0 {
            return self.global.term(there);
        }
        let made = self.global.make(Kind::Ref(mutability), &[erased, to]);
        note.fetch_or(u64::from(made.bits()) << shift, Relaxed);
        made
    }

    // ---- replacing parts

    /// Rebuilds the term where `f` has something to say. `f` gets the number of binders passed, and says `None` to look
    /// inside. Equal parts are one node, and a type may hold the same part twice at every level: so each is done once.
    pub fn map(&mut self, term: Term, f: &mut impl FnMut(&mut Self, Term, u16) -> Option<Term>) -> Term {
        self.map_in(term, 0, f, &mut (0, Replaced::default()))
    }
    fn map_in(
        &mut self,
        term: Term,
        depth: u16,
        f: &mut impl FnMut(&mut Self, Term, u16) -> Option<Term>,
        done: &mut (u32, Replaced),
    ) -> Term {
        done.0 += 1;
        let is_large = done.0 > SMALL;
        if is_large {
            if let Some(&there) = done.1.get(&(term, depth)) {
                return there;
            }
        }
        if let Some(new) = f(self, term, depth) {
            return new;
        }
        let node = self.node(term);
        if node.children.is_empty() {
            return term;
        }
        let inside = depth + u16::from(node.kind.binds());
        let new = self.map_children(term, |terms, child| terms.map_in(child, inside, f, done));
        if is_large {
            done.1.insert((term, depth), new);
        }
        new
    }
    /// The term with other children.
    pub(crate) fn map_children(&mut self, term: Term, mut f: impl FnMut(&mut Self, Term) -> Term) -> Term {
        const FEW: usize = 7;
        let node = self.node(term);
        let (kind, len) = (node.kind, node.children.len());
        let (mut few, mut many) = ([term; FEW], vec![]);
        // First the old ones, as `f` may add terms.
        let new = if let Some(few) = few.get_mut(..len) {
            few.copy_from_slice(&node.children);
            few
        } else {
            many.extend_from_slice(&node.children);
            &mut many[..]
        };
        let mut same = true;
        for place in new.iter_mut() {
            let child = *place;
            *place = f(self, child);
            same &= *place == child;
        }
        if same {
            term
        } else {
            self.make(kind, new)
        }
    }
    /// Like `map`, for an `f` that says something else at every place, such as a new lifetime.
    pub fn map_each(&mut self, term: Term, f: &mut impl FnMut(&mut Self, Term) -> Option<Term>) -> Term {
        if let Some(new) = f(self, term) {
            return new;
        }
        self.map_children(term, |terms, child| terms.map_each(child, f))
    }
    /// With `Erased` for every free lifetime.
    pub fn erase(&mut self, term: Term) -> Term {
        self.map(term, &mut |terms, t, _| {
            if !terms.has(t, Flags::LIFETIME) {
                return Some(t);
            }
            let is_free = matches!(terms.kind(t), Kind::Named(_) | Kind::Static | Kind::LifetimeVar(_));
            is_free.then(|| terms.global.erased())
        })
    }
    /// Renumbers the lifetimes that the binder right around these terms binds, in the order in which they turn up.
    /// Gives the number that each one had.
    pub fn in_order(&mut self, all: &mut [Term]) -> Vec<u16> {
        let mut order: Vec<u16> = vec![];
        for term in all {
            *term = self.map(*term, &mut |terms, t, depth| {
                let node = terms.node(t);
                if u16::from(node.outer) <= depth {
                    return Some(t);
                }
                let which = node.kind.bound_at(depth)?;
                let place = order.iter().position(|other| *other == which).unwrap_or_else(|| {
                    order.push(which);
                    order.len() - 1
                });
                Some(terms.global.make(Kind::Bound(depth, place as u16), &[]))
            });
        }
        order
    }
    /// The same term within so many more binders, none of which binds a lifetime of it.
    pub fn inwards(&mut self, term: Term, by: u16) -> Term {
        if by == 0 || self.node(term).outer == 0 {
            return term;
        }
        self.map(term, &mut |terms, t, depth| {
            let node = terms.node(t);
            if u16::from(node.outer) <= depth {
                return Some(t);
            }
            match node.kind {
                Kind::Bound(outwards, i) if outwards >= depth => {
                    Some(terms.global.make(Kind::Bound(outwards + by, i), &[]))
                }
                _ => None,
            }
        })
    }
    /// Puts these in the place of the lifetimes that the binder around `body` binds.
    pub fn open(&mut self, body: Term, with: &[Term]) -> Term {
        self.map(body, &mut |terms, t, depth| {
            let node = terms.node(t);
            if u16::from(node.outer) <= depth {
                return Some(t);
            }
            node.kind.bound_at(depth).map(|i| terms.inwards(with[i as usize], depth))
        })
    }

    // ---- looking at parts

    /// Every part once; `f` says whether to look inside.
    pub fn visit(&self, term: Term, f: &mut impl FnMut(Term) -> bool) {
        self.visit_in(term, f, &mut (0, FxHashSet::default()));
    }
    fn visit_in(&self, term: Term, f: &mut impl FnMut(Term) -> bool, seen: &mut (u32, FxHashSet<Term>)) {
        seen.0 += 1;
        if seen.0 > SMALL && !seen.1.insert(term) {
            return;
        }
        if f(term) {
            for &child in self.children(term) {
                self.visit_in(child, f, seen);
            }
        }
    }
    /// Every place, in order.
    pub fn visit_each(&self, term: Term, f: &mut impl FnMut(Term) -> bool) {
        if f(term) {
            for &child in self.children(term) {
                self.visit_each(child, f);
            }
        }
    }

    /// For traces and tests: the term nearly as one would write it.
    pub fn show(&self, term: Term, name: &dyn Fn(Item) -> String) -> String {
        crate::show::Show { terms: self, name }.term(term)
    }
}

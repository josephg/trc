//! What tells impls apart at a glance, and the lists of impls that are sorted by it.
use crate::{ids::*, term::*, terms::Terms};
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::hash::BuildHasher;

/// What stands at the outside of a type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Head {
    Primitive(Primitive),
    Adt(AdtId),
    Foreign(ForeignId),
    Array,
    Slice,
    Ref(Mutability),
    Pointer(Mutability),
    /// By how many types it has.
    Tuple(usize),
    /// By how many types it has, what it gives back included.
    FnPointer(FnHeader, usize),
    Function(FnId),
    Closure(ClosureId),
    AsyncClosure(AsyncClosureId),
    Coroutine(CoroutineId),
    Witness(CoroutineId),
    /// By its main trait, if it has one.
    Dyn(Option<TraitId>),
    UnsafeBinder(u16),
    /// The value of a constant.
    Value(TextId),
}

impl Head {
    /// `None`: any type may stand there.
    pub fn of(terms: &Terms, term: Term) -> Option<Head> {
        let len = || terms.children(term).len();
        Some(match terms.kind(term) {
            Kind::Primitive(p) => Head::Primitive(p),
            Kind::Adt(id) => Head::Adt(id),
            Kind::Foreign(id) => Head::Foreign(id),
            Kind::Array => Head::Array,
            Kind::Slice => Head::Slice,
            Kind::Ref(mutability) => Head::Ref(mutability),
            Kind::Pointer(mutability) => Head::Pointer(mutability),
            Kind::Tuple => Head::Tuple(len()),
            Kind::FnPointer(header, _) => Head::FnPointer(header, len()),
            Kind::Function(id) => Head::Function(id),
            Kind::Closure(id) => Head::Closure(id),
            Kind::AsyncClosure(id) => Head::AsyncClosure(id),
            Kind::Coroutine(id) => Head::Coroutine(id),
            Kind::Witness(id) => Head::Witness(id),
            Kind::Dyn => Head::Dyn(main_trait(terms, term).map(|(id, _)| id)),
            Kind::UnsafeBinder(lifetimes) => Head::UnsafeBinder(lifetimes),
            Kind::Value(text) => Head::Value(text),
            Kind::Pattern(_) => return Head::of(terms, terms.child(term, 0)),
            _ => return None,
        })
    }
}

/// The main trait of a `dyn` type, and the part of the type that names it.
pub(crate) fn main_trait(terms: &Terms, dyn_type: Term) -> Option<(TraitId, Term)> {
    terms.children(dyn_type)[1..].iter().find_map(|&part| match terms.kind(part) {
        Kind::DynTrait(id, _) => Some((id, part)),
        _ => None,
    })
}

/// The heads of the arguments after `Self`, then of the first children of `Self`, one byte each. 0: anything. Two
/// prints that do not fit belong to a goal and an impl that do not either.
#[derive(Clone, Copy, Debug)]
pub struct Print([u8; Print::LEN]);

impl Print {
    const LEN: usize = 8;
    const ARGUMENTS: usize = 4;

    /// Of a goal about a trait or the head of an impl. `shallow` puts in what a variable is bound to.
    pub fn of(terms: &Terms, goal: Term, shallow: impl Fn(Term) -> Term) -> Print {
        let byte = |t: Term| match Head::of(terms, shallow(t)) {
            Some(head) => (FxBuildHasher.hash_one(head) >> 56) as u8 | 1,
            None => 0,
        };
        let arguments = terms.children(goal);
        let me = shallow(arguments[0]);
        let own = byte(me);
        let mut print = [0; Self::LEN];
        for (i, place) in print[..Self::ARGUMENTS].iter_mut().enumerate() {
            *place = arguments.get(i + 1).map_or(own, |&a| byte(a));
        }
        if !matches!(terms.kind(me), Kind::FnPointer(..) | Kind::Dyn) {
            for (place, &child) in print[Self::ARGUMENTS..].iter_mut().zip(terms.children(me)) {
                *place = byte(child);
            }
        }
        Print(print)
    }
    fn fits(&self, other: &Print) -> bool {
        self.0.iter().zip(&other.0).all(|(&a, &b)| a == 0 || b == 0 || a == b)
    }
}

/// Impls of one trait: those whose `Self` has one head, or those for any type.
#[derive(Default)]
pub struct Bucket {
    all: Vec<Entry>,
    sorted: Option<Sorted>,
}

#[derive(Clone, Copy)]
struct Entry {
    print: Print,
    id: ImplId,
}

/// The same by that place in their prints which tells most of them apart.
struct Sorted {
    place: usize,
    by: FxHashMap<u8, Vec<Entry>>,
    /// Those that have anything there.
    any: Vec<Entry>,
}

impl Sorted {
    fn new(all: &[Entry]) -> Self {
        let different = |&place: &usize| {
            let mut bytes: Vec<u8> = all.iter().map(|e| e.print.0[place]).collect();
            bytes.sort();
            bytes.dedup();
            bytes.len()
        };
        let place = (0..Print::LEN).max_by_key(different).unwrap_or(0);
        let mut sorted = Sorted { place, by: FxHashMap::default(), any: vec![] };
        for &entry in all {
            sorted.add(entry);
        }
        sorted
    }
    fn add(&mut self, entry: Entry) {
        match entry.print.0[self.place] {
            0 => self.any.push(entry),
            byte => self.by.entry(byte).or_default().push(entry),
        }
    }
}

impl Bucket {
    /// With so many or fewer it is quicker to look at each.
    const UNSORTED: usize = 16;

    /// `head`: that of the impl, a goal about its trait.
    pub fn add(&mut self, terms: &Terms, head: Term, id: ImplId) {
        let entry = Entry { print: Print::of(terms, head, |t| t), id };
        self.all.push(entry);
        match &mut self.sorted {
            Some(sorted) => sorted.add(entry),
            None if self.all.len() > Self::UNSORTED => self.sorted = Some(Sorted::new(&self.all)),
            None => {}
        }
    }
    pub fn remove(&mut self, id: ImplId) {
        self.all.retain(|entry| entry.id != id);
        self.sorted = (self.all.len() > Self::UNSORTED).then(|| Sorted::new(&self.all));
    }
    pub fn all(&self) -> impl Iterator<Item = ImplId> + '_ {
        self.all.iter().map(|entry| entry.id)
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    /// The impls that heads do not exclude for a goal with this print.
    pub fn fits(&self, goal: Print) -> impl Iterator<Item = ImplId> + '_ {
        let (first, second): (&[Entry], &[Entry]) = match &self.sorted {
            Some(sorted) if goal.0[sorted.place] != 0 => {
                (sorted.by.get(&goal.0[sorted.place]).map_or(&[], |v| v), &sorted.any)
            }
            _ => (&self.all, &[]),
        };
        first.iter().chain(second).filter(move |e| goal.fits(&e.print)).map(|e| e.id)
    }
}

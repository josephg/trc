//! The bounds in scope. What each mentions is worked out once, when a set of bounds is entered, and kept with it.
use crate::{arena::Arena, ids::*, items::Scheme, tables::Held, term::*, trial::*};
use derust_holding::{holds, holds_nothing, Holds, Weak};
use hashbrown::HashTable;
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::{
    hash::BuildHasher,
    sync::{Mutex, OnceLock, RwLock},
};

#[derive(Debug)]
pub struct Env {
    clauses: Vec<Scheme>,
    /// The parameters that are `Sized` by one of them.
    sized: Params,
    parts: Box<[Part]>,
    cuts: Cuts,
    /// The sets that were cut down to this one. They only know it: who asks under it holds it.
    cut_from: Weak<Mutex<Vec<EnvId>>>,
}
holds! { impl<T: From<Held>> Holds<T> for struct Env { clauses, sized, parts, cuts, cut_from } }

/// Bounds that hang together: each shares a parameter with another one of them, and none with any bound outside.
#[derive(Debug)]
struct Part {
    params: Params,
    /// Their places in the set.
    clauses: Vec<usize>,
    /// One of them can be met by goals without parameters.
    always: bool,
}
holds_nothing!(Part);

/// The sets that a set was cut down to, by the parts that are left.
#[derive(Debug)]
enum Cuts {
    Few(Box<[OnceLock<EnvId>]>),
    Many(RwLock<FxHashMap<Box<[bool]>, EnvId>>),
}
// It only knows them.
holds_nothing!(Cuts);

impl Cuts {
    const FEW: usize = 5;

    fn all(&self) -> Vec<EnvId> {
        match self {
            Cuts::Few(cuts) => cuts.iter().filter_map(|cut| cut.get().copied()).collect(),
            Cuts::Many(cuts) => cuts.read().unwrap().values().copied().collect(),
        }
    }
    fn forget(&mut self, gone: EnvId) {
        match self {
            Cuts::Few(cuts) => {
                for cut in cuts.iter_mut().filter(|cut| cut.get() == Some(&gone)) {
                    cut.take();
                }
            }
            Cuts::Many(cuts) => cuts.get_mut().unwrap().retain(|_, cut| *cut != gone),
        }
    }

    fn new(parts: usize) -> Self {
        if parts <= Self::FEW {
            Cuts::Few((0..1 << parts).map(|_| OnceLock::new()).collect())
        } else {
            Cuts::Many(RwLock::default())
        }
    }
}

impl Env {
    fn new(terms: &Global, sized: Option<TraitId>, clauses: Vec<Scheme>) -> Self {
        let mut parts: Vec<Part> = vec![];
        let mut are_sized = Params::default();
        for (i, clause) in clauses.iter().enumerate() {
            let node = terms.node(clause.erased);
            let inner = match node.kind {
                Kind::ForAll(_) => terms.children(clause.erased)[0],
                _ => clause.erased,
            };
            let first = terms.children(inner)[0];
            let about = match terms.kind(inner) {
                Kind::Equal => terms.children(first)[0],
                _ => first,
            };
            let about = terms.node(about);
            if let (Kind::Trait(id), Kind::Param(param)) = (node.kind, about.kind) {
                if Some(id) == sized {
                    are_sized = are_sized.with_single(param);
                }
            }
            let mut part = Part { params: node.params, clauses: vec![i], always: !about.flags.any_of(Flags::PARAM) };
            parts.retain_mut(|other| {
                let joined = other.params.meets(part.params);
                if joined {
                    part.params = part.params.and(other.params);
                    part.clauses.append(&mut other.clauses);
                    part.always |= other.always;
                }
                !joined
            });
            part.clauses.sort();
            parts.push(part);
        }
        Env {
            cuts: Cuts::new(parts.len()),
            clauses,
            sized: are_sized,
            parts: parts.into(),
            cut_from: Weak::default(),
        }
    }

    pub fn clauses(&self) -> &[Scheme] {
        &self.clauses
    }
    pub(crate) fn sized(&self) -> Params {
        self.sized
    }

    fn only(&self, stays: impl Fn(&Part) -> bool) -> Vec<Scheme> {
        let mut left: Vec<usize> = self
            .parts
            .iter()
            .filter(|p| stays(p))
            .flat_map(|p| &p.clauses)
            .copied()
            .collect();
        left.sort();
        left.into_iter().map(|i| self.clauses[i]).collect()
    }
}

/// All sets of bounds. Equal sets have equal numbers.
pub struct Envs {
    all: Arena<Env>,
    ids: RwLock<HashTable<EnvId>>,
    sized: Option<TraitId>,
}

impl Envs {
    /// No bounds.
    pub const EMPTY: EnvId = EnvId(0);

    /// `sized`: the trait `Sized`, if there is one.
    pub fn new(terms: &Global, sized: Option<TraitId>) -> Self {
        let envs = Envs { all: Arena::new(1 << 7), ids: RwLock::default(), sized };
        envs.add(terms, vec![]);
        envs
    }

    /// Enters the bounds of an item, with all supertraits added and associated types replaced. Two that differ only by
    /// a lifetime stay two: that makes a question undecided, as in rustc.
    pub fn add(&self, terms: &Global, clauses: Vec<Scheme>) -> EnvId {
        let hash_of = |clauses: &[Scheme]| FxBuildHasher.hash_one(clauses);
        let hash = hash_of(&clauses);
        let find = |ids: &HashTable<EnvId>| ids.find(hash, |&i| self.get(i).clauses == clauses).copied();
        if let Some(there) = find(&self.ids.read().unwrap()) {
            return there;
        }
        let mut ids = self.ids.write().unwrap();
        if let Some(there) = find(&ids) {
            return there;
        }
        let new = EnvId(self.all.push(Env::new(terms, self.sized, clauses)));
        ids.insert_unique(hash, new, |&i| hash_of(&self.get(i).clauses));
        new
    }

    pub fn get(&self, id: EnvId) -> &Env {
        self.all.get(id.0)
    }
    /// How many sets there are.
    pub fn len(&self) -> u32 {
        self.all.count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Only those bounds that a goal with these parameters can come to: they share one with it, or with a bound that
    /// does.
    pub(crate) fn cut_to(&self, terms: &Global, id: EnvId, goal: Params) -> EnvId {
        let env = self.get(id);
        let stays = |part: &Part| part.always || part.params.meets(goal);
        let make = || {
            if env.parts.iter().all(stays) {
                id
            } else {
                let cut = self.add(terms, env.only(stays));
                self.get(cut).cut_from.lock().unwrap().push(id);
                cut
            }
        };
        match &env.cuts {
            Cuts::Few(cuts) => {
                let which = env
                    .parts
                    .iter()
                    .enumerate()
                    .fold(0, |which, (i, part)| which | usize::from(stays(part)) << i);
                *cuts[which].get_or_init(make)
            }
            Cuts::Many(cuts) => {
                let which: Box<[bool]> = env.parts.iter().map(stays).collect();
                if let Some(&there) = cuts.read().unwrap().get(&which) {
                    return there;
                }
                let new = make();
                cuts.write().unwrap().insert(which, new);
                new
            }
        }
    }
}

// ---- giving sets up, see `tables.rs`
impl Envs {
    pub(crate) fn iter(&self) -> impl Iterator<Item = (EnvId, &Env)> {
        self.all.iter().map(|(i, env)| (EnvId(i), env))
    }
    pub(crate) fn end(&self) -> u32 {
        self.all.len()
    }
    pub(crate) fn take_new(&mut self) -> Vec<EnvId> {
        self.all.take_new().into_iter().map(EnvId).collect()
    }
    /// `None`: it was given up.
    pub(crate) fn find(&self, id: EnvId) -> Option<&Env> {
        self.all.find(id.0)
    }
    /// Gives a set up that nobody holds: what it held.
    pub(crate) fn take(&mut self, id: EnvId, trial: Trial) -> Vec<Held> {
        let env = self.all.take(id.0);
        let mut held = vec![];
        env.each_held(&mut |part| held.push(part));
        let hash = FxBuildHasher.hash_one(&env.clauses[..]);
        if let Ok(entry) = self.ids.get_mut().unwrap().find_entry(hash, |&i| i == id) {
            entry.remove();
        }
        for from in env.cut_from.0.into_inner().unwrap() {
            // One that is gone may have left its number to another, which then does not know this one.
            if self.all.find(from.0).is_some() && !trial.has(Mistake::CutStays) {
                self.all.get_mut(from.0).cuts.forget(id);
            }
        }
        for cut in env.cuts.all() {
            if cut != id && self.all.find(cut.0).is_some() {
                self.all.get_mut(cut.0).cut_from.get_mut().unwrap().retain(|from| *from != id);
            }
        }
        held
    }
    pub(crate) fn is_crowded(&self) -> bool {
        self.all.is_crowded()
    }
    pub(crate) fn settle(&mut self, more: usize) {
        self.all.settle(more);
    }
    /// Whether each set knows those that it was cut down to, and they know it.
    pub(crate) fn check_cuts(&self) -> Result<(), String> {
        for (id, env) in self.iter() {
            for cut in env.cuts.all().into_iter().filter(|cut| *cut != id) {
                let Some(there) = self.find(cut) else {
                    return Err(format!("{id:?} was cut down to {cut:?}, which is gone"));
                };
                if !there.cut_from.lock().unwrap().contains(&id) {
                    return Err(format!("{cut:?} does not know that {id:?} was cut down to it"));
                }
            }
            for from in env.cut_from.lock().unwrap().iter() {
                if !self.find(*from).is_some_and(|from| from.cuts.all().contains(&id)) {
                    return Err(format!("{from:?} was not cut down to {id:?}"));
                }
            }
        }
        Ok(())
    }
}

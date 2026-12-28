//! The bounds in scope. What each mentions is worked out once, when a set of bounds is entered, and kept with it.
use crate::{arena::Arena, ids::*, items::Scheme, term::*};
use hashbrown::HashTable;
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::{
    hash::BuildHasher,
    sync::{OnceLock, RwLock},
};

#[derive(Debug)]
pub struct Env {
    clauses: Vec<Scheme>,
    /// The parameters that are `Sized` by one of them.
    sized: Params,
    parts: Box<[Part]>,
    cuts: Cuts,
}

/// Bounds that hang together: each shares a parameter with another one of them, and none with any bound outside.
#[derive(Debug)]
struct Part {
    params: Params,
    /// Their places in the set.
    clauses: Vec<usize>,
    /// One of them can be met by goals without parameters.
    always: bool,
}

/// The sets that a set was cut down to, by the parts that are left.
#[derive(Debug)]
enum Cuts {
    Few(Box<[OnceLock<EnvId>]>),
    Many(RwLock<FxHashMap<Box<[bool]>, EnvId>>),
}

impl Cuts {
    const FEW: usize = 5;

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
                Kind::ForAll(_) => terms.node(node.children[0]),
                _ => node,
            };
            let about = match inner.kind {
                Kind::Equal => terms.node(inner.children[0]).children[0],
                _ => inner.children[0],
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
        Env { cuts: Cuts::new(parts.len()), clauses, sized: are_sized, parts: parts.into() }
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
        let envs = Envs { all: Arena::new(), ids: RwLock::default(), sized };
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
        self.all.len()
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
                self.add(terms, env.only(stays))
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

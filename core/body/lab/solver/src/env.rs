//! The bounds in scope. What each mentions is worked out once, when a set of bounds is entered, and kept with it.
use crate::{
    term::{flag::*, *},
    world::Sch,
};
use hashbrown::HashTable;
use rustc_hash::{FxBuildHasher, FxHashMap};
use std::hash::BuildHasher;
use std::sync::{OnceLock, RwLock};

pub type EnvId = u32;

/// Bounds that hang together: each shares a parameter with another one of them, and none with any bound outside.
#[derive(Debug)]
struct Part {
    params: Params,
    clauses: Vec<u32>,
    /// one of them can be met by goals without parameters
    always: bool,
}
#[derive(Debug)]
pub struct Env {
    pub clauses: Vec<Sch>,
    /// the parameters that are `Sized` by one of them
    pub sized: Params,
    parts: Box<[Part]>,
    cuts: Cuts,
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
    fn new(g: &Global, sized: Option<D>, clauses: Vec<Sch>) -> Self {
        let mut parts: Vec<Part> = vec![];
        let mut are_sized = Params::default();
        for (i, c) in clauses.iter().enumerate() {
            let n = g.node(c.e);
            let inner = if let K::For(_) = n.k { g.node(n.kids[0]) } else { n };
            let who = if inner.k == K::Eq {
                g.node(inner.kids[0]).kids[0]
            } else {
                inner.kids[0]
            };
            if inner.k == n.k
                && let (K::Trait(d), K::Param(p)) = (n.k, g.node(who).k)
                && Some(d) == sized
            {
                are_sized = are_sized.with_single(p)
            }
            let mut part = Part {
                params: n.params,
                clauses: vec![i as u32],
                always: g.node(who).flags & PARAM == 0,
            };
            parts.retain_mut(|p| {
                let joined = p.params.meets(part.params);
                if joined {
                    part.params = part.params.and(p.params);
                    part.clauses.append(&mut p.clauses);
                    part.always |= p.always
                }
                !joined
            });
            part.clauses.sort();
            parts.push(part);
        }
        Env { cuts: Cuts::new(parts.len()), clauses, sized: are_sized, parts: parts.into() }
    }
    fn only(&self, parts: impl Fn(usize) -> bool) -> Vec<Sch> {
        let mut v: Vec<u32> = self
            .parts
            .iter()
            .enumerate()
            .filter(|p| parts(p.0))
            .flat_map(|p| &p.1.clauses)
            .copied()
            .collect();
        v.sort();
        v.into_iter().map(|i| self.clauses[i as usize]).collect()
    }
}

pub struct Envs {
    all: Arena<Env>,
    ids: RwLock<HashTable<EnvId>>,
    /// the trait `Sized`, once it has been entered
    pub sized: Option<D>,
}
impl Envs {
    pub const EMPTY: EnvId = 0;
    pub fn new(g: &Global) -> Self {
        let e = Envs { all: Arena::new(), ids: RwLock::default(), sized: None };
        e.add(g, vec![]);
        e
    }
    pub fn add(&self, g: &Global, clauses: Vec<Sch>) -> EnvId {
        let hash = |c: &Vec<Sch>| FxBuildHasher.hash_one(c);
        let h = hash(&clauses);
        let find = |ids: &HashTable<EnvId>| ids.find(h, |&i| self.get(i).clauses == clauses).copied();
        if let Some(i) = find(&self.ids.read().unwrap()) {
            return i;
        }
        let mut ids = self.ids.write().unwrap();
        if let Some(i) = find(&ids) {
            return i;
        }
        let i = self.all.push(Env::new(g, self.sized, clauses));
        ids.insert_unique(h, i, |&i| hash(&self.get(i).clauses));
        i
    }
    pub fn get(&self, e: EnvId) -> &Env {
        self.all.get(e)
    }
    pub fn len(&self) -> u32 {
        self.all.len()
    }
    /// Only those bounds that a goal with these parameters can come to: they share one with it, or with a bound that
    /// does.
    pub fn cut_to(&self, g: &Global, e: EnvId, goal: Params) -> EnvId {
        let env = self.get(e);
        let stays = |p: &Part| p.always || p.params.meets(goal);
        let make = || {
            if env.parts.iter().all(stays) {
                e
            } else {
                self.add(g, env.only(|i| stays(&env.parts[i])))
            }
        };
        match &env.cuts {
            Cuts::Few(cuts) => {
                let key = env.parts.iter().enumerate().fold(0, |k, (i, p)| k | (stays(p) as usize) << i);
                *cuts[key].get_or_init(make)
            }
            Cuts::Many(cuts) => {
                let key: Box<[bool]> = env.parts.iter().map(stays).collect();
                if let Some(&c) = cuts.read().unwrap().get(&key) {
                    return c;
                }
                let c = make();
                cuts.write().unwrap().insert(key, c);
                c
            }
        }
    }
    /// Forgets all sets from the `n`-th on.
    pub fn cut(&mut self, n: u32) {
        self.ids.get_mut().unwrap().retain(|i| *i < n);
        self.all.cut(n);
        for i in 0..n {
            if let Some(e) = self.all.get_mut(i) {
                e.cuts = Cuts::new(e.parts.len())
            }
        }
    }
}

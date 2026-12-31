//! The first look at a function: with which variables can something be wrong? Those that are used when they may be
//! gone, declared without a value, or not `mut` and written more than once. It costs every function something, so it
//! does
//! little: `gone` follows those that it finds.
use crate::steps::{How, Step};
use derust_body::code::{ClosureId, Code, FnCode, LocalId, Place, Proj, Within};
use rustc_hash::{FxHashMap, FxHashSet};

/// What it finds out of a variable.
#[derive(Clone, Default)]
struct Seen {
    writes: u32,
    begins: Option<u32>,
    follows: bool,
    /// It began without a value.
    is_late: bool,
}
/// The places of one variable that are gone.
#[derive(Default)]
struct Gone {
    all: Vec<Place>,
    /// The elements from the front of an array that they begin with: a pattern may take out thousands, one by one.
    elements: FxHashSet<u32>,
    /// Is there one that begins otherwise, so that it may be anywhere?
    others: bool,
}
/// One pass in the order of the text, with a list of what is gone at the moment. As jumps lead forwards, but for loops,
/// it is right for all that is no loop; what is gone when a loop goes back is followed.
pub struct First<'a> {
    code: &'a Code,
    id: ClosureId,
    seen: Vec<Seen>,
    /// What was moved on some way here.
    gone: FxHashMap<LocalId, Gone>,
    is_live: bool,
    /// By label: where it is, once it was seen, and what is gone on the ways that lead there.
    labels: Vec<(Option<u32>, Vec<Place>)>,
    params: u32,
    /// By variable, once `finds` was asked.
    pub follows: Vec<bool>,
}
impl<'a> First<'a> {
    pub fn new(code: &'a Code, f: &FnCode, id: ClosureId) -> Self {
        First {
            code,
            id,
            seen: vec![Seen::default(); code.locals.len()],
            gone: FxHashMap::default(),
            is_live: true,
            labels: vec![(None, Vec::new()); f.labels.len()],
            params: f.params,
            follows: Vec::new(),
        }
    }
    /// `n`: the number of the step.
    pub fn step(&mut self, step: Step, n: u32) {
        match step {
            Step::Do { how: How::Drop, .. } => {}
            Step::Do { how: How::Write, place, .. } if place.len == 0 => {
                self.seen[place.local.index()].writes += 1;
                self.gone.remove(&place.local);
            }
            // It is followed in any case.
            Step::Do { place, .. } if self.seen[place.local.index()].follows => {}
            Step::Do { how, place, way } if self.is_live => {
                if !self.gone.is_empty() && self.is_gone(place) {
                    self.seen[place.local.index()].follows = true
                }
                if how == How::Move {
                    let way = if place.len > 0 {
                        way.map_or(&[][..], |id| self.code.way(id))
                    } else {
                        &[]
                    };
                    // Of a union all goes.
                    let len = way
                        .iter()
                        .position(|step| step.from == Within::Union)
                        .unwrap_or(place.len as usize);
                    self.is_taken(Place { len: len as u32, ..place })
                }
            }
            Step::Do { .. } => {}
            Step::Begin(local, _) => {
                let seen = &mut self.seen[local.index()];
                // A variable without a value.
                seen.is_late |=
                    seen.begins.is_none() && seen.writes == 0 && self.code.locals[local.index()].name.is_some();
                seen.begins = seen.begins.or(Some(n))
            }
            Step::End(local) => drop(self.gone.remove(&local)),
            Step::Label(label) => {
                self.labels[label.index()].0 = Some(n);
                // Each once: else they would double wherever two ways meet.
                let there: Vec<Place> = self.labels[label.index()].1.drain(..).collect();
                for gone in there {
                    if !self.is_known(gone) {
                        self.is_taken(gone)
                    }
                }
                self.is_live = true
            }
            Step::Jump(label) => {
                let (at, there) = &mut self.labels[label.index()];
                match at {
                    None => there.extend(self.gone.values().flat_map(|gone| &gone.all)),
                    Some(at) => {
                        for local in self.gone.keys() {
                            let seen = &mut self.seen[local.index()];
                            seen.follows |= seen.begins.unwrap_or(0) < *at
                        }
                    }
                }
            }
            Step::Stop => {
                self.gone.clear();
                self.is_live = false
            }
            // rustc looks at the place only when something is taken out of it.
            Step::Look(..) | Step::Open(_) | Step::Close | Step::Runs(_) | Step::Apart | Step::Type(_) => {}
        }
    }
    /// The element of an array that the way of the place begins with.
    fn element(&self, place: Place) -> Option<u32> {
        match self.code.projs[place.from as usize..][..place.len as usize].first() {
            Some(Proj::At { index, from_end: false }) => Some(*index),
            _ => None,
        }
    }
    /// Those of the same variable that the place may have to do with.
    fn near(&self, place: Place) -> &[Place] {
        let Some(gone) = self.gone.get(&place.local) else {
            return &[];
        };
        let is_apart = !gone.others && self.element(place).is_some_and(|element| !gone.elements.contains(&element));
        if is_apart {
            &[]
        } else {
            &gone.all
        }
    }
    fn is_gone(&self, place: Place) -> bool {
        self.near(place).iter().any(|gone| self.meet(*gone, place))
    }
    fn is_known(&self, place: Place) -> bool {
        self.near(place).iter().any(|gone| self.is_same(*gone, place))
    }
    fn is_taken(&mut self, place: Place) {
        let element = self.element(place);
        let gone = self.gone.entry(place.local).or_default();
        gone.all.push(place);
        gone.elements.extend(element);
        gone.others |= element.is_none()
    }
    fn is_same(&self, a: Place, b: Place) -> bool {
        let projs = |place: Place| &self.code.projs[place.from as usize..][..place.len as usize];
        a.local == b.local && projs(a) == projs(b)
    }
    /// Whether one may be a part of the other.
    fn meet(&self, a: Place, b: Place) -> bool {
        let projs = |place: Place| &self.code.projs[place.from as usize..][..place.len as usize];
        a.local == b.local
            && projs(a).iter().zip(projs(b)).all(|(a, b)| match (a, b) {
                (Proj::At { index: a, from_end: false }, Proj::At { index: b, from_end: false }) => a == b,
                (Proj::At { .. } | Proj::Sub { .. } | Proj::Index(_), _) => true,
                (a, b) => a == b || matches!(b, Proj::At { .. } | Proj::Sub { .. } | Proj::Index(_)),
            })
    }
    /// Is there any variable that has to be followed?
    pub fn finds(&mut self) -> bool {
        // The parameters are the first locals of their function.
        let first = self.code.locals.iter().position(|local| local.owner == self.id).unwrap_or(0);
        let params = first..first + self.params as usize;
        for (n, seen) in self.seen.iter_mut().enumerate() {
            let local = &self.code.locals[n];
            let is_param = params.contains(&n);
            // A parameter begins with its value.
            seen.follows |= seen.is_late && !is_param;
            let most = u32::from(!is_param);
            seen.follows |= !local.mutable && local.name.is_some() && local.owner == self.id && seen.writes > most
        }
        if !self.seen.iter().any(|seen| seen.follows) {
            return false;
        }
        self.follows = self.seen.iter().map(|seen| seen.follows).collect();
        true
    }
}

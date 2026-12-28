//! Questions with inference variables that wait. A question is kept as it was asked, and asked again from the start
//! when one of its variables has become known; what nested goals of the same form came to is remembered by the `Asker`.
//! `steps.rs` has the other way, for comparison.
use crate::{env::*, solve::*, table::*, term::*};
use std::{cmp::Reverse, collections::BinaryHeap};

pub struct Waiting {
    pub root: T,
    pub env: EnvId,
    pub v: V,
    ready: bool,
    /// tries that moved something, each of which costs a level of depth
    moves: u16,
    /// the impl or bound, once it is chosen, for a goal about a trait
    pub by: Option<Option<Cand>>,
}

#[derive(Default)]
pub struct Open {
    pub all: Vec<Waiting>,
    /// Bodies by variable: the last entry in `links` of a question that waits for it.
    under: Vec<Option<u32>>,
    /// A question, and the entry before this one for the same variable.
    links: Vec<(u32, Option<u32>)>,
    /// How many bindings have been looked at.
    seen: usize,
    ready: BinaryHeap<Reverse<u32>>,
    pub tries: u64,
    /// The question that was too deep, which is an error (E0275). Nothing goes on after it: many questions may hang on
    /// the same endless types, and each would go on where the last one stopped.
    pub over: Option<u32>,
    vars: Vec<u32>,
}

impl Open {
    /// Asks, and keeps the question if it must wait. Bindings that the caller made meanwhile are looked at in `run`.
    pub fn add(&mut self, a: &mut Asker, goal: T, env: EnvId) -> u32 {
        let known = if self.over.is_none() {
            a.known(goal, env, 0)
        } else {
            None
        };
        self.add_as(goal, env, known)
    }
    /// The same for a question of which the caller has asked `Asker::known`.
    pub fn add_as(&mut self, goal: T, env: EnvId, known: Option<(V, Option<Option<Cand>>)>) -> u32 {
        let q = self.all.len() as u32;
        let (v, by) = known.unwrap_or((V::Maybe, None));
        self.all
            .push(Waiting { root: goal, env, v, ready: known.is_none(), moves: 0, by });
        if known.is_none() {
            self.ready.push(Reverse(q))
        } else if v == V::Deep {
            self.over = Some(q)
        }
        q
    }
    /// Goes on with every question that something happened to, oldest first, until nothing moves.
    pub fn run(&mut self, a: &mut Asker) {
        while self.over.is_none() {
            while let Some(&i) = a.bound.get(self.seen) {
                self.seen += 1;
                self.wake(i)
            }
            let Some(Reverse(q)) = self.ready.pop() else { break };
            self.go(a, q);
        }
    }
    /// A variable is bound. One that now stands for another is waited for no more: the questions wait for the other.
    fn wake(&mut self, var: u32) {
        let mut at = self.under.get_mut(var as usize).and_then(Option::take);
        while let Some(i) = at {
            let (q, next) = self.links[i as usize];
            let w = &mut self.all[q as usize];
            if w.v == V::Maybe && !w.ready {
                w.ready = true;
                self.ready.push(Reverse(q))
            }
            at = next;
        }
    }
    fn go(&mut self, a: &mut Asker, q: u32) {
        let w = &mut self.all[q as usize];
        w.ready = false;
        w.root = a.resolve(w.root);
        // All its variables are known by now, as is mostly so: it is one that the project knows.
        if let Some((v, by)) = a.known(w.root, w.env, w.moves) {
            (w.v, w.by) = (v, by.or(w.by));
            if v == V::Deep {
                self.over = Some(q)
            }
            return;
        }
        if let Some(var) = a.on_variable(w.root) {
            a.free(var, &mut self.vars);
            return self.wait(q);
        }
        self.tries += 1;
        let (bound, vars) = (a.bound.len(), a.variables());
        (w.v, w.by) = a.open(w.root, w.env, w.moves, w.by);
        match w.v {
            V::Yes | V::No => return,
            V::Deep => {
                self.over = Some(q);
                return;
            }
            V::Maybe => {
                if a.moved(bound, vars) {
                    w.moves = w.moves.saturating_add(a.move_cost())
                }
            }
        }
        w.root = a.resolve(w.root);
        a.free(w.root, &mut self.vars);
        self.wait(q)
    }
    /// Notes `q` under each of `vars`.
    fn wait(&mut self, q: u32) {
        for i in self.vars.drain(..) {
            let i = i as usize;
            if self.under.len() <= i {
                self.under.resize(i + 1, None)
            }
            self.links.push((q, self.under[i]));
            self.under[i] = Some(self.links.len() as u32 - 1);
        }
    }
    /// Whether anything was asked or bound since the last `run`.
    #[inline]
    pub fn has_news(&self, a: &Asker) -> bool {
        self.over.is_none() && (self.seen < a.bound.len() || !self.ready.is_empty())
    }
    /// The questions that wait for this unbound variable, as they stand, oldest first.
    pub fn waiting(&mut self, a: &mut Asker, var: T) -> Vec<T> {
        self.run(a);
        let K::Var(n) = a.ts.k(a.shallow(var)) else {
            return vec![];
        };
        let mut all = vec![];
        let mut at = self.under.get(n as usize).copied().flatten();
        while let Some(i) = at {
            let (q, next) = self.links[i as usize];
            if self.all[q as usize].v == V::Maybe && !all.contains(&q) {
                all.push(q)
            }
            at = next
        }
        all.sort();
        all.into_iter()
            .map(|q| {
                let g = self.all[q as usize].root;
                a.resolve(g)
            })
            .collect()
    }
    /// Ready for the next body.
    pub fn clear(&mut self) {
        self.all.clear();
        self.under.clear();
        self.links.clear();
        self.ready.clear();
        self.seen = 0;
        self.over = None
    }
    pub fn live(&self) -> usize {
        self.all.iter().filter(|w| w.v == V::Maybe).count()
    }
}

impl<'w> Asker<'w> {
    /// One try at a question of the body: the verdict, and what was chosen.
    fn open(&mut self, g: T, env: EnvId, depth: u16, by: Option<Option<Cand>>) -> (V, Option<Option<Cand>>) {
        self.first = by;
        let lvars = self.lifetime_variables();
        let whole = std::mem::replace(&mut self.whole, true);
        let (v, _) = self.try_one(Pend { depth, ..Asker::pend(g, env) });
        self.whole = whole;
        self.end_of_try(lvars);
        (v, self.first)
    }
}

/// For the tests: asks all that wait once more, and counts those that moved without being woken.
pub fn missed(open: &mut Open, a: &mut Asker) -> u64 {
    if open.over.is_some() {
        return 0;
    }
    let mut n = 0;
    for q in 0..open.all.len() as u32 {
        let look = |open: &Open, a: &mut Asker| {
            let w = &open.all[q as usize];
            (w.v, a.resolve(w.root))
        };
        if open.all[q as usize].v != V::Maybe {
            continue;
        }
        let before = look(open, a);
        open.go(a, q);
        if look(open, a) != before {
            n += 1;
            open.run(a)
        }
    }
    n
}

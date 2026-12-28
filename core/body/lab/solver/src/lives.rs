//! What an answer says about lifetimes, asked for only by who cares: the chosen proof is gone over once with the
//! lifetimes as they are written, no candidate is looked for, and the result is kept with the answer.
use crate::{
    env::*,
    solve::*,
    term::{flag::*, *},
};
use rustc_hash::{FxHashMap, FxHashSet};

/// The n-th lifetime of the question (then of the value), `'static`, one of the item's own, or a parameter as a whole.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Side {
    At(u16),
    Static,
    Named(u32),
    Type(T),
}
/// The first lives at least as long as the second.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Rule(pub Side, pub Side);

pub fn is_free(k: K) -> bool {
    matches!(k, K::Erased | K::Static | K::Named(_) | K::LVar(_) | K::Place(_))
}
pub fn leaves(ts: &Terms, t: T, out: &mut Vec<T>) {
    ts.visit_each(t, &mut |t| {
        if is_free(ts.k(t)) {
            out.push(t)
        }
        ts.has(t, REGION | PLACE | LVAR | NAMED)
    })
}
/// Everything that follows between the sides that `seen` names, from relations over any lifetimes.
pub fn close(regs: &[(u8, T, T)], seen: impl Fn(T) -> Vec<Side>) -> Vec<Rule> {
    let mut next: FxHashMap<T, Vec<T>> = FxHashMap::default();
    for &(k, a, b) in regs {
        next.entry(a).or_default().push(b);
        if k == b'e' {
            next.entry(b).or_default().push(a)
        }
    }
    let mut out = FxHashSet::default();
    let nodes: FxHashSet<T> = regs.iter().flat_map(|r| [r.1, r.2]).collect();
    for &n in &nodes {
        let from = seen(n);
        if from.is_empty() {
            continue;
        }
        let mut todo = vec![n];
        let mut done = FxHashSet::default();
        while let Some(x) = todo.pop() {
            if !done.insert(x) {
                continue;
            }
            let sides = seen(x);
            if sides.contains(&Side::Static) {
                todo.extend(&nodes)
            }
            for s in sides {
                for &f in &from {
                    if f != s && f != Side::Static {
                        out.insert(Rule(f, s));
                    }
                }
            }
            if let Some(v) = next.get(&x) {
                todo.extend(v)
            }
        }
    }
    let mut v: Vec<Rule> = out.into_iter().collect();
    v.sort();
    v
}

impl<'w> Asker<'w> {
    pub fn relive(&mut self, t: T) -> T {
        let mut n = vec![];
        leaves(&self.ts, t, &mut n);
        if n.is_empty() {
            return t;
        }
        let mut new: Vec<T> = n
            .iter()
            .map(|&x| if self.ts.k(x) == K::Erased { self.life() } else { x })
            .collect();
        new.reverse();
        self.ts
            .map_each(t, &mut |ts, x| if is_free(ts.k(x)) { new.pop() } else { None })
    }
    /// The rules of an answer, worked out at the first request.
    pub fn rules_of(&mut self, e: T, env: EnvId) -> Box<[Rule]> {
        let env = self.cut_env(e, env);
        self.ask(e, env, 0);
        let known = self.table();
        let at = known.find(self.ts.node(e), e, env);
        if let Some(l) = at.and_then(|i| known.all.get(i).lives.get()) {
            return l.clone();
        }
        if self.live_stack.contains(&(e, env)) {
            return Box::new([]);
        }
        self.live_stack.push((e, env));
        self.n.replays += 1;
        let (regs, lives, explicit) = (
            std::mem::take(&mut self.regs),
            std::mem::replace(&mut self.lives, true),
            std::mem::replace(&mut self.explicit, true),
        );
        let x = self.relive(e);
        let p = Pend { goal: x, env, depth: 0, raw: false, up: None, floor: u32::MAX, under: 0 };
        let (_, _, value) = self.work(x, &p);
        let mut ends = vec![];
        leaves(&self.ts, x, &mut ends);
        if let Some(v) = value {
            let v = self.resolve(v);
            leaves(&self.ts, v, &mut ends)
        }
        let mut at_of: FxHashMap<T, Vec<Side>> = FxHashMap::default();
        for (i, &t) in ends.iter().enumerate() {
            at_of.entry(t).or_default().push(Side::At(i as u16))
        }
        // equal terms at two places are related even if nothing else speaks of them
        let mut all = std::mem::replace(&mut self.regs, regs);
        for &t in &ends {
            all.push((b'e', t, t))
        }
        let ts = &self.ts;
        let r: Box<[Rule]> = close(&all, |t| {
            let mut v = at_of.get(&t).cloned().unwrap_or_default();
            match ts.k(t) {
                K::Static => v.push(Side::Static),
                K::Named(n) => v.push(Side::Named(n)),
                K::Param(_) | K::Proj(_) | K::Opaque(_) if !t.is_local() => v.push(Side::Type(t)),
                _ => {}
            }
            v
        })
        .into();
        self.lives = lives;
        self.explicit = explicit;
        self.live_stack.pop();
        let known = self.table();
        if self.live_stack.is_empty()
            && let Some(i) = at
        {
            let _ = known.all.get(i).lives.set(r.clone());
        }
        r
    }
    fn apply(&mut self, rules: &[Rule], ends: &[T]) {
        for &Rule(a, b) in rules {
            let mut t = |s: Side| match s {
                Side::At(i) => ends[i as usize],
                Side::Static => self.ts.mk(K::Static, &[]),
                Side::Named(n) => self.ts.mk(K::Named(n), &[]),
                Side::Type(t) => t,
            };
            let (a, b) = (t(a), t(b));
            if a != b {
                self.regs.push((b'o', a, b))
            }
        }
    }
    pub fn step_with_lives(&mut self, g: T, p: &Pend) -> bool {
        if self.ts.has(g, VAR) {
            return false;
        }
        let e = self.ts.erase(g);
        if e.is_local() {
            return false;
        }
        let r = self.rules_of(e, p.env);
        let mut ends = vec![];
        leaves(&self.ts, g, &mut ends);
        self.apply(&r, &ends);
        true
    }
    pub fn value_with_lives(&mut self, a: T, env: EnvId) -> Option<T> {
        if self.ts.has(a, VAR) {
            return None;
        }
        let e = self.ts.erase(a);
        if e.is_local() {
            return None;
        }
        let env = self.cut_env(e, env);
        let v = self.ask(e, env, 0).value?;
        if v == e {
            return Some(a);
        }
        let r = self.rules_of(e, env);
        let v = self.relive(v);
        let mut ends = vec![];
        leaves(&self.ts, a, &mut ends);
        leaves(&self.ts, v, &mut ends);
        self.apply(&r, &ends);
        Some(v)
    }
    /// The candidate that the erased question chose.
    pub fn replayed(&mut self, g: T, env: EnvId) -> Option<C> {
        if self.ts.has(g, VAR) {
            return None;
        }
        let e = self.ts.erase(g);
        if e.is_local() {
            return None;
        }
        match self.ask(e, env, 0).by? {
            Cand::Impl(i) => Some(C { by: Cand::Impl(i), how: How::Impl(i), trivial: false }),
            Cand::Env(i) => {
                let env = self.cut_env(e, env);
                let f = self.w.envs.get(env).clauses[i as usize].x;
                Some(C { by: Cand::Env(i), how: How::Clause(f), trivial: false })
            }
            _ => None,
        }
    }
    /// A question from elsewhere, its lifetime variables replaced by some of this body.
    pub fn adopt(&mut self, t: T) -> T {
        let mut ids = vec![];
        self.ts.visit(t, &mut |t| {
            if let K::LVar(n) = self.ts.k(t) {
                ids.push(n)
            }
            self.ts.has(t, LVAR)
        });
        let map: FxHashMap<u32, T> = ids.into_iter().map(|n| (n, self.life())).collect();
        self.ts.map(t, 0, &mut |ts, t, _| {
            if !ts.has(t, LVAR) {
                Some(t)
            } else if let K::LVar(n) = ts.k(t) {
                Some(map[&n])
            } else {
                None
            }
        })
    }
    /// The rules for a question asked with its lifetimes.
    pub fn lifetimes(&mut self, goal: T, env: EnvId) -> Vec<(u8, T, T)> {
        let regs = std::mem::take(&mut self.regs);
        let (l, x) = (std::mem::replace(&mut self.lives, true), std::mem::replace(&mut self.explicit, true));
        let (_, _) = self.attempt(vec![Self::pend(goal, env)]);
        self.lives = l;
        self.explicit = x;
        std::mem::replace(&mut self.regs, regs)
    }
}

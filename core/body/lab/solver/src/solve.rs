//! One question: which impl, bound or built-in rule answers it, and what is left to ask.
//!  `select` finds the candidate, `confirm` applies it and names the nested goals, `attempt` goes on with these as far
//! as it can. A goal without inference variables goes through `known`, one answer for the project. The rules in which
//! rustc's two solvers differ are the places that ask `self.rules`.
use crate::{
    env::*,
    table::*,
    term::{flag::*, *},
    world::*,
};
use rustc_hash::FxHashMap;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rules {
    Old = 0,
    New = 1,
}
/// What may be seen: `Code` looks through opaque types and `default` items, `Overlap` counts impls that others may add.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Check,
    Code,
    Overlap,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cand {
    Env(u16),
    Bound(u16, bool),
    Impl(ImplId),
    Built,
    Object(u16),
}
#[derive(Clone, Debug)]
pub enum How {
    Impl(ImplId),
    /// equal to this trait goal
    Clause(T),
    Goals(Vec<(T, T)>, Vec<T>),
}
#[derive(Clone, Debug)]
pub struct C {
    pub by: Cand,
    pub how: How,
    pub trivial: bool,
}

#[derive(Debug)]
pub struct Up {
    goal: T,
    /// as it was before anything was learned below it
    form: T,
    env: EnvId,
    up: Option<Rc<Up>>,
}
/// A goal that waits. `raw`: its associated types are not yet replaced by what they stand for.
#[derive(Clone, Debug)]
pub struct Pend {
    pub goal: T,
    pub env: EnvId,
    pub depth: u16,
    pub raw: bool,
    pub up: Option<Rc<Up>>,
    /// constants of `for` from this number on are the goal's own: they must not equal anything outside
    pub floor: u32,
    /// those below this number belong to a `for` around it, and a lifetime that it left out may have been one of them
    pub under: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Var {
    Free(u32),
    Is(T),
}
#[derive(Clone, Copy)]
pub struct Mark {
    pub vars: usize,
    trail: usize,
    regs: usize,
    lvars: usize,
    bound: usize,
}
#[derive(Debug)]
struct Saved {
    vars: Vec<(u32, Var)>,
    new: Vec<Var>,
    regs: Vec<(u8, T, T)>,
    lvars: Vec<u32>,
    v: V,
    rest: Vec<Pend>,
}
enum Sel {
    One(C, Option<Box<Saved>>),
    Ambig,
    None,
    Deep,
}
enum Step {
    Done,
    No,
    Deep,
    Wait(Pend),
    More(Vec<Pend>),
}
/// What of a pattern's parameters can be read off a type: all of them, that it does not fit, or that it takes variables
/// to say.
pub enum Fit {
    Args(Vec<T>),
    No,
    Unify,
}
pub enum Pr {
    Is(T, Vec<Pend>),
    Rigid,
    Ambig,
    No,
    Deep,
}

#[derive(Default, Clone, Debug)]
pub struct Counts {
    pub attempts: u64,
    pub steps: u64,
    pub looked: u64,
    pub fit: u64,
    pub searched: u64,
    pub trials: u64,
    pub hits: u64,
    pub bits: u64,
    pub worked: u64,
    pub replays: u64,
    pub remembered: u64,
    pub gaps: FxHashMap<&'static str, u64>,
}

impl Counts {
    pub fn add(&mut self, o: &Counts) {
        self.attempts += o.attempts;
        self.steps += o.steps;
        self.looked += o.looked;
        self.fit += o.fit;
        self.searched += o.searched;
        self.trials += o.trials;
        self.hits += o.hits;
        self.bits += o.bits;
        self.worked += o.worked;
        self.replays += o.replays;
        self.remembered += o.remembered;
        for (k, v) in &o.gaps {
            *self.gaps.entry(k).or_default() += v
        }
    }
}
/// What came of a goal of some form, and where in `learned` stands what its variables became; an empty range if they
/// stayed as they were.
#[derive(Clone)]
struct Memo {
    v: V,
    by: Option<Option<Cand>>,
    learned: std::ops::Range<u32>,
}
#[derive(Clone, Copy)]
struct Prov {
    v: V,
    value: Option<T>,
    by: Option<Cand>,
    low: usize,
    height: u16,
    /// no choice was made on the way
    plain: bool,
}
pub struct Asker<'w> {
    pub w: &'w World,
    pub ts: Terms<'w>,
    pub rules: Rules,
    pub mode: Mode,
    pub sees: Option<&'w [bool]>,
    pub limit: u16,
    /// Opaque types and coroutines that the body defines, so far without an answer.
    pub own: Vec<D>,
    /// answers that concern these, or that hold for this asker alone, and the levels that were allowed
    mine: FxHashMap<(T, EnvId), (Found, u16)>,
    pairs: (u32, rustc_hash::FxHashSet<(T, T)>),
    vars: Vec<Var>,
    trail: Vec<(u32, Var)>,
    /// how many the body ever made, those undone included
    bindings: u32,
    /// the same when some were last undone
    undone: u32,
    /// the terms of variables, by kind and number
    var_terms: [Vec<T>; 4],
    /// and of `K::Slot`
    slot_terms: [Vec<T>; 4],
    /// variables that were bound, in order
    pub bound: Vec<u32>,
    /// Lifetimes: relations found while `explicit`, and how many `for` constants each lifetime variable may name.
    pub regs: Vec<(u8, T, T)>,
    lvars: Vec<u32>,
    pub explicit: bool,
    pub lives: bool,
    places: u32,
    stack: Vec<(T, EnvId)>,
    prov: FxHashMap<(T, EnvId), Prov>,
    low: usize,
    height: u16,
    reads: Vec<Read>,

    /// goals with variables, by their form: what came of them. The stack of those being worked on.
    memo: FxHashMap<(T, EnvId), Memo>,
    /// what variables became, for all of `memo`
    learned: Vec<T>,
    open_stack: Vec<(T, EnvId)>,
    open_low: usize,
    /// the nested goals that are left are of no interest, only the verdict and the bindings
    pub whole: bool,
    pub use_memo: bool,
    pub cut: bool,
    pub use_table: bool,
    pub note_reads: bool,
    /// How the first goal of the last `attempt` was chosen.
    pub first: Option<Option<Cand>>,
    want: bool,
    in_for: bool,
    direct: bool,
    stuck: bool,
    nest: u32,
    over: bool,
    pub n: Counts,
    /// In overlap mode: the crate that asks.
    pub here: Option<u32>,
    pub trace: bool,
    /// for the tests: look at the view even for goals without variables
    pub strict: bool,
    /// and: an impl that is taken away
    pub gone: Option<ImplId>,
    /// steps allowed, against searches without end
    pub fuel: u64,
    pub live_stack: Vec<(T, EnvId)>,
}

/// A table that one large body has blown up is not kept: emptying it would cost every later body.
fn empty<A, B>(m: &mut FxHashMap<A, B>) {
    if m.capacity() > 2000 {
        *m = FxHashMap::default()
    } else {
        m.clear()
    }
}

/// What parts of a type were replaced by. Mostly few.
#[derive(Default)]
struct Done {
    few: Vec<(T, T)>,
    many: FxHashMap<T, T>,
}
impl Done {
    fn get(&self, t: T) -> Option<T> {
        self.few.iter().find(|x| x.0 == t).map(|x| x.1).or_else(|| {
            if self.many.is_empty() {
                None
            } else {
                self.many.get(&t).copied()
            }
        })
    }
    fn insert(&mut self, t: T, r: T) {
        if self.few.len() < 16 {
            self.few.push((t, r))
        } else {
            self.many.insert(t, r);
        }
    }
}

pub fn wide(f: impl FnOnce() + Send) {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(1 << 30)
            .spawn_scoped(s, f)
            .unwrap()
            .join()
            .unwrap()
    })
}

impl<'w> Asker<'w> {
    pub fn new(w: &'w World, rules: Rules, mode: Mode) -> Self {
        Asker {
            w,
            ts: Terms::new(&w.g),
            rules,
            mode,
            sees: None,
            limit: 512,
            own: vec![],
            mine: FxHashMap::default(),
            pairs: Default::default(),
            vars: vec![],
            trail: vec![],
            bindings: 1,
            undone: 0,
            var_terms: Default::default(),
            slot_terms: Default::default(),
            bound: vec![],
            regs: vec![],
            lvars: vec![],
            explicit: false,
            lives: false,
            places: 0,
            stack: vec![],
            prov: FxHashMap::default(),
            low: usize::MAX,
            height: 0,
            reads: vec![],
            memo: FxHashMap::default(),
            learned: vec![],
            open_stack: vec![],
            open_low: usize::MAX,
            whole: false,
            use_memo: true,
            cut: true,
            use_table: true,
            note_reads: false,
            first: None,
            want: false,
            in_for: false,
            direct: false,
            stuck: false,
            nest: 0,
            over: false,
            n: Counts::default(),
            here: None,
            trace: false,
            strict: false,
            gone: None,
            fuel: 1_000_000,
            live_stack: vec![],
        }
    }
    /// Ready for the next body of the same crate, with nothing left of the last one but the memory that it used.
    pub fn next_body(&mut self) {
        self.ts.l.clear();
        self.own.clear();
        empty(&mut self.mine);
        empty(&mut self.memo);
        self.learned.clear();
        empty(&mut self.prov);
        self.bindings = 1;
        self.undone = 0;
        for all in self.var_terms.iter_mut().chain(&mut self.slot_terms) {
            all.clear()
        }
        self.vars.clear();
        self.trail.clear();
        self.bound.clear();
        self.regs.clear();
        self.lvars.clear();
        self.reads.clear();
        self.places = 0;
        self.first = None;
        self.over = false;
        self.n = Counts::default();
    }
    pub fn gap(&mut self, why: &'static str) {
        *self.n.gaps.entry(why).or_default() += 1
    }

    // ---- variables

    pub fn var(&mut self, kind: u8) -> T {
        let i = self.vars.len() as u32;
        self.vars.push(Var::Free(self.places));
        Self::numbered(&mut self.ts, &mut self.var_terms, kind, i, |i| match kind {
            b'c' => K::ConstVar(i),
            b'i' => K::IntVar(i),
            b'f' => K::FloatVar(i),
            _ => K::Var(i),
        })
    }
    /// The term of the `i`-th variable or slot of this kind. These are found by number and nowhere else, so that they
    /// need no hash; there is one for each number and kind, also after a try is undone and numbers are used again.
    fn numbered(ts: &mut Terms, all: &mut [Vec<T>; 4], kind: u8, i: u32, k: impl Fn(u32) -> K) -> T {
        let all = &mut all[match kind {
            b'i' => 1,
            b'f' => 2,
            b'c' => 3,
            _ => 0,
        }];
        let i = i as usize;
        if all.len() <= i {
            all.resize(i + 1, T::NONE)
        }
        if all[i] == T::NONE {
            all[i] = ts.own(k(i as u32))
        }
        all[i]
    }
    fn slot(ts: &mut Terms, all: &mut [Vec<T>; 4], kind: u8, i: u32) -> T {
        Self::numbered(ts, all, kind, i, |i| K::Slot(kind, i))
    }
    pub fn life(&mut self) -> T {
        let i = self.lvars.len() as u32;
        self.lvars.push(self.places);
        self.ts.mk(K::LVar(i), &[])
    }
    pub fn mark(&self) -> Mark {
        Mark {
            vars: self.vars.len(),
            trail: self.trail.len(),
            regs: self.regs.len(),
            lvars: self.lvars.len(),
            bound: self.bound.len(),
        }
    }
    pub fn undo(&mut self, m: Mark) {
        if self.trail.len() > m.trail {
            self.undone = self.bindings
        }
        while self.trail.len() > m.trail {
            let (i, v) = self.trail.pop().unwrap();
            if (i as usize) < m.vars {
                self.vars[i as usize] = v
            }
        }
        self.vars.truncate(m.vars);
        self.regs.truncate(m.regs);
        self.lvars.truncate(m.lvars);
        self.bound.truncate(m.bound)
    }
    fn save(&self, m: Mark, v: V, rest: Vec<Pend>) -> Saved {
        let mut vars: Vec<u32> = self.trail[m.trail..]
            .iter()
            .map(|x| x.0)
            .filter(|&i| (i as usize) < m.vars)
            .collect();
        vars.sort();
        vars.dedup();
        Saved {
            vars: vars.iter().map(|&i| (i, self.vars[i as usize])).collect(),
            new: self.vars[m.vars..].to_vec(),
            regs: self.regs[m.regs..].to_vec(),
            lvars: self.lvars[m.lvars..].to_vec(),
            v,
            rest,
        }
    }
    fn again(&mut self, s: Saved) -> (V, Vec<Pend>) {
        self.bindings += 1;
        for (i, v) in s.vars {
            self.set(i, v)
        }
        self.vars.extend(s.new);
        self.regs.extend(s.regs);
        self.lvars.extend(s.lvars);
        (s.v, s.rest)
    }
    fn set(&mut self, i: u32, v: Var) {
        self.trail.push((i, self.vars[i as usize]));
        self.vars[i as usize] = v;
        if matches!(v, Var::Is(_)) {
            self.bound.push(i);
            self.bindings += 1
        }
    }
    fn index(k: K) -> Option<u32> {
        match k {
            K::Var(i) | K::IntVar(i) | K::FloatVar(i) | K::ConstVar(i) => Some(i),
            _ => None,
        }
    }
    pub fn shallow(&self, mut t: T) -> T {
        while t.is_local() {
            let Some(i) = Self::index(self.ts.k(t)) else { break };
            let Var::Is(u) = self.vars[i as usize] else { break };
            t = u
        }
        t
    }
    pub fn resolve(&mut self, t: T) -> T {
        if !self.ts.has(t, VAR) {
            return t;
        }
        // Without a new binding a term that had nothing to put in still has nothing, for undoing takes only away. What
        // another one came to be holds until something is undone.
        let (at, r) = self.ts.resolved(t);
        if at == self.bindings && (r == t || at != self.undone) {
            return r;
        }
        // what a variable stands for is worked out once, if there are many
        fn go(ts: &mut Terms, vars: &[Var], t: T, done: &mut (u32, FxHashMap<u32, T>)) -> T {
            ts.map(t, 0, &mut |ts, t, _| {
                let n = ts.node(t);
                if n.flags & VAR == 0 {
                    return Some(t);
                }
                let i = Asker::index(n.k)?;
                let Var::Is(u) = vars[i as usize] else { return Some(t) };
                if !ts.has(u, VAR) {
                    return Some(u);
                }
                done.0 += 1;
                let many = done.0 > 32;
                if many && let Some(&r) = done.1.get(&i) {
                    return Some(r);
                }
                let r = go(ts, vars, u, done);
                if many {
                    done.1.insert(i, r);
                }
                Some(r)
            })
        }
        let vars = std::mem::take(&mut self.vars);
        let r = go(&mut self.ts, &vars, t, &mut (0, FxHashMap::default()));
        self.vars = vars;
        self.ts.set_resolved(r, self.bindings, r);
        if r != t {
            self.ts.set_resolved(t, self.bindings, r)
        }
        r
    }
    /// The free variables of a resolved term.
    pub fn free(&self, t: T, out: &mut Vec<u32>) {
        self.ts.visit(t, &mut |t| {
            if let Some(i) = Self::index(self.ts.k(t)) {
                if !out.contains(&i) {
                    out.push(i)
                }
            }
            self.ts.has(t, VAR)
        })
    }
    fn bind(&mut self, i: u32, t: T) -> bool {
        let t = self.resolve(t);
        let n = self.ts.node(t);
        if n.outer > 0 {
            return false;
        }
        let Var::Free(level) = self.vars[i as usize] else {
            unreachable!()
        };
        if n.flags & (VAR | PLACE | LVAR) != 0 {
            let (mut bad, mut lower, mut deep) = (false, vec![], false);
            self.ts.visit(t, &mut |x| {
                match self.ts.k(x) {
                    K::Place(p) if p >= level => deep = true,
                    K::LVar(l) if self.lvars[l as usize] > level => deep = true,
                    k => {
                        if let Some(j) = Self::index(k) {
                            if j == i {
                                bad = true
                            }
                            if let Var::Free(l) = self.vars[j as usize] {
                                if l > level {
                                    lower.push(j)
                                }
                            }
                        }
                    }
                }
                !bad && self.ts.has(x, VAR | PLACE | LVAR)
            });
            if bad {
                return false;
            }
            for j in lower {
                self.set(j, Var::Free(level))
            }
            // the variable cannot name that constant: it gets a lifetime of its own, and whether the two may be equal
            // is for `leaks` to say
            if deep {
                let (erased, explicit) = (self.w.erased, self.explicit);
                let mut lvars = std::mem::take(&mut self.lvars);
                let mut regs = std::mem::take(&mut self.regs);
                let t = self.ts.map(t, 0, &mut |ts, t, _| {
                    if !ts.has(t, PLACE | LVAR) {
                        Some(t)
                    } else if match ts.k(t) {
                        K::Place(p) => p >= level,
                        K::LVar(l) => lvars[l as usize] > level,
                        _ => false,
                    } {
                        Some(if explicit {
                            let l = ts.mk(K::LVar(lvars.len() as u32), &[]);
                            lvars.push(level);
                            regs.push((b'e', l, t));
                            l
                        } else {
                            erased
                        })
                    } else {
                        None
                    }
                });
                self.lvars = lvars;
                self.regs = regs;
                self.set(i, Var::Is(t));
                return true;
            }
        }
        self.set(i, Var::Is(t));
        true
    }
    fn is_life(k: K) -> bool {
        matches!(k, K::Erased | K::Static | K::Named(_) | K::LVar(_) | K::Bound(..) | K::Place(_))
    }
    pub fn unify(&mut self, a: T, b: T) -> bool {
        self.pairs = (0, Default::default());
        self.unify_in(a, b)
    }
    fn unify_in(&mut self, a: T, b: T) -> bool {
        self.pairs.0 += 1;
        if self.pairs.0 > 64 && !self.pairs.1.insert((a, b)) {
            return true;
        }
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return true;
        }
        let (ka, kb) = (self.ts.k(a), self.ts.k(b));
        use K::*;
        if Self::is_life(ka) && Self::is_life(kb) {
            return match (ka, kb) {
                (Bound(..), _) | (_, Bound(..)) => false,
                _ => {
                    if self.explicit {
                        self.regs.push((b'e', a, b))
                    }
                    true
                }
            };
        }
        let int = |k: K| matches!(k, Prim(p) if (prim::I8..=prim::USIZE).contains(&p));
        let float = |k: K| matches!(k, Prim(p) if p > prim::USIZE);
        match (ka, kb) {
            (Err, _) | (_, Err) => true,
            (Uneval(_), _) | (_, Uneval(_))
                if self.mode == Mode::Overlap && !matches!((ka, kb), (ConstVar(_), _) | (_, ConstVar(_))) =>
            {
                true
            }
            (Opaque(_), _) | (_, Opaque(_))
                if self.mode == Mode::Overlap && !matches!((ka, kb), (Var(_), _) | (_, Var(_))) =>
            {
                true
            } // what is behind it is nobody's business
            (Var(i), Var(j)) => {
                if i > j {
                    self.bind(i, b)
                } else {
                    self.bind(j, a)
                }
            }
            (Var(i), _) => self.bind(i, b),
            (_, Var(j)) => self.bind(j, a),
            (IntVar(i), IntVar(j)) | (FloatVar(i), FloatVar(j)) | (ConstVar(i), ConstVar(j)) => {
                if i > j {
                    self.bind(i, b)
                } else {
                    self.bind(j, a)
                }
            }
            (IntVar(i), k) if int(k) => self.bind(i, b),
            (k, IntVar(j)) if int(k) => self.bind(j, a),
            (FloatVar(i), k) if float(k) => self.bind(i, b),
            (k, FloatVar(j)) if float(k) => self.bind(j, a),
            (ConstVar(i), Value(_) | Param(_) | Proj(_) | Uneval(_) | Place(_)) => self.bind(i, b),
            (Value(_) | Param(_) | Proj(_) | Uneval(_) | Place(_), ConstVar(j)) => self.bind(j, a),
            _ => {
                if ka != kb {
                    return false;
                }
                let n = self.ts.kids(a).len();
                if n != self.ts.kids(b).len() {
                    return false;
                }
                if !self.explicit && !self.ts.has(a, VAR | PLACE | ERR) && !self.ts.has(b, VAR | PLACE | ERR) {
                    return false;
                }
                for i in 0..n {
                    let (x, y) = (self.ts.kid(a, i), self.ts.kid(b, i));
                    if !self.unify_in(x, y) {
                        return false;
                    }
                }
                true
            }
        }
    }
    /// Equates the value of an associated type with what it should be. An opaque type that this body defines is
    /// whatever the body makes of it, which is not for this piece to say: then the two are taken as equal, or, against
    /// a variable, as not yet decided.
    pub fn stuck(&self) -> bool {
        self.stuck
    }
    pub fn settle(&mut self, v: T, t: T) -> bool {
        self.stuck = false;
        if !self.own.is_empty() {
            let (v, t) = (self.shallow(v), self.shallow(t));
            let own = |s: &Self, t: T| matches!(s.ts.k(t), K::Opaque(d) if s.own.contains(&d));
            if v != t && (own(self, v) || own(self, t)) {
                let var = matches!(self.ts.k(v), K::Var(_)) || matches!(self.ts.k(t), K::Var(_));
                if var && self.rules == Rules::Old {
                    return self.unify(v, t);
                }
                self.stuck = self.ts.has(v, VAR) || self.ts.has(t, VAR);
                return !self.stuck;
            }
        }
        self.unify(v, t)
    }
    pub fn unify_kids(&mut self, a: T, b: T) -> bool {
        let n = self.ts.kids(a).len();
        n == self.ts.kids(b).len()
            && (0..n).all(|i| {
                let (x, y) = (self.ts.kid(a, i), self.ts.kid(b, i));
                self.unify(x, y)
            })
    }
    /// Whether the heads of a pattern (its parameters stand for anything) let it equal `g`. Binds nothing.
    pub fn may_fit(&self, h: T, g: T) -> bool {
        self.may_fit_in(h, g, &mut 500)
    }
    fn may_fit_in(&self, h: T, g: T, left: &mut u32) -> bool {
        if *left == 0 {
            return true;
        }
        *left -= 1; // it is only a sieve
        let g = self.shallow(g);
        if h == g {
            return true;
        }
        let (kh, kg) = (self.ts.k(h), self.ts.k(g));
        use K::*;
        if Self::is_life(kh) && Self::is_life(kg) {
            return !matches!((kh, kg), (Bound(..), _) | (_, Bound(..)));
        }
        match (kh, kg) {
            (Param(_) | Proj(_) | Uneval(_) | Err | Var(_) | ConstVar(_), _) | (_, Var(_) | ConstVar(_) | Err) => true,
            (Prim(p), IntVar(_)) => (prim::I8..=prim::USIZE).contains(&p),
            (Prim(p), FloatVar(_)) => p > prim::USIZE,
            _ => {
                kh == kg && {
                    let (a, b) = (self.ts.kids(h), self.ts.kids(g));
                    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| self.may_fit_in(*x, *y, left))
                }
            }
        }
    }

    // ---- putting arguments in

    fn holes(&mut self, n: u16) -> Vec<T> {
        (0..n)
            .map(|_| if self.explicit { self.life() } else { self.w.erased })
            .collect()
    }
    pub fn fresh(&mut self, kinds: &[u8]) -> Vec<T> {
        kinds
            .iter()
            .map(|&k| match k {
                b'r' => {
                    if self.explicit {
                        self.life()
                    } else {
                        self.w.erased
                    }
                }
                k => self.var(k),
            })
            .collect()
    }
    pub fn inst(&mut self, s: Sch, args: &[T]) -> T {
        let t = if self.explicit { s.x } else { s.e };
        if !self.ts.has(t, PARAM | NAMED) {
            return t;
        }
        self.ts.map(t, 0, &mut |ts, t, _| {
            if !ts.has(t, PARAM | NAMED) {
                return Some(t);
            }
            match ts.k(t) {
                K::Param(i) | K::Named(i) if (i as usize) < args.len() => Some(args[i as usize]),
                _ => None,
            }
        })
    }
    /// The inside of `for<..>`, with holes for its lifetimes: how a fact is used.
    fn open_fact(&mut self, t: T) -> T {
        if let K::For(n) = self.ts.k(t) {
            let h = self.holes(n);
            let b = self.ts.kid(t, 0);
            self.ts.open(b, &h)
        } else {
            t
        }
    }
    fn place(&mut self, n: u16) -> Vec<T> {
        (0..n)
            .map(|_| {
                self.places += 1;
                let p = self.places - 1;
                self.ts.mk(K::Place(p), &[])
            })
            .collect()
    }
    fn tr(&mut self, d: D, args: &[T]) -> T {
        self.ts.mk(K::Trait(d), args)
    }
    fn lang(&self, s: &str) -> Option<D> {
        self.w.lang.get(s).copied()
    }

    // ---- associated types

    /// Replaces associated types by what they stand for; what cannot be said yet becomes a variable and a goal.
    pub fn norm(&mut self, t: T, p: &Pend, out: &mut Vec<Pend>) -> T {
        let what = if self.mode == Mode::Code { ALIAS | OPAQUE } else { ALIAS };
        if !self.ts.has(t, what) {
            return t;
        }
        self.norm_in(t, p, out, what, &mut Done::default())
    }
    fn norm_in(&mut self, t: T, p: &Pend, out: &mut Vec<Pend>, what: u16, done: &mut Done) -> T {
        if !self.ts.has(t, what) {
            return t;
        }
        if let Some(r) = done.get(t) {
            return r;
        }
        let r = self.norm_part(t, p, out, what, done);
        done.insert(t, r);
        r
    }
    fn norm_part(&mut self, t: T, p: &Pend, out: &mut Vec<Pend>, what: u16, done: &mut Done) -> T {
        let k = self.ts.k(t);
        let n = self.ts.kids(t).len();
        let (mut few, mut many) = ([T::NONE; 7], vec![]);
        let new = if n > 7 {
            many.resize(n, T::NONE);
            &mut many[..]
        } else {
            &mut few[..n]
        };
        let mut same = true;
        for i in 0..n {
            let c = self.ts.kid(t, i);
            new[i] = self.norm_in(c, p, out, what, done);
            same &= new[i] == c
        }
        let t = if same { t } else { self.ts.mk(k, new) };
        if !matches!(k, K::Proj(_)) && !(what & OPAQUE != 0 && matches!(k, K::Opaque(_))) {
            return t;
        }
        if self.ts.node(t).outer == 0 {
            return self.replace(t, p, out);
        }
        // under a binder: its lifetimes become constants for a moment
        let mut map: Vec<(K, T)> = vec![];
        self.ts.visit(t, &mut |_| true);
        let mut found: Vec<(u16, u16)> = vec![];
        fn collect(ts: &Terms, t: T, d: u16, f: &mut Vec<(u16, u16)>) {
            let n = ts.node(t);
            if n.outer as u16 <= d {
                return;
            }
            if let K::Bound(b, i) = n.k {
                if !f.contains(&(b - d, i)) {
                    f.push((b - d, i))
                }
            }
            for &c in n.kids.iter() {
                collect(ts, c, d + binds(n.k) as u16, f)
            }
        }
        collect(&self.ts, t, 0, &mut found);
        let ps = self.place(found.len() as u16);
        for (f, p) in found.iter().zip(&ps) {
            map.push((K::Bound(f.0, f.1), *p))
        }
        let inside = self.ts.map(t, 0, &mut |ts, t, d| {
            let n = ts.node(t);
            if n.outer as u16 <= d {
                return Some(t);
            }
            if let K::Bound(b, i) = n.k {
                if b >= d {
                    return map.iter().find(|m| m.0 == K::Bound(b - d, i)).map(|m| m.1);
                }
            }
            None
        });
        let r = self.replace(inside, p, out);
        let r = self.resolve(r);
        if !self.ts.has(r, PLACE) {
            return r;
        }
        self.ts.map(r, 0, &mut |ts, t, d| {
            if !ts.has(t, PLACE) {
                return Some(t);
            }
            if matches!(ts.k(t), K::Place(_)) {
                let m = map.iter().find(|m| m.1 == t);
                return Some(match m {
                    Some((K::Bound(b, i), _)) => ts.mk(K::Bound(b + d, *i), &[]),
                    _ => t,
                });
            }
            None
        })
    }
    fn replace(&mut self, t: T, p: &Pend, out: &mut Vec<Pend>) -> T {
        if let K::Opaque(d) = self.ts.k(t) {
            let Some(h) = self.w.opaques.get(&d).and_then(|o| o.hidden) else {
                return t;
            };
            let a = self.ts.node(t).kids.clone();
            let h = self.inst(h, &a);
            return self.norm(h, p, out);
        }
        let K::Proj(d) = self.ts.k(t) else { unreachable!() };
        let t = self.resolve(t);
        if self.lives {
            if let Some(v) = self.value_with_lives(t, p.env) {
                return v;
            }
        }
        let t = self.zonk(t);
        if !t.is_local() {
            let a = self.ask(t, p.env, p.depth);
            // The value is known as soon as the impl is chosen, though what that needs may still be open: then the type
            // goes on with its value, and the condition waits.
            match (a.v, a.value) {
                (V::Yes, Some(v)) => return v,
                (V::Maybe, Some(v)) => {
                    let g = self.ts.mk(K::Eq, &[t, v]);
                    out.push(Pend { goal: g, depth: p.depth + 1, raw: false, ..p.clone() });
                    return v;
                }
                (V::No, _) => {
                    let g = self.trait_of(t);
                    out.push(Pend { goal: g, raw: true, ..p.clone() })
                }
                _ => {}
            }
            let ty = self.w.assocs.get(&d).is_none_or(|a| a.is_type);
            let x = self.var(if ty { b't' } else { b'c' });
            let g = self.ts.mk(K::Eq, &[t, x]);
            if a.v != V::No {
                out.push(Pend { goal: g, depth: p.depth + 1, raw: false, ..p.clone() })
            }
            return x;
        }
        if p.depth > self.limit {
            let x = self.var(b't');
            let g = self.ts.mk(K::Eq, &[t, x]);
            out.push(Pend { goal: g, depth: p.depth + 1, raw: false, ..p.clone() });
            return x;
        }
        // asked as a goal of its own, which is remembered: a chain of adapters names the item of the one before it
        // several times at every link (under `for` as well, if it names none of its lifetimes: those of the value are
        // then as good as any from outside)
        if !self.lives && !self.ts.has(t, PLACE | LVAR) {
            let explicit = std::mem::take(&mut self.explicit);
            let ty = self.w.assocs.get(&d).is_none_or(|a| a.is_type);
            let x = self.var(if ty { b't' } else { b'c' });
            let g = self.ts.mk(K::Eq, &[t, x]);
            let q = Pend { goal: g, depth: p.depth + 1, raw: false, ..p.clone() };
            let (whole, want) = (std::mem::replace(&mut self.whole, true), std::mem::take(&mut self.want));
            let s = self.whole_goal(g, q.clone());
            self.whole = whole;
            self.want = want;
            self.explicit = explicit;
            match s {
                Step::Done => {}
                Step::No => {
                    let g = self.trait_of(t);
                    out.push(Pend { goal: g, raw: true, ..p.clone() });
                    let g = self.ts.mk(K::Eq, &[t, x]);
                    out.push(Pend { goal: g, ..q })
                }
                _ => out.push(q),
            }
            return self.resolve(x);
        }
        match self.project(t, p) {
            Pr::Is(v, goals) => {
                out.extend(goals);
                let q = Pend { depth: p.depth + 1, ..p.clone() };
                self.norm(v, &q, out)
            }
            Pr::Rigid => t,
            Pr::No => {
                let g = self.trait_of(t);
                out.push(Pend { goal: g, raw: true, ..p.clone() });
                self.var(b't')
            }
            Pr::Ambig | Pr::Deep => {
                let ty = self.w.assocs.get(&d).is_none_or(|a| a.is_type);
                let x = self.var(if ty { b't' } else { b'c' });
                let g = self.ts.mk(K::Eq, &[t, x]);
                out.push(Pend { goal: g, depth: p.depth + 1, raw: false, ..p.clone() });
                x
            }
        }
    }
    /// The trait goal of an associated type.
    fn trait_of(&mut self, a: T) -> T {
        let K::Proj(d) = self.ts.k(a) else { unreachable!() };
        let Some(of) = self.w.assocs.get(&d).map(|a| a.of) else {
            return a;
        };
        let n = self.w.traits[&of].kinds.len();
        let k = self.ts.kids(a)[..n].to_vec();
        self.tr(of, &k)
    }
    fn norm_goal(&mut self, g: T, p: &Pend, out: &mut Vec<Pend>) -> T {
        if !self.ts.has(g, ALIAS | OPAQUE) {
            return g;
        }
        if self.ts.k(g) == K::Eq {
            // the outer associated type is the question itself
            let (a, t) = (self.ts.kid(g, 0), self.ts.kid(g, 1));
            if !self.ts.has(t, ALIAS | OPAQUE) && !self.ts.kids(a).iter().any(|&c| self.ts.has(c, ALIAS | OPAQUE)) {
                return g;
            }
            let k = self.ts.node(a).kids.clone();
            let k: Vec<T> = k.iter().map(|&c| self.norm(c, p, out)).collect();
            let ka = self.ts.k(a);
            let a = self.ts.mk(ka, &k);
            let t = self.norm(t, p, out);
            return self.ts.mk(K::Eq, &[a, t]);
        }
        self.norm(g, p, out)
    }
    /// With what the associated type itself demands of its arguments.
    fn project(&mut self, a: T, p: &Pend) -> Pr {
        let r = self.project_in(a, p);
        if let (Pr::Is(..), K::Proj(d)) = (&r, self.ts.k(a))
            && let Some(asc) = self.w.assocs.get(&d)
            && !asc.own.is_empty()
        {
            let Pr::Is(v, mut goals) = r else { unreachable!() };
            let args = self.ts.node(a).kids.clone();
            for &c in &asc.own {
                let goal = self.inst(c, &args);
                goals.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
            }
            return Pr::Is(v, goals);
        }
        r
    }
    fn project_in(&mut self, a: T, p: &Pend) -> Pr {
        let K::Proj(d) = self.ts.k(a) else { unreachable!() };
        let Some(asc) = self.w.assocs.get(&d) else {
            self.gap("unknown associated item");
            return Pr::Rigid;
        };
        let g = self.trait_of(a);
        let args = self.ts.node(a).kids.clone();
        let me = self.shallow(args[0]);
        let sel = self.select(g, p);
        let (c, saved) = match sel {
            Sel::One(c, s) => (c, s),
            Sel::Ambig => return Pr::Ambig,
            Sel::None => return Pr::No,
            Sel::Deep => return Pr::Deep,
        };
        drop(saved);
        // bounds that say what it is: those in scope, then those of the type itself
        let env = self.w.envs.get(p.env);
        let mut found: Option<T> = None;
        let mut n = 0;
        for c in &env.clauses {
            let mut e = c.e;
            if let K::For(_) = self.ts.k(e) {
                e = self.ts.kid(e, 0)
            }
            if self.ts.k(e) != K::Eq
                || self.ts.k(self.ts.kid(e, 0)) != K::Proj(d)
                || !self.may_fit(self.ts.kid(e, 0), a)
            {
                continue;
            }
            let m = self.mark();
            let f = if self.explicit { c.x } else { c.e };
            let f = self.open_fact(f);
            let l = self.ts.kid(f, 0);
            let ok = self.unify_kids(l, a);
            let forced = ok && self.own_forced(a, d);
            self.undo(m);
            if forced {
                return Pr::Ambig;
            }
            if ok && found != Some(if self.explicit { c.x } else { c.e }) {
                n += 1;
                found = Some(if self.explicit { c.x } else { c.e })
            }
        }
        if n > 1 {
            return Pr::Ambig;
        }
        if let Some(f) = found {
            let f = self.open_fact(f);
            let (l, r) = (self.ts.kid(f, 0), self.ts.kid(f, 1));
            self.unify_kids(l, a);
            return Pr::Is(r, vec![]);
        }
        let mut facts = vec![];
        if matches!(self.ts.k(me), K::Proj(_) | K::Opaque(_)) {
            for (f, _) in self.item_facts(me) {
                facts.push(f)
            }
        }
        if self.ts.k(me) == K::Dyn {
            let ps = self.ts.node(me).kids.clone();
            for &q in &ps[1..] {
                if let K::DynProj(e, n) = self.ts.k(q) {
                    if e == d {
                        let k = self.ts.node(q).kids.clone();
                        let mut l = vec![me];
                        l.extend(&k[..k.len() - 1]);
                        let l = self.ts.mk(K::Proj(d), &l);
                        let f = self.ts.mk(K::Eq, &[l, k[k.len() - 1]]);
                        let f = if n > 0 { self.ts.mk(K::For(n), &[f]) } else { f };
                        facts.push(f)
                    }
                }
            }
        }
        let (mut hit, mut hits) = (None, 0);
        for f in facts {
            let inner = if matches!(self.ts.k(f), K::For(_)) {
                self.ts.kid(f, 0)
            } else {
                f
            };
            if self.ts.k(inner) != K::Eq || self.ts.k(self.ts.kid(inner, 0)) != K::Proj(d) {
                continue;
            }
            let m = self.mark();
            let mut o = vec![];
            let f2 = self.open_fact(f);
            let l = self.ts.kid(f2, 0);
            let k = self.ts.node(l).kids.clone();
            let k: Vec<T> = k.iter().map(|&c| self.norm(c, p, &mut o)).collect();
            let l = self.ts.mk(K::Proj(d), &k);
            let ok = self.unify_kids(l, a);
            let forced = ok && self.own_forced(a, d);
            self.undo(m);
            if forced {
                return Pr::Ambig;
            }
            if ok {
                hits += 1;
                if hit.is_none() {
                    hit = Some(f)
                }
                if !self.ts.has(a, VAR) {
                    break;
                }
            }
        }
        if hits > 1 {
            return Pr::Ambig;
        }
        if let Some(f) = hit {
            let mut o = vec![];
            let f = self.open_fact(f);
            let (l, r) = (self.ts.kid(f, 0), self.ts.kid(f, 1));
            let k = self.ts.node(l).kids.clone();
            let k: Vec<T> = k.iter().map(|&c| self.norm(c, p, &mut o)).collect();
            let l = self.ts.mk(K::Proj(d), &k);
            self.unify_kids(l, a);
            return Pr::Is(r, o);
        }
        match c.by {
            Cand::Impl(i) => {
                let im = &self.w.impls[i as usize];
                let Some(v) = im.values.get(&d) else {
                    self.gap("impl without the associated item");
                    return Pr::Rigid;
                };
                let open = !v.fixed && !(self.mode == Mode::Code && !self.ts.has(g, PARAM));
                if open && self.mode != Mode::Overlap {
                    return Pr::Rigid;
                }
                // an item left out is an error, which fits everything, so that no second one is reported
                let missing = asc.is_type && v.term.is_none() && !im.unsized_self;
                if v.term.is_none() && !missing {
                    if self.mode == Mode::Overlap {
                        return Pr::Ambig;
                    }
                    self.gap("value of a constant or of an unsized impl");
                    return Pr::Rigid;
                }
                let mut goals = vec![];
                let Some(mut ia) = self.confirm_impl(i, g, p, &mut goals) else {
                    return Pr::No;
                };
                let n = self.w.traits[&asc.of].kinds.len();
                if !v.own {
                    ia = args[..n].to_vec()
                }
                ia.extend(&args[n..]);
                if open {
                    let x = self.var(b't');
                    let g = self.ts.mk(K::Ambiguous, &[]);
                    goals.push(Pend { goal: g, ..p.clone() });
                    return Pr::Is(x, goals);
                } // another impl may say something else; that this one's conditions fail still counts
                Pr::Is(
                    match v.term {
                        Some(t) => self.inst(t, &ia),
                        None => self.ts.mk(K::Err, &[]),
                    },
                    goals,
                )
            }
            Cand::Built => self.builtin_value(asc.lang, me, a, g, p, &c),
            _ => Pr::Rigid,
        }
    }
    fn own_forced(&self, a: T, d: D) -> bool {
        let Some(asc) = self.w.assocs.get(&d) else { return false };
        let n = self.w.traits[&asc.of].kinds.len();
        self.ts.kids(a)[n..]
            .iter()
            .any(|&t| Self::index(self.ts.k(t)).is_some() && self.shallow(t) != t)
    }
    /// What the declaration of an associated or opaque type says about it; `true` for bounds on itself, not on what is
    /// in it.
    pub fn item_facts(&mut self, mut me: T) -> Vec<(T, bool)> {
        let mut out = vec![];
        let mut own = true;
        loop {
            let args = self.ts.node(me).kids.clone();
            let w = self.w;
            let (a, b, up) = match self.ts.k(me) {
                K::Proj(d) => {
                    let Some(a) = w.assocs.get(&d) else { break };
                    (&a.bounds, &a.others, true)
                }
                K::Opaque(d) => {
                    let Some(o) = w.opaques.get(&d) else { break };
                    (&o.bounds, &o.others, false)
                }
                _ => break,
            };
            for &s in if own { a } else { b } {
                let t = self.inst(s, &args);
                out.push((t, own))
            }
            if !up {
                break;
            }
            own = false;
            me = self.shallow(args[0]);
        }
        out
    }

    // ---- candidates

    fn select(&mut self, g: T, p: &Pend) -> Sel {
        self.nest += 1;
        if self.nest > 1500 {
            self.nest -= 1;
            if self.trace {
                println!("nested too deep: {}", self.ts.show(g, &|d| self.w.name(d).into()))
            }
            self.gap("nested too deep");
            return Sel::Deep;
        }
        let r = self.select_in(g, p);
        self.nest -= 1;
        r
    }
    fn select_in(&mut self, g: T, p: &Pend) -> Sel {
        self.n.searched += 1;
        if self.lives
            && let Some(c) = self.replayed(g, p.env)
        {
            return Sel::One(c, None);
        }
        let (d, neg) = match self.ts.k(g) {
            K::Trait(d) => (d, false),
            K::NotTrait(d) => (d, true),
            k => unreachable!("{k:?}"),
        };
        let me = self.shallow(self.ts.kid(g, 0));
        let Some(tr) = self.w.traits.get(&d) else {
            self.gap("unknown trait");
            return Sel::None;
        };
        if matches!(self.ts.k(me), K::Var(_)) {
            return Sel::Ambig;
        }
        if self.ts.k(me) == K::Err {
            return Sel::Ambig;
        }
        let sizedness = matches!(tr.lang, Lang::Sized | Lang::MetaSized);
        let marker = tr.auto || tr.implicit;
        let infer = self.ts.has(g, VAR);
        let (built, stuck) = if neg {
            (vec![], false)
        } else {
            self.builtin(tr, d, g, me, p)
        };
        // In overlap mode an impl that somebody may add counts, unless something that the trait itself demands is a no.
        if self.mode == Mode::Overlap && !self.knowable(g) {
            let more = self.supertraits(g);
            if more
                .into_iter()
                .skip(1)
                .all(|goal| self.probe(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() }) != V::No)
            {
                return Sel::Ambig;
            }
        }
        if let Some(c) = built.first()
            && (sizedness || self.rules == Rules::New && c.trivial)
        {
            // before all bounds; the old solver only when it surely holds, for else a bound may still be what counts
            if c.trivial || !self.may_be_bound(g, d, tr.lang, p) {
                return Sel::One(c.clone(), None);
            }
            let (c, m) = (c.clone(), self.mark());
            let mut goals = vec![];
            let ok = self.confirm(&c, g, p, &mut goals);
            let v = if ok { self.attempt_in(goals).0 } else { V::No };
            self.undo(m);
            if v == V::Yes || v != V::No && self.rules == Rules::New {
                return Sel::One(c, None);
            }
            if v != V::No {
                return Sel::Ambig;
            }
        }
        // bounds of the type's own declaration
        let mut bounds = vec![];
        if !neg && matches!(self.ts.k(me), K::Proj(_) | K::Opaque(_)) {
            let mut seen = vec![];
            let facts = self.item_facts(me);
            for (i, (f, own)) in facts.into_iter().enumerate() {
                let inner = if matches!(self.ts.k(f), K::For(_)) {
                    self.ts.kid(f, 0)
                } else {
                    f
                };
                if !self.trait_fact(inner, d, tr.lang) {
                    continue;
                }
                let m = self.mark();
                let mut o = vec![];
                let f2 = self.open_fact(f);
                let f2 = self.norm(f2, p, &mut o);
                let ok = self.unify_kids(f2, g);
                let mut r = self.resolve(f2);
                if self.rules == Rules::New && self.resolve(g) == g {
                    r = g
                }
                self.undo(m);
                let r = self.resolve(r);
                if ok && !seen.contains(&r) {
                    if !self.ts.has(r, VAR) || self.rules == Rules::New && r == g {
                        seen.push(r)
                    }
                    bounds.push((C { by: Cand::Bound(i as u16, own), how: How::Clause(f), trivial: false }, own))
                }
            }
        }
        if marker && bounds.iter().any(|b| b.1) {
            let n = bounds.iter().filter(|b| b.1).count();
            if n > 1 && infer {
                return Sel::Ambig;
            }
            return Sel::One(bounds.into_iter().find(|b| b.1).unwrap().0, None);
        }
        // bounds in scope
        let mut env = vec![];
        let mut same_kids: Vec<Vec<T>> = vec![];
        let w = self.w;
        for (i, c) in w.envs.get(p.env).clauses.iter().enumerate() {
            let inner = if matches!(self.ts.k(c.e), K::For(_)) {
                self.ts.kid(c.e, 0)
            } else {
                c.e
            };
            let same = if neg {
                self.ts.k(inner) == K::NotTrait(d)
            } else {
                self.trait_fact(inner, d, tr.lang)
            };
            if !same
                || !self
                    .ts
                    .kids(inner)
                    .iter()
                    .zip(self.ts.kids(g))
                    .all(|(a, b)| self.fact_fits(*a, *b))
            {
                continue;
            }
            let f = if self.explicit { c.x } else { c.e };
            let m = self.mark();
            let f2 = self.open_fact(f);
            let ok = self.unify_kids(f2, g) && !self.leaks(m.regs, p.floor);
            self.undo(m);
            let kids: Vec<T> = self
                .ts
                .kids(if let K::For(_) = self.ts.k(c.x) {
                    self.ts.kid(c.x, 0)
                } else {
                    c.x
                })
                .to_vec();
            if ok && !same_kids.contains(&kids) {
                same_kids.push(kids);
                let global = !self.ts.has(c.x, PARAM | NAMED) && !matches!(self.ts.k(c.x), K::For(_));
                env.push((C { by: Cand::Env(i as u16), how: How::Clause(f), trivial: false }, global))
            }
        }
        let local = env.iter().filter(|e| !e.1).count();
        if local > 0 {
            if env.len() > 1 {
                return Sel::Ambig;
            }
            return Sel::One(env.pop().unwrap().0, None);
        }
        if !bounds.is_empty() {
            if bounds.len() > 1 && infer {
                return Sel::Ambig;
            }
            return Sel::One(bounds.swap_remove(0).0, None);
        }
        // everything else: objects, built-in rules, impls
        let mut cs = built;
        if self.ts.k(me) == K::Dyn && !sizedness && !neg {
            self.object(d, g, me, tr, p, &mut cs)
        }
        if stuck {
            return Sel::Ambig;
        }
        let by_impl = |i| C { by: Cand::Impl(i), how: How::Impl(i), trivial: false };
        let mut rest = self.impls(d, g, me);
        if cs.is_empty() && !tr.marker && !self.w.index.special.contains(&d) {
            // Only impls, and none goes before another. One is chosen as it is; of several, two that may hold settle
            // it: nothing further on can change that.
            let Some(first) = rest.find(|&i| self.impl_fits(i, g, neg)) else {
                return match env.pop() {
                    Some(e) => Sel::One(e.0, None),
                    None => Sel::None,
                };
            };
            let mut next = rest.find(|&i| self.impl_fits(i, g, neg));
            if next.is_none() && env.is_empty() {
                return Sel::One(by_impl(first), None);
            }
            let (mut held, mut deep, mut now) = (None, false, first);
            loop {
                if let Some(s) = self.trial(&by_impl(now), g, p) {
                    if held.is_some() {
                        return Sel::Ambig;
                    }
                    deep |= s.v == V::Deep;
                    held = Some((by_impl(now), s))
                }
                let Some(i) = next else { break };
                now = i;
                next = rest.find(|&i| self.impl_fits(i, g, neg));
            }
            return match (held, env.pop()) {
                (Some((c, s)), _) => Sel::One(c, Some(Box::new(s))),
                (None, Some(e)) => Sel::One(e.0, None),
                _ => {
                    if deep {
                        Sel::Deep
                    } else {
                        Sel::None
                    }
                }
            };
        }
        for i in rest {
            if self.impl_fits(i, g, neg) {
                cs.push(by_impl(i))
            }
        }
        if cs.is_empty() {
            return match env.pop() {
                Some(e) => Sel::One(e.0, None),
                None => Sel::None,
            };
        }
        if cs.len() == 1 && env.is_empty() {
            return Sel::One(cs.pop().unwrap(), None);
        }
        // try each
        let mut left: Vec<(C, Saved)> = vec![];
        let mut deep = false;
        let early = !tr.marker
            && cs
                .iter()
                .all(|c| matches!(c.by, Cand::Impl(i) if self.w.impls[i as usize].wider.is_empty()));
        for c in cs {
            if let Some(s) = self.trial(&c, g, p) {
                deep |= s.v == V::Deep;
                left.push((c, s))
            }
            if early && left.len() == 2 {
                return Sel::Ambig;
            }
        }
        if left.is_empty() {
            return match env.pop() {
                Some(e) => Sel::One(e.0, None),
                None => {
                    if deep {
                        Sel::Deep
                    } else {
                        Sel::None
                    }
                }
            };
        }
        self.winnow(left, infer, tr.marker)
    }
    /// What would follow if this candidate were chosen; `None`: it cannot be.
    fn trial(&mut self, c: &C, g: T, p: &Pend) -> Option<Saved> {
        self.n.trials += 1;
        let m = self.mark();
        let mut goals = vec![];
        let mut saved = None;
        if self.confirm(c, g, p, &mut goals) {
            let whole = std::mem::replace(&mut self.whole, true);
            let (v, rest) = self.attempt_in(goals);
            self.whole = whole;
            if v != V::No && !self.leaks(m.regs, p.floor) {
                saved = Some(self.save(m, v, rest))
            }
        }
        self.undo(m);
        saved
    }
    fn winnow(&mut self, mut left: Vec<(C, Saved)>, infer: bool, marker: bool) -> Sel {
        let one = |x: (C, Saved)| Sel::One(x.0, Some(Box::new(x.1)));
        if left.len() == 1 {
            return one(left.pop().unwrap());
        }
        if self.mode == Mode::Overlap {
            return if left.iter().all(|(c, _)| c.by == Cand::Built) || (marker && !infer) {
                one(left.swap_remove(0))
            } else {
                Sel::Ambig
            };
        }
        // the narrower impl wins, once it surely holds
        let mut i = 0;
        while i < left.len() {
            let Cand::Impl(a) = left[i].0.by else {
                i += 1;
                continue;
            };
            let beaten = left
                .iter()
                .any(|(c, s)| matches!(c.by, Cand::Impl(b) if b != a && s.v == V::Yes && self.specialises(b, a)));
            if beaten {
                left.remove(i);
            } else {
                i += 1
            }
        }
        if left.len() == 1 {
            return one(left.pop().unwrap());
        }
        if let Some(i) = left.iter().position(|(c, _)| matches!(c.by, Cand::Object(_))) {
            let objects = left.iter().filter(|(c, _)| matches!(c.by, Cand::Object(_))).count();
            let impls = left.iter().any(|(c, _)| matches!(c.by, Cand::Impl(_)));
            return if infer && (objects > 1 || impls) {
                Sel::Ambig
            } else {
                one(left.swap_remove(i))
            };
        }
        if left.iter().all(|(c, _)| c.by == Cand::Built) || (marker && !infer) {
            return one(left.swap_remove(0));
        }
        Sel::Ambig
    }
    fn specialises(&self, narrow: ImplId, wide: ImplId) -> bool {
        self.w.impls[narrow as usize].wider.contains(&self.w.impls[wide as usize].d)
    }
    fn may_be_bound(&self, g: T, d: D, lang: Lang, p: &Pend) -> bool {
        self.w.envs.get(p.env).clauses.iter().any(|c| {
            let i = if let K::For(_) = self.ts.k(c.e) {
                self.ts.kid(c.e, 0)
            } else {
                c.e
            };
            self.trait_fact(i, d, lang) && self.fact_fits(self.ts.kid(i, 0), self.ts.kid(g, 0))
        })
    }
    fn trait_fact(&self, t: T, d: D, lang: Lang) -> bool {
        match self.ts.k(t) {
            K::Trait(e) => {
                e == d || (lang == Lang::MetaSized && self.w.traits.get(&e).is_some_and(|t| t.lang == Lang::Sized))
            }
            _ => false,
        }
    }
    /// Like `may_fit`, for a bound: here a parameter is one particular type.
    fn fact_fits(&self, f: T, g: T) -> bool {
        self.fact_fits_in(f, g, &mut 500)
    }
    fn fact_fits_in(&self, f: T, g: T, left: &mut u32) -> bool {
        if *left == 0 {
            return true;
        }
        *left -= 1;
        let g = self.shallow(g);
        if f == g {
            return true;
        }
        let (kf, kg) = (self.ts.k(f), self.ts.k(g));
        use K::*;
        if Self::is_life(kf) && Self::is_life(kg) {
            return !(matches!(kf, Bound(d, _) if d > 0) || matches!(kg, Bound(..))) || matches!(kf, Bound(..));
        }
        match (kf, kg) {
            (_, Var(_) | ConstVar(_) | Err) | (Err | Proj(_), _) => true,
            (Prim(p), IntVar(_)) => (prim::I8..=prim::USIZE).contains(&p),
            (Prim(p), FloatVar(_)) => p > prim::USIZE,
            _ => {
                kf == kg && {
                    let (a, b) = (self.ts.kids(f), self.ts.kids(g));
                    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| self.fact_fits_in(*x, *y, left))
                }
            }
        }
    }
    /// The impls of a trait whose heads may fit a goal, one after the other as they are asked for.
    fn impls(&mut self, d: D, g: T, me: T) -> impl Iterator<Item = ImplId> + use<'w> {
        let w = self.w;
        let index = &w.index;
        let k = self.ts.k(me);
        let head = head(&self.ts, me);
        let p = print(&self.ts, g, |t| self.shallow(t));
        if self.note_reads {
            if let Some(h) = head {
                self.reads.push(Read::Bucket(d, h))
            }
            self.reads.push(Read::Blanket(d))
        }
        let numbers = match k {
            K::IntVar(_) => prim::I8..prim::USIZE + 1,
            K::FloatVar(_) => prim::USIZE + 1..PRIMS.len() as u8,
            _ => 0..0,
        };
        let own = head
            .into_iter()
            .chain(numbers.map(K::Prim))
            .filter_map(move |h| index.by.get(&(d, h)));
        own.chain(index.blanket.get(&d)).flat_map(move |b| b.fits(p))
    }
    fn impl_fits(&mut self, i: ImplId, g: T, neg: bool) -> bool {
        self.n.looked += 1;
        let im = &self.w.impls[i as usize];
        if im.default || im.neg != neg || !self.may_fit(im.head.e, g) {
            return false;
        }
        if (g.is_local() || self.strict) && self.sees.is_some_and(|s| !s[im.krate as usize]) || self.gone == Some(i) {
            return false;
        }
        self.n.fit += 1;
        true
    }
    pub fn supertraits(&mut self, first: T) -> Vec<T> {
        let mut out = vec![first];
        let mut i = 0;
        while i < out.len() {
            let t = out[i];
            i += 1;
            let t = self.open_fact(t);
            let K::Trait(d) = self.ts.k(t) else { continue };
            let args = self.ts.node(t).kids.clone();
            let Some(tr) = self.w.traits.get(&d) else { continue };
            for &s in &tr.supers {
                let k = self.ts.k(s.e);
                let k = if let K::For(_) = k {
                    self.ts.k(self.ts.kid(s.e, 0))
                } else {
                    k
                };
                if matches!(k, K::Trait(_)) {
                    let u = self.inst(s, &args);
                    if !out.contains(&u) {
                        out.push(u)
                    }
                }
            }
        }
        out
    }
    fn object(&mut self, d: D, g: T, me: T, tr: &Trait, p: &Pend, cs: &mut Vec<C>) {
        let kids = self.ts.node(me).kids.clone();
        if tr.auto && kids[1..].iter().any(|&q| self.ts.k(q) == K::DynAuto(d)) {
            cs.push(C { by: Cand::Built, how: How::Goals(vec![], vec![]), trivial: false });
            return;
        }
        for &q in &kids[1..] {
            let K::DynTrait(e, n) = self.ts.k(q) else { continue };
            if !self.w.traits.get(&e).is_some_and(|t| t.dyn_ok) {
                return;
            }
            let h = self.holes(n);
            let mut k = vec![me];
            for &c in self.ts.node(q).kids.clone().iter() {
                k.push(self.ts.open(c, &h))
            }
            let first = self.tr(e, &k);
            for (i, t) in self.supertraits(first).into_iter().enumerate() {
                let inner = if let K::For(_) = self.ts.k(t) {
                    self.ts.kid(t, 0)
                } else {
                    t
                };
                if self.ts.k(inner) != K::Trait(d) {
                    continue;
                }
                let m = self.mark();
                let mut o = vec![];
                let f = self.open_fact(t);
                let f = self.norm(f, p, &mut o);
                let ok = self.unify_kids(f, g);
                self.undo(m);
                if ok {
                    cs.push(C { by: Cand::Object(i as u16), how: How::Clause(t), trivial: false })
                }
            }
        }
    }
    /// The arguments of an impl read off the goal, if its head has all of them and the goal is known as far as the head
    /// goes: then no variables are needed.
    fn fit(&self, im: &Impl, g: T) -> Fit {
        if self.explicit || self.ts.has(im.head.e, ALIAS | ERR) || self.ts.has(g, ERR) || self.mode == Mode::Overlap {
            return Fit::Unify;
        }
        let mut args: Vec<T> = im
            .kinds
            .iter()
            .map(|&k| if k == b'r' { self.w.erased } else { T::NONE })
            .collect();
        let (h, g) = (self.ts.kids(im.head.e), self.ts.kids(g));
        if h.len() != g.len() {
            return Fit::No;
        }
        let mut unify = false;
        for (&h, &g) in h.iter().zip(g) {
            match self.fit_in(h, g, &mut args) {
                Some(true) => {}
                Some(false) => return Fit::No,
                None => unify = true,
            }
        }
        if unify || args.contains(&T::NONE) {
            Fit::Unify
        } else {
            Fit::Args(args)
        }
    }
    /// The same for a type alone: the parameters of an impl from its `Self`.
    pub fn fit_type(&self, pattern: T, kinds: &[u8], t: T) -> Fit {
        if self.explicit || self.ts.has(pattern, ALIAS | ERR) || self.ts.has(t, ERR) || self.mode == Mode::Overlap {
            return Fit::Unify;
        }
        let mut args: Vec<T> = kinds.iter().map(|&k| if k == b'r' { self.w.erased } else { T::NONE }).collect();
        match self.fit_in(pattern, t, &mut args) {
            Some(true) if !args.contains(&T::NONE) => Fit::Args(args),
            Some(false) => Fit::No,
            _ => Fit::Unify,
        }
    }
    /// Whether `h` with these arguments is `g`; `None` if that takes a variable.
    fn fit_in(&self, h: T, g: T, args: &mut [T]) -> Option<bool> {
        let g = self.shallow(g);
        let (nh, ng) = (self.ts.node(h), self.ts.node(g));
        if let K::Param(i) = nh.k {
            if ng.outer > 0 {
                return Some(false);
            }
            let a = &mut args[i as usize];
            if *a == T::NONE {
                *a = g;
                return Some(true);
            }
            return if *a == g {
                Some(true)
            } else if (ng.flags | self.ts.node(*a).flags) & (VAR | PLACE) == 0 {
                Some(false)
            } else {
                None
            };
        }
        // the parameters of the head are the impl's, those of the goal are the asking item's: only without any does the
        // same term mean the same
        if nh.flags & PARAM == 0 && h == g {
            return Some(true);
        }
        if nh.flags & PARAM == 0 && ng.flags & (VAR | PLACE | LVAR) == 0 {
            return Some(false);
        }
        if Self::index(ng.k).is_some() || Self::is_life(ng.k) {
            return None;
        }
        if matches!(nh.k, K::Uneval(_)) || matches!(ng.k, K::Uneval(_)) {
            return None;
        }
        if nh.k != ng.k || nh.kids.len() != ng.kids.len() {
            return Some(false);
        }
        let mut all = Some(true);
        for (&h, &g) in nh.kids.iter().zip(ng.kids.iter()) {
            match self.fit_in(h, g, args) {
                Some(true) => {}
                Some(false) => return Some(false),
                None => all = None,
            }
        }
        all
    }
    pub fn confirm_impl(&mut self, i: ImplId, g: T, p: &Pend, out: &mut Vec<Pend>) -> Option<Vec<T>> {
        let w = self.w;
        let im = &w.impls[i as usize];
        if self.note_reads {
            self.reads.push(Read::Impl(i))
        }
        let args = match self.fit(im, g) {
            Fit::Args(args) => args,
            Fit::No => return None,
            Fit::Unify => {
                let args = self.fresh(&im.kinds);
                let h = self.inst(im.head, &args);
                let h = self.norm(h, p, out);
                if !self.unify_kids(h, g) {
                    return None;
                }
                args
            }
        };
        for &c in &im.clauses {
            if self.sized_clause(c, &args, p.env) {
                continue;
            }
            let t = if self.explicit { c.x } else { c.e };
            let goal = self.inst(c, &args);
            if !self.explicit
                && (self.ts.k(t) == K::Outlives
                    || self.ts.k(t) == K::TypeOutlives && !(self.rules == Rules::New && self.ts.has(goal, VAR)))
            {
                continue;
            }
            out.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
        }
        // what the trait and those above it say of lifetimes is not checked with the impl for every use: each use owes
        // it
        if self.explicit {
            for t in self.supertraits(g) {
                let t = self.open_fact(t);
                let K::Trait(d) = self.ts.k(t) else { continue };
                let k = self.ts.node(t).kids.clone();
                for &s in w.traits.get(&d).map_or(&[][..], |t| &t.supers) {
                    if matches!(self.ts.k(s.x), K::Outlives | K::TypeOutlives) {
                        let goal = self.inst(s, &k);
                        out.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
                    }
                }
            }
        }
        Some(args)
    }
    pub fn confirm(&mut self, c: &C, g: T, p: &Pend, out: &mut Vec<Pend>) -> bool {
        match &c.how {
            How::Impl(i) => self.confirm_impl(*i, g, p, out).is_some(),
            How::Clause(f) => {
                let f = self.open_fact(*f);
                let f = if matches!(c.by, Cand::Env(_)) {
                    f
                } else {
                    self.norm(f, p, out)
                };
                if !self.unify_kids(f, g) {
                    return false;
                }
                if matches!(c.by, Cand::Object(_)) {
                    self.object_owes(g, p, out)
                }
                true
            }
            How::Goals(eqs, goals) => {
                for &(a, b) in eqs {
                    let a = self.norm(a, p, out);
                    let b = self.norm(b, p, out);
                    if !self.unify(a, b) {
                        return false;
                    }
                }
                for &goal in goals {
                    out.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
                }
                true
            }
        }
    }

    /// A `dyn` type has the trait only if what the trait demands of its types holds for it too.
    fn object_owes(&mut self, g: T, p: &Pend, out: &mut Vec<Pend>) {
        let K::Trait(d) = self.ts.k(g) else { return };
        let args = self.ts.node(g).kids.clone();
        let w = self.w;
        let tr = &w.traits[&d];
        let owed = tr.supers.iter().chain(
            tr.items
                .iter()
                .filter_map(|i| w.assocs.get(i))
                .filter(|a| a.is_type && a.kinds.len() == tr.kinds.len())
                .flat_map(|a| a.bounds.iter().chain(&a.others)),
        );
        for &s in owed {
            if !self.explicit && matches!(self.ts.k(s.e), K::Outlives | K::TypeOutlives) {
                continue;
            }
            let goal = self.inst(s, &args);
            out.push(Pend { goal, depth: p.depth + 1, raw: true, ..p.clone() })
        }
    }

    // ---- lifetimes under `for`

    /// Whether the relations since `from` make a lifetime of the goal's own `for` equal to anything outside of it.
    /// Asked only of what the goal itself matched, and in the old solver of the associated types that this leads to:
    /// what nested goals and written `'a: 'b` demand is left to the borrow checker.
    pub fn leaks(&self, from: usize, floor: u32) -> bool {
        if self.lives || floor == u32::MAX || self.regs.len() == from {
            return false;
        }
        let mut of = Done::default();
        fn root(of: &Done, mut t: T) -> T {
            while let Some(u) = of.get(t) {
                t = u
            }
            t
        }
        for &(k, a, b) in &self.regs {
            if k == b'e' {
                let (a, b) = (root(&of, a), root(&of, b));
                if a != b {
                    of.insert(a, b);
                }
            }
        }
        let level = |t: T| match self.ts.k(t) {
            K::LVar(i) => self.lvars[i as usize],
            K::Place(p) => p + 1,
            _ => 0,
        };
        let mut low: FxHashMap<T, u32> = FxHashMap::default();
        let mut places: FxHashMap<T, T> = FxHashMap::default();
        for &(k, a, b) in &self.regs {
            if k != b'e' {
                continue;
            }
            for t in [a, b] {
                let r = root(&of, t);
                let l = low.entry(r).or_insert(u32::MAX);
                *l = (*l).min(level(t));
                if matches!(self.ts.k(t), K::Place(p) if p >= floor) {
                    if places.insert(r, t).is_some_and(|o| o != t) {
                        return true;
                    }
                }
            }
        }
        places.iter().any(|(r, p)| low[r] < level(*p))
    }
    /// Lifetime variables that are known to equal a constant of `for` become that; those that name something outside
    /// are erased.
    fn zonk(&mut self, t: T) -> T {
        if self.lives || !self.ts.has(t, LVAR | NAMED) && !(self.explicit && self.ts.has(t, REGION)) {
            return t;
        }
        let mut of = Done::default();
        fn root(of: &Done, mut t: T) -> T {
            while let Some(u) = of.get(t) {
                t = u
            }
            t
        }
        let rank = |s: &Self, t: T| match s.ts.k(t) {
            K::Place(_) => 2,
            K::LVar(i) => {
                if s.lvars[i as usize] == 0 {
                    3
                } else {
                    1
                }
            }
            _ => 3,
        };
        for i in 0..self.regs.len() {
            let (k, a, b) = self.regs[i];
            if k == b'e' || k == b'h' {
                let (a, b) = (root(&of, a), root(&of, b));
                if a != b {
                    if rank(self, a) >= rank(self, b) {
                        of.insert(b, a);
                    } else {
                        of.insert(a, b);
                    }
                }
            }
        }
        let (erased, lvars) = (self.w.erased, std::mem::take(&mut self.lvars));
        let r = self.ts.map(t, 0, &mut |ts, t, _| {
            if !ts.has(t, REGION) {
                return Some(t);
            }
            match ts.k(t) {
                K::Named(_) | K::Static => Some(erased),
                K::LVar(_) => {
                    let r = root(&of, t);
                    Some(match ts.k(r) {
                        K::Place(_) => r,
                        K::LVar(i) if lvars[i as usize] > 0 => r,
                        _ => erased,
                    })
                }
                _ => None,
            }
        });
        self.lvars = lvars;
        r
    }

    // ---- going on with goals

    /// Works on goals until nothing moves: the verdict on all of them, and those that wait. Bindings stay.
    pub fn attempt(&mut self, goals: Vec<Pend>) -> (V, Vec<Pend>) {
        self.n.attempts += 1;
        self.want = self.first.is_none();
        let r = self.attempt_in(goals);
        self.want = false;
        r
    }
    pub fn try_one(&mut self, p: Pend) -> (V, Vec<Pend>) {
        self.n.attempts += 1;
        self.want = self.first.is_none();
        let r = self.attempt_one(p);
        self.want = false;
        r
    }
    /// After a try whose nested goals are not kept: no constant of `for` is left, so all lifetime variables stand for
    /// something outside of the next one.
    pub fn end_of_try(&mut self, lvars: usize) {
        self.places = 0;
        self.regs.clear();
        for l in &mut self.lvars[lvars..] {
            *l = 0
        }
    }
    pub fn lifetime_variables(&self) -> usize {
        self.lvars.len()
    }
    /// The same for one goal, which most are.
    pub fn attempt_one(&mut self, p: Pend) -> (V, Vec<Pend>) {
        let bound = self.bound.len();
        match self.step(p) {
            Step::Done => (V::Yes, vec![]),
            Step::No => (V::No, vec![]),
            Step::Deep => (V::Deep, vec![]),
            Step::More(v) => self.attempt_in(v),
            Step::Wait(mut p) => {
                if self.bound.len() == bound || self.resolve(p.goal) == p.goal {
                    return (V::Maybe, vec![p]);
                }
                p.depth = p.depth.saturating_add(self.move_cost());
                self.attempt_in(vec![p])
            }
        }
    }
    pub fn attempt_in(&mut self, mut todo: Vec<Pend>) -> (V, Vec<Pend>) {
        let mut worst = V::Yes;
        let r = loop {
            let before = self.bound.len();
            let mut rest: Vec<Pend> = vec![];
            todo.reverse();
            let mut no = false;
            while let Some(p) = todo.pop() {
                let bound = self.bound.len();
                match self.step(p) {
                    Step::Done => {}
                    Step::No => {
                        no = true;
                        break;
                    }
                    Step::Wait(mut p) => {
                        // It moved something and waits still: that costs a level. `?e == M<<?e as Tr>::A>` moves at
                        // every try, for ever, and never gets deeper by itself.
                        if self.bound.len() > bound && self.resolve(p.goal) != p.goal {
                            p.depth = p.depth.saturating_add(self.move_cost())
                        }
                        rest.push(p)
                    }
                    Step::More(v) => todo.extend(v.into_iter().rev()),
                    Step::Deep => worst = V::Deep, // a no may still beat it
                }
            }
            if no {
                break (V::No, vec![]);
                // again if a goal that waits has changed since; a variable that only this pass knew may have been what
                // it waited for
            }
            if rest.is_empty() || self.bound.len() == before || !rest.iter().any(|p| self.resolve(p.goal) != p.goal) {
                break (
                    if worst == V::Deep {
                        V::Deep
                    } else if rest.is_empty() {
                        V::Yes
                    } else {
                        V::Maybe
                    },
                    rest,
                );
            }
            todo = rest;
        };
        r
    }
    /// The verdict on one goal; nothing of it stays.
    pub fn probe(&mut self, p: Pend) -> V {
        let m = self.mark();
        let w = std::mem::replace(&mut self.whole, true);
        let v = self.attempt_one(p).0;
        self.whole = w;
        self.undo(m);
        v
    }
    pub fn plug(&mut self, i: u32, t: T) {
        self.set(i, Var::Is(t))
    }
    pub fn moved(&self, since: usize, vars: usize) -> bool {
        self.bound[since.min(self.bound.len())..].iter().any(|&i| (i as usize) < vars)
    }
    /// Nesting may go four times as deep as in rustc, moves only as often: each makes the types larger.
    pub fn move_cost(&self) -> u16 {
        (self.limit / 128).max(1)
    }
    pub fn variables(&self) -> usize {
        self.vars.len()
    }
    pub fn pend(goal: T, env: EnvId) -> Pend {
        Pend { goal, env, depth: 0, raw: true, up: None, floor: u32::MAX, under: 0 }
    }
    pub fn forget(&mut self) {
        self.memo.clear();
        self.learned.clear()
    }
    /// A goal with variables, asked as a whole: what comes of it depends on its form alone, so it is remembered.
    fn whole_goal(&mut self, g: T, p: Pend) -> Step {
        let p = Pend { under: 0, ..p }; // it names no lifetime, so that no `for` around it matters
        let mut slots: Vec<T> = vec![];
        let form = self.slots(g, &mut slots);
        let key = (form, p.env);
        let at = self.open_stack.len();
        let root = std::mem::take(&mut self.want);
        if let Some((v, by)) = self.recall(key, &mut slots) {
            if root {
                self.first = by
            }
            return match v {
                V::Yes => Step::Done,
                V::No => Step::No,
                V::Deep => Step::Deep,
                V::Maybe => Step::Wait(Pend { goal: g, raw: false, ..p }),
            };
        }
        if let Some(i) = self.open_stack.iter().rposition(|x| *x == key) {
            self.open_low = self.open_low.min(i);
            let co = self.open_stack[i..].iter().all(|x| self.coinductive(x.0));
            return if co {
                Step::Done
            } else {
                Step::Wait(Pend { goal: g, raw: false, ..p })
            };
        }
        self.open_stack.push(key);
        let low = std::mem::replace(&mut self.open_low, usize::MAX);
        let m = self.mark();
        let n = slots.len();
        let first = self.first.take();
        self.want = true;
        let v = match self.step_open(g, p.clone()) {
            Step::Done => V::Yes,
            Step::No => V::No,
            Step::Deep => V::Deep,
            Step::Wait(_) => V::Maybe,
            Step::More(v) => self.attempt_in(v).0,
        };
        let by = self.first.take();
        self.first = if root { by } else { first };
        self.open_stack.pop();
        let mylow = self.open_low;
        self.open_low = low.min(mylow);
        if v == V::No {
            self.undo(m)
        }
        if mylow >= at && v != V::Deep {
            self.remember(key, &mut slots, n, v, by)
        }
        match v {
            V::Yes => Step::Done,
            V::No => Step::No,
            V::Deep => Step::Deep,
            V::Maybe => Step::Wait(Pend { goal: g, raw: false, ..p }),
        }
    }
    /// What came of a goal of this form before; its bindings are made again.
    pub fn recall(&mut self, key: (T, EnvId), slots: &mut Vec<T>) -> Option<(V, Option<Option<Cand>>)> {
        if !self.use_memo {
            return None;
        }
        let Memo { v, by, learned } = self.memo.get(&key)?.clone();
        self.n.remembered += 1;
        for (i, at) in learned.enumerate() {
            let t = self.learned[at as usize];
            if self.ts.k(t) == K::Slot(self.kind_of(slots[i]), i as u32) {
                continue;
            }
            let u = self.fill(t, slots);
            if !self.unify(slots[i], u) {
                return Some((V::No, by));
            }
        }
        Some((v, by))
    }
    /// `n`: how many variables the goal had.
    pub fn remember(&mut self, key: (T, EnvId), slots: &mut Vec<T>, n: usize, v: V, by: Option<Option<Cand>>) {
        let nothing = v == V::No || slots[..n].iter().all(|&t| self.shallow(t) == t);
        let from = self.learned.len() as u32;
        if !nothing {
            for i in 0..n {
                let t = self.resolve(slots[i]);
                let t = self.slots(t, slots);
                self.learned.push(t)
            }
        }
        self.memo.insert(key, Memo { v, by, learned: from..self.learned.len() as u32 });
    }
    fn kind_of(&self, t: T) -> u8 {
        match self.ts.k(t) {
            K::Var(_) => b't',
            K::IntVar(_) => b'i',
            K::FloatVar(_) => b'f',
            _ => b'c',
        }
    }
    pub fn slots(&mut self, t: T, slots: &mut Vec<T>) -> T {
        if !self.ts.has(t, VAR) {
            return t;
        }
        let all = &mut self.slot_terms;
        self.ts.map(t, 0, &mut |ts, t, _| {
            if !ts.has(t, VAR) {
                return Some(t);
            }
            let k = match ts.k(t) {
                K::Var(_) => b't',
                K::IntVar(_) => b'i',
                K::FloatVar(_) => b'f',
                K::ConstVar(_) => b'c',
                _ => return None,
            };
            let i = slots.iter().position(|x| *x == t).unwrap_or_else(|| {
                slots.push(t);
                slots.len() - 1
            });
            Some(Self::slot(ts, all, k, i as u32))
        })
    }
    fn fill(&mut self, t: T, slots: &mut Vec<T>) -> T {
        let mut need = vec![];
        self.ts.visit(t, &mut |t| {
            if let K::Slot(k, i) = self.ts.k(t) {
                need.push((i as usize, k))
            }
            self.ts.has(t, SLOT)
        });
        need.sort();
        for (i, k) in need {
            while slots.len() <= i {
                let x = self.var(k);
                slots.push(x)
            }
        }
        let s: &[T] = slots;
        self.ts.map(t, 0, &mut |ts, t, _| {
            if !ts.has(t, SLOT) {
                return Some(t);
            }
            if let K::Slot(_, i) = ts.k(t) {
                Some(s[i as usize])
            } else {
                None
            }
        })
    }
    fn step(&mut self, p: Pend) -> Step {
        self.nest += 1;
        if self.nest > 1500 {
            self.nest -= 1;
            if self.trace {
                println!("nested too deep: {}", self.ts.show(p.goal, &|d| self.w.name(d).into()))
            }
            self.gap("nested too deep");
            return Step::Deep;
        }
        // after one branch that ran too deep, what else its parents ask may go a quarter of what is left, or doubling
        // types take 2^128 steps
        let (limit, over) = (self.limit, std::mem::take(&mut self.over));
        if over {
            self.limit = p.depth.min(limit) + limit.saturating_sub(p.depth).min(128) / 4
        }
        let explicit = self.explicit;
        let r = self.step_in(p);
        self.explicit = explicit;
        self.limit = limit;
        self.over |= over || matches!(r, Step::Deep);
        self.nest -= 1;
        r
    }
    fn step_in(&mut self, p: Pend) -> Step {
        let want = std::mem::take(&mut self.want);
        self.n.steps += 1;
        if self.n.steps > self.fuel {
            self.gap("out of fuel");
            return Step::Deep;
        }
        let mut g = self.resolve(p.goal);
        if p.depth <= self.limit
            && let Some(_) = self.on_variable(g)
        {
            return Step::Wait(Pend {
                goal: g,
                raw: false,
                floor: if self.ts.k(g) == K::Eq { p.floor } else { u32::MAX },
                ..p
            });
        }
        if !g.is_local()
            && let Some((v, by)) = self.known(g, p.env, p.depth)
        {
            if want {
                self.first = by.or(self.first)
            }
            return match v {
                V::Yes => Step::Done,
                V::No => Step::No,
                V::Deep => Step::Deep,
                V::Maybe => Step::Wait(Pend { goal: g, raw: false, ..p }),
            };
        }
        let mut p = p;
        let mut direct = false;
        if let K::For(n) = self.ts.k(g) {
            let b = self.ts.kid(g, 0);
            if self.lives {
                let h = self.place(n);
                g = self.ts.open(b, &h)
            } else if !g.is_local() && !std::mem::take(&mut self.in_for) {
                let a = self.ask(g, p.env, p.depth);
                if want {
                    self.first = Some(a.by)
                }
                return match a.v {
                    V::Yes => Step::Done,
                    V::No => Step::No,
                    V::Deep => Step::Deep,
                    V::Maybe => Step::Wait(Pend { goal: g, ..p }),
                };
            } else {
                direct = true;
                self.explicit = true;
                let places = std::mem::replace(&mut self.places, p.under);
                let b = self.relive(b);
                self.places = places;
                p.floor = self.places;
                let h = self.place(n);
                p.under = self.places;
                g = self.ts.open(b, &h)
            }
        } else if matches!(self.ts.k(g), K::Trait(_) | K::NotTrait(_)) {
            p.floor = u32::MAX
        }
        let mut out = vec![];
        if p.raw {
            g = self.norm_goal(g, &p, &mut out);
            g = self.resolve(g)
        }
        if p.depth > self.limit {
            return Step::Deep;
        }
        if self.trace {
            let w = self.w;
            println!("{}{} {}", " ".repeat(self.stack.len()), p.depth, self.ts.show(g, &|d| w.name(d).into()))
        }
        self.want = want;
        self.direct = direct;
        if self.whole
            && !self.explicit
            && g.is_local()
            && matches!(self.ts.k(g), K::Trait(_))
            && self.ts.has(g, LVAR)
            && !self.ts.has(g, PLACE)
        {
            g = self.zonk(g)
        }
        if self.whole
            && !self.explicit
            && g.is_local()
            && !self.lives
            && !self.ts.has(g, PLACE | LVAR)
            && (matches!(self.ts.k(g), K::Trait(_)) && !matches!(self.ts.k(self.ts.kid(g, 0)), K::Var(_))
                || self.ts.k(g) == K::Eq
                    && self.ts.has(self.ts.kid(g, 0), VAR)
                    && matches!(self.ts.k(self.ts.kid(g, 0)), K::Proj(_)))
        {
            let s = self.whole_goal(g, p);
            return Self::more(out, s);
        }
        let s = self.step_open(g, p);
        Self::more(out, s)
    }
    fn more(mut out: Vec<Pend>, s: Step) -> Step {
        match s {
            Step::Done => {
                if out.is_empty() {
                    Step::Done
                } else {
                    Step::More(out)
                }
            }
            Step::Wait(q) => {
                if out.is_empty() {
                    Step::Wait(q)
                } else {
                    out.push(q);
                    Step::More(out)
                }
            }
            Step::More(v) => {
                out.extend(v);
                Step::More(out)
            }
            s => s,
        }
    }
    fn step_open(&mut self, g: T, p: Pend) -> Step {
        let wait = |g: T, p: Pend| Step::Wait(Pend { goal: g, raw: false, ..p });
        let root = std::mem::take(&mut self.want);
        let direct = std::mem::take(&mut self.direct);
        match self.ts.k(g) {
            K::Trait(_) | K::NotTrait(_) => {
                if self.lives && self.step_with_lives(g, &p) {
                    return Step::Done;
                }
                if self.ts.has(g, PLACE | LVAR) {
                    self.explicit = true
                }
                let g = self.zonk(g);
                if !g.is_local() && !direct {
                    let a = self.ask(g, p.env, p.depth);
                    if root {
                        self.first = Some(a.by)
                    }
                    match a.v {
                        V::Yes => Step::Done,
                        V::No => Step::No,
                        V::Deep => Step::Deep,
                        V::Maybe => wait(g, p),
                    }
                } else if let Some(v) = self.above(g, &p) {
                    match v {
                        V::Yes => Step::Done,
                        V::Maybe => wait(g, p),
                        _ => Step::Deep,
                    }
                } else {
                    let from = self.regs.len();
                    // the goal stands above whatever is asked for its sake, in trials as well; `whole_goal` has its own
                    // stack for that
                    let up = if self.whole || matches!(self.ts.k(self.ts.kid(g, 0)), K::Var(_)) {
                        p.up.clone()
                    } else {
                        let form = self.slots(g, &mut vec![]);
                        Some(Rc::new(Up { goal: g, form, env: p.env, up: p.up.clone() }))
                    };
                    let q = Pend { goal: g, up, ..p.clone() };
                    match self.select(g, &q) {
                        Sel::Ambig => wait(g, p),
                        Sel::None => {
                            if root {
                                self.first = Some(None)
                            }
                            Step::No
                        }
                        Sel::Deep => Step::Deep,
                        Sel::One(c, saved) => {
                            if root {
                                self.first = Some(Some(c.by))
                            }
                            let mut goals = vec![];
                            match saved {
                                Some(s) => {
                                    let (v, rest) = self.again(*s);
                                    if v == V::Deep {
                                        Step::Deep
                                    } else {
                                        goals = rest;
                                        Step::More(goals)
                                    }
                                }
                                None => {
                                    if self.confirm(&c, g, &q, &mut goals) && !self.leaks(from, q.floor) {
                                        if q.floor == u32::MAX {
                                            for r in &mut self.regs[from..] {
                                                if r.0 == b'e' {
                                                    r.0 = b'h'
                                                }
                                            }
                                        }
                                        Step::More(goals)
                                    } else {
                                        Step::No
                                    }
                                }
                            }
                        }
                    }
                }
            }
            K::Eq => {
                let (a, t) = (self.ts.kid(g, 0), self.ts.kid(g, 1));
                if !matches!(self.ts.k(a), K::Proj(_)) {
                    if self.settle(a, t) {
                        Step::Done
                    } else if self.stuck {
                        wait(g, p)
                    } else {
                        Step::No
                    }
                } else {
                    if self.lives
                        && let Some(v) = self.value_with_lives(a, p.env)
                    {
                        return if self.unify(v, t) { Step::Done } else { Step::No };
                    }
                    if self.ts.has(a, PLACE | LVAR) {
                        self.explicit = true
                    }
                    let a = self.zonk(a);
                    let from = self.regs.len();
                    let old = self.rules == Rules::Old;
                    let r = if !a.is_local() && !(old && p.floor != u32::MAX && self.ts.has(a, PLACE)) {
                        let r = self.ask(a, p.env, p.depth);
                        match (r.v, r.value) {
                            (V::Yes, Some(v)) => {
                                let s = self.settle(v, t);
                                if s && old && self.leaks(from, p.floor) {
                                    Step::No
                                } else if s {
                                    Step::Done
                                } else if self.stuck {
                                    let g = self.ts.mk(K::Eq, &[a, t]);
                                    wait(g, p)
                                } else {
                                    Step::No
                                }
                            }
                            (V::Maybe, Some(v)) => {
                                if self.settle(v, t) || self.stuck {
                                    let g = self.ts.mk(K::Eq, &[a, t]);
                                    wait(g, p)
                                } else {
                                    Step::No
                                }
                            }
                            (V::No, _) => Step::No,
                            (V::Deep, _) => Step::Deep,
                            _ => {
                                let g = self.ts.mk(K::Eq, &[a, t]);
                                wait(g, p)
                            }
                        }
                    } else {
                        match self.project(a, &p) {
                            Pr::Is(v, mut goals) => {
                                let q = Pend { depth: p.depth + 1, ..p.clone() };
                                let v = self.norm(v, &q, &mut goals);
                                if self.settle(v, t) && !(old && self.leaks(from, p.floor)) {
                                    Step::More(goals)
                                } else if self.stuck {
                                    let g = self.ts.mk(K::Eq, &[a, t]);
                                    wait(g, p)
                                } else {
                                    Step::No
                                }
                            }
                            Pr::Rigid => {
                                if self.unify(a, t) {
                                    Step::Done
                                } else {
                                    Step::No
                                }
                            }
                            Pr::Ambig => {
                                let g = self.ts.mk(K::Eq, &[a, t]);
                                wait(g, p)
                            }
                            Pr::No => Step::No,
                            Pr::Deep => Step::Deep,
                        }
                    };
                    if !old {
                        for r in self.regs.iter_mut().skip(from) {
                            if r.0 == b'e' {
                                r.0 = b'h'
                            }
                        }
                    }
                    r
                }
            }
            K::Wf
                if g.is_local()
                    && let Some(formed) = self.formed_so_far(self.ts.kid(g, 0), p.env) =>
            {
                if formed {
                    Step::Done
                } else {
                    wait(g, p)
                }
            }
            K::Wf => {
                let t = self.shallow(self.ts.kid(g, 0));
                if matches!(self.ts.k(t), K::Var(_) | K::ConstVar(_)) {
                    wait(g, p)
                } else if !g.is_local() && !self.ts.has(g, PLACE) {
                    let a = self.ask(g, p.env, p.depth);
                    match a.v {
                        V::Yes => Step::Done,
                        V::No => Step::No,
                        V::Deep => Step::Deep,
                        V::Maybe => wait(g, p),
                    }
                } else {
                    let mut goals = vec![];
                    self.well_formed(t, &p, &mut goals);
                    Step::More(goals)
                }
            }
            K::Outlives => {
                if self.explicit {
                    let (a, b) = (self.ts.kid(g, 0), self.ts.kid(g, 1));
                    self.regs.push((b'o', a, b));
                }
                Step::Done
            }
            K::TypeOutlives if self.rules == Rules::New && self.ts.has(g, VAR) => wait(g, p),
            K::TypeOutlives => {
                if self.explicit && (self.lives || self.ts.has(g, PLACE)) {
                    let (a, b) = (self.ts.kid(g, 0), self.ts.kid(g, 1));
                    let mut parts = vec![];
                    self.parts(a, &mut parts);
                    for t in parts {
                        self.regs.push((b'o', t, b))
                    }
                }
                Step::Done
            }
            K::HasType => {
                let c = self.shallow(self.ts.kid(g, 0));
                if matches!(self.ts.k(c), K::ConstVar(_)) {
                    wait(g, p)
                } else {
                    Step::Done
                }
            }
            K::DynCompat(d) => {
                if self.w.traits.get(&d).is_none_or(|t| t.dyn_ok) {
                    Step::Done
                } else {
                    Step::No
                }
            }
            K::Sub | K::Coerce => {
                let (a, b) = (self.shallow(self.ts.kid(g, 0)), self.shallow(self.ts.kid(g, 1)));
                if matches!((self.ts.k(a), self.ts.k(b)), (K::Var(_), K::Var(_))) {
                    wait(g, p)
                } else if self.unify(a, b) {
                    Step::Done
                } else if self.ts.has(a, REGION) {
                    self.gap("subtyping under for");
                    Step::Done
                } else {
                    Step::No
                }
            }
            K::Ambiguous => wait(g, p),
            _ => {
                self.gap("predicate not covered");
                Step::Done
            }
        }
    }
    /// What in a type must outlive what the type must outlive: its lifetimes, and its parameters as a whole.
    pub fn parts(&self, t: T, out: &mut Vec<T>) {
        let n = self.ts.node(t);
        if Self::is_life(n.k) {
            if !matches!(n.k, K::Bound(..)) && !out.contains(&t) {
                out.push(t)
            }
            return;
        }
        if matches!(n.k, K::Param(_)) {
            if self.lives && !out.contains(&t) {
                out.push(t)
            }
            return;
        }
        if n.flags & (REGION | PLACE | LVAR | PARAM) == 0 {
            return;
        }
        match n.k {
            K::Proj(_) | K::Opaque(_) if !self.lives => {}
            K::Closure(_) | K::CoClosure(_) => {
                if let Some(&u) = n.kids.last() {
                    self.parts(u, out)
                }
            }
            K::Coroutine(_) => {
                for &c in &n.kids[n.kids.len() - 4..] {
                    self.parts(c, out)
                }
            }
            _ => {
                for &c in n.kids.iter() {
                    self.parts(c, out)
                }
            }
        }
    }
    /// Whether the goal is asked within itself, and what that means: it holds, it never can, or, with other variables,
    /// nothing yet.
    fn above(&mut self, g: T, p: &Pend) -> Option<V> {
        let mut u = p.up.clone();
        let mut co = self.coinductive(g);
        while let Some(x) = u {
            co &= self.coinductive(x.goal);
            if x.env == p.env && self.ts.k(x.goal) == self.ts.k(g) {
                let h = self.resolve(x.goal);
                let h = self.zonk(h);
                if h == g {
                    return Some(if co { V::Yes } else { V::Deep });
                }
                if x.form == self.slots(g, &mut vec![]) {
                    return Some(if co { V::Yes } else { V::Maybe });
                }
            }
            u = x.up.clone()
        }
        None
    }
    fn coinductive(&self, g: T) -> bool {
        match self.ts.k(g) {
            K::Trait(d) => self.w.traits.get(&d).is_some_and(|t| t.co),
            K::Proj(_) => true,
            K::For(_) => self.coinductive(self.ts.kid(g, 0)),
            _ => false,
        }
    }

    // ---- goals without variables

    /// Only those bounds that a goal can come to.
    pub fn cut_env(&self, g: T, e: EnvId) -> EnvId {
        if e == Envs::EMPTY || !self.cut {
            e
        } else {
            self.w.envs.cut_to(&self.w.g, e, self.ts.node(g).params)
        }
    }
    fn mine(&self, g: T) -> bool {
        if self.own.is_empty() {
            return false;
        }
        let mut hit = false;
        self.ts.visit(g, &mut |t| {
            if let K::Opaque(d) | K::Coroutine(d) | K::Witness(d) = self.ts.k(t) {
                hit |= self.own.contains(&d)
            }
            !hit
        });
        hit
    }
    /// The number of the answer to a goal about a trait if it is a plain yes: what `known` says, for who does not want
    /// to know by what.
    #[inline]
    pub fn known_yes(&self, g: T, env: EnvId) -> Option<u32> {
        if g.is_local()
            || self.explicit
            || self.lives
            || self.note_reads
            || !self.use_table
            || !self.own.is_empty()
            || self.mode == Mode::Overlap
            || self.limit < Known::LOW
        {
            return None;
        }
        let n = self.ts.node(g);
        if n.flags & (ALIAS | OPAQUE | PLACE) != 0 || !matches!(n.k, K::Trait(_)) {
            return None;
        }
        self.table().yes(n, self.cut_env(g, env))
    }
    /// The answer to a goal without variables whose types are written out, and for a trait what it was chosen by;
    /// `None`: it must be worked on.
    pub fn known(&mut self, g: T, env: EnvId, depth: u16) -> Option<(V, Option<Option<Cand>>)> {
        let n = self.ts.node(g);
        if g.is_local() || self.explicit || self.lives || n.flags & (ALIAS | OPAQUE | PLACE) != 0 {
            return None;
        }
        match n.k {
            K::Trait(d) => {
                // a parameter is `Sized` by a bound, all others by themselves
                if Some(d) == self.w.envs.sized
                    && self.plainly(g, env)
                    && !matches!(self.ts.k(self.ts.kid(g, 0)), K::Param(_))
                {
                    return Some((V::Yes, Some(Some(Cand::Built))));
                }
                let a = self.ask(g, env, depth);
                Some((a.v, Some(a.by)))
            }
            K::NotTrait(_) => {
                let a = self.ask(g, env, depth);
                Some((a.v, Some(a.by)))
            }
            K::For(_) if !self.in_for => {
                let a = self.ask(g, env, depth);
                Some((a.v, Some(a.by)))
            }
            K::Wf => Some((
                if self.plainly(g, env) {
                    V::Yes
                } else {
                    self.ask(g, env, depth).v
                },
                None,
            )),
            _ => None,
        }
    }
    /// The unbound variable that a resolved goal is about, if it is about one: nothing can be said before that is
    /// known.
    pub fn on_variable(&self, g: T) -> Option<T> {
        let n = self.ts.node(g);
        if n.flags & VAR == 0 || self.lives {
            return None;
        }
        let alias = |t: T| self.ts.has(t, ALIAS | OPAQUE);
        let me = match n.k {
            K::Trait(_) | K::NotTrait(_) | K::Wf if n.flags & (ALIAS | OPAQUE) == 0 => n.kids[0],
            K::Eq => {
                let a = self.ts.node(n.kids[0]);
                if !matches!(a.k, K::Proj(_)) || alias(n.kids[1]) || a.kids.iter().any(|&t| alias(t)) {
                    return None;
                }
                a.kids[0]
            }
            _ => return None,
        };
        matches!(self.ts.k(me), K::Var(_)).then_some(me)
    }
    pub fn table(&self) -> &'w Known {
        &self.w.known[self.rules as usize + 2 * (self.mode == Mode::Code) as usize]
    }
    /// The one answer to a goal without variables.
    pub fn ask(&mut self, g: T, env: EnvId, depth: u16) -> Found {
        debug_assert!(!g.is_local());
        let env = self.cut_env(g, env);
        if !self.ts.has(g, PLACE) {
            return self.ask_plain(g, env, depth);
        }
        // the constants of `for` are numbered by first use, so that equal questions are equal
        let mut ps = vec![];
        self.ts.visit(g, &mut |t| {
            if matches!(self.ts.k(t), K::Place(_)) && !ps.contains(&t) {
                ps.push(t)
            }
            self.ts.has(t, PLACE)
        });
        let new: Vec<T> = (0..ps.len()).map(|i| self.ts.mk(K::Place(i as u32), &[])).collect();
        let swap = |ts: &mut Terms, t: T, a: &[T], b: &[T]| {
            ts.map(t, 0, &mut |ts, t, _| {
                if !ts.has(t, PLACE) {
                    Some(t)
                } else {
                    a.iter().position(|x| *x == t).map(|i| b[i])
                }
            })
        };
        let g2 = swap(&mut self.ts, g, &ps, &new);
        let mut a = self.ask_plain(g2, env, depth);
        a.value = a.value.map(|v| swap(&mut self.ts, v, &new, &ps));
        a
    }
    fn ask_plain(&mut self, g: T, env: EnvId, depth: u16) -> Found {
        let mine = self.mode == Mode::Overlap || self.mine(g);
        let left = self.limit.saturating_sub(depth);
        let key = (g, env);
        let ans = |v, by, value, height| Found { v, by, value, height };
        if self.use_table {
            let found = if mine {
                self.mine.get(&key).map(|&(said, allowed)| (said, allowed, None))
            } else {
                let t = self.table();
                t.find(self.ts.node(g), g, env).map(|i| {
                    let a = t.all.get(i);
                    (a.said, a.allowed, Some(i))
                })
            };
            if let Some((said, allowed, i)) = found
                && if said.v == V::Deep {
                    left <= allowed
                } else {
                    said.height <= left
                }
            {
                self.n.hits += 1;
                self.height = self.height.max(said.height + 1);
                if self.note_reads
                    && let Some(i) = i
                {
                    self.reads.push(Read::Answer(i))
                }
                return said;
            }
        }
        if let Some(&x) = self.prov.get(&key) {
            self.low = self.low.min(x.low);
            self.height = self.height.max(x.height);
            return ans(x.v, x.by, x.value, x.height);
        }
        if let Some(i) = self.stack.iter().rposition(|s| *s == key) {
            self.low = self.low.min(i);
            let co = (i..self.stack.len()).all(|j| self.coinductive(self.stack[j].0))
                && matches!(self.ts.k(g), K::Trait(_) | K::For(_));
            return ans(if co { V::Yes } else { V::Deep }, None, None, 0);
        }
        if depth > self.limit {
            return ans(V::Deep, None, None, 0);
        }
        self.n.worked += 1;
        let trials = self.n.trials;
        let at = self.stack.len();
        self.stack.push(key);
        let m = self.mark();
        let (low, height, explicit, places, first) = (
            std::mem::replace(&mut self.low, usize::MAX),
            std::mem::take(&mut self.height),
            self.explicit,
            self.places,
            self.first.take(),
        );
        let reads = std::mem::take(&mut self.reads);
        let regs = std::mem::take(&mut self.regs);
        let lives = std::mem::take(&mut self.lives);
        let mut ps = 0;
        if self.ts.has(g, PLACE) {
            self.ts.visit(g, &mut |t| {
                if let K::Place(p) = self.ts.k(t) {
                    ps = ps.max(p + 1)
                }
                true
            })
        }
        self.explicit = ps > 0 || matches!(self.ts.k(g), K::For(_));
        self.places = 0;
        let q = if ps > 0 {
            let mut n = self.lvars.len() as u32;
            let r = self.ts.map_each(g, &mut |ts, t| {
                if ts.k(t) == K::Erased {
                    n += 1;
                    Some(ts.mk(K::LVar(n - 1), &[]))
                } else {
                    None
                }
            });
            while self.lvars.len() < n as usize {
                self.lvars.push(0)
            }
            r
        } else {
            g
        };
        self.places = ps;
        let over = std::mem::take(&mut self.over);
        let whole = std::mem::replace(&mut self.whole, true);
        let p = Pend { goal: q, env, depth, raw: false, up: None, floor: u32::MAX, under: ps };
        let (mut v, by, mut value) = self.work(q, &p);
        self.whole = whole;
        self.over |= over || v == V::Deep;
        if let Some(x) = value {
            let x = self.resolve(x);
            let x = self.zonk(x);
            if self.ts.has(x, VAR) {
                value = None;
                if v == V::Yes {
                    v = V::Maybe
                }
            } else {
                let x = if self.ts.has(x, LVAR) { self.ts.erase(x) } else { x };
                value = Some(x)
            }
        }
        self.undo(Mark { regs: 0, ..m });
        self.stack.pop();
        let mylow = self.low;
        let myheight = self.height;
        let myreads = std::mem::replace(&mut self.reads, reads);
        self.explicit = explicit;
        self.places = places;
        self.first = first;
        self.regs = regs;
        self.lives = lives;
        self.low = low.min(mylow);
        self.height = height.max(if mylow < at && v != V::No {
            myheight
        } else {
            myheight + 1
        });
        // All members of a cycle have one height, the highest they lead to outside of it and their number: so it does
        // not matter where one came in.
        let ring = if mylow == at {
            self.prov.values().filter(|x| x.low >= at).count() as u16
        } else {
            0
        };
        let myheight = myheight.saturating_add(ring);
        if ring > 0 {
            self.height = self.height.max(myheight.saturating_add(1))
        }
        let a = ans(v, by, value, myheight);
        let mut reads = myreads;
        if self.note_reads {
            let mut s = rustc_hash::FxHashSet::default();
            reads.retain(|x| s.insert(*x));
        }
        if self.trace {
            let w = self.w;
            println!(
                "{}= {:?} {:?} {} {}",
                " ".repeat(self.stack.len()),
                a.v,
                a.by,
                self.ts.show(g, &|d| w.name(d).into()),
                a.value.map_or(String::new(), |v| self.ts.show(v, &|d| w.name(d).into()))
            )
        }
        // An answer that rests on a question still open is good only while that is open; a no would be one in any case.
        if mylow < at && v != V::No {
            for x in self.prov.values_mut() {
                if x.low >= at {
                    x.low = mylow;
                    x.plain &= v == V::Yes
                }
            }
            self.prov
                .insert(key, Prov { v, value, by, low: mylow, height: myheight, plain: self.n.trials == trials });
            return a;
        }
        // The cycle ends here. If it holds, so does everybody on it, for each needs all the others.
        if !self.prov.is_empty() {
            let mut members = vec![];
            self.prov.retain(|k, x| {
                if x.low >= at {
                    members.push((*k, *x));
                    false
                } else {
                    true
                }
            });
            if v == V::Yes && !mine && self.use_table && !self.note_reads {
                for ((g, env), x) in members {
                    if x.plain && x.v == V::Yes && !self.mine(g) {
                        self.table().put(
                            self.ts.node(g),
                            Answer::new(g, env, ans(x.v, x.by, x.value, myheight), left, Box::new([])),
                        );
                    }
                }
            }
        }
        if !self.use_table {
            return a;
        }
        if mine {
            if self.mine.get(&key).is_none_or(|old| old.0.v == V::Deep && left > old.1) {
                self.mine.insert(key, (a, left));
            }
        } else {
            let i = self.table().put(self.ts.node(g), Answer::new(g, env, a, left, reads.into()));
            if self.note_reads {
                self.reads.push(Read::Answer(i))
            }
        }
        a
    }
    pub fn work(&mut self, g: T, p: &Pend) -> (V, Option<Cand>, Option<T>) {
        match self.ts.k(g) {
            K::Trait(_) | K::NotTrait(_) => match self.select(g, p) {
                Sel::Ambig => (V::Maybe, None, None),
                Sel::None => (V::No, None, None),
                Sel::Deep => (V::Deep, None, None),
                Sel::One(c, Some(s)) => {
                    let (v, rest) = self.again(*s);
                    let v = if v == V::Maybe { self.attempt_in(rest).0 } else { v };
                    (v, Some(c.by), None)
                }
                Sel::One(c, None) => {
                    let mut goals = vec![];
                    if !self.confirm(&c, g, p, &mut goals) {
                        return (V::No, Some(c.by), None);
                    }
                    (self.attempt_in(goals).0, Some(c.by), None)
                }
            },
            K::Proj(_) => match self.project(g, p) {
                Pr::Is(v, mut goals) => {
                    let q = Pend { depth: p.depth + 1, ..p.clone() };
                    let v = self.norm(v, &q, &mut goals);
                    (self.attempt_in(goals).0, None, Some(v))
                }
                Pr::Rigid => (V::Yes, None, Some(g)),
                Pr::Ambig => (V::Maybe, None, None),
                Pr::No => (V::No, None, None),
                Pr::Deep => (V::Deep, None, None),
            },
            K::Wf => {
                let mut goals = vec![];
                let t = self.ts.kid(g, 0);
                self.well_formed(t, p, &mut goals);
                (self.attempt_in(goals).0, None, None)
            }
            K::For(_) => {
                self.in_for = true;
                self.want = true;
                let (v, _) = self.attempt_one(Pend { raw: true, ..p.clone() });
                self.in_for = false;
                (v, self.first.take().flatten(), None)
            }
            k => unreachable!("{k:?}"),
        }
    }
    pub fn note(&mut self, r: Read) {
        if self.note_reads {
            self.reads.push(r)
        }
    }
}

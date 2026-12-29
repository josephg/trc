//! Which type has which trait: `holds` and `select` for types without parameters, `follows` with bounds in scope,
//! `auto`.
use crate::fail::Unmet;
use crate::unmet::Step;
use crate::{attr, glob::*, lex::*, util::*};

thread_local!(static GOALS: std::cell::RefCell<Goals> = const { std::cell::RefCell::new(Goals { l: vec![],
    low: usize::MAX, n: 0 }) });
/// One level more in what a thread counts, until it is dropped: also if an error leaves it that is caught.
pub struct Nest(&'static std::thread::LocalKey<std::cell::Cell<u32>>);
impl Nest {
    #[inline]
    pub fn on(of: &'static std::thread::LocalKey<std::cell::Cell<u32>>) -> Nest {
        of.set(of.get() + 1);
        Nest(of)
    }
}
impl Drop for Nest {
    #[inline]
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}
/// What `follows` and `type_by_impl` ask of the impls, with the parameters in scope.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Goal {
    /// Do these arguments have this trait?
    Holds(TraitId, Ty),
    /// What is this associated type of these arguments, with these of its own?
    Is(ATyId, Ty, Ty),
}
/// The goals that this thread asks for, each needed by the one before, and the answers found on the way. Each goal
/// needs several others, and these mostly the same ones in turn: without this a question can take for ever, as that for
/// `impl<T: Deref> Tr for T where T::Target: Tr`, which goes on until it is given up.
#[derive(Default)]
struct Asked {
    /// The bounds in scope, by their place, and whether opaque types are known: the answers are for these.
    under: (usize, usize, bool),
    goals: Vec<Goal>,
    /// The answers, each for goals that are asked as deep as this or deeper.
    known: std::collections::HashMap<Goal, (Option<Ty>, u32), Bh>,
    /// The first of `goals` on which an answer depends that was given because the goal needs itself: that is not kept.
    /// `usize::MAX`: none was given.
    first: usize,
    /// Was one given up because it was too deep? Asked less deep it may have another answer.
    is_cut: bool,
}
thread_local!(static ASKED: std::cell::RefCell<Asked> = std::cell::RefCell::default());

/// The bounds that this thread looks for impls for, each needed by the one before, the first of them on which an answer
/// that is not final depends, and how many of these there were.
struct Goals {
    l: Vec<(TraitId, Ty)>,
    low: usize,
    n: u32,
}
impl Goals {
    /// `f()`, which finds the impl for `args: tr`, and whether that is the last word. What needs itself does not hold,
    /// or does if all on the way are `#[rustc_coinductive]`.
    fn with(g: &G, tr: TraitId, args: Ty, f: impl FnOnce() -> Sel) -> (Sel, bool) {
        struct Out;
        impl Drop for Out {
            fn drop(&mut self) {
                GOALS.with_borrow_mut(|x| {
                    x.l.pop();
                });
            }
        }
        let again = GOALS.with_borrow_mut(|x| {
            let Some(k) = x.l.iter().position(|y| *y == (tr, args)) else {
                x.l.push((tr, args));
                return None;
            };
            (x.low, x.n) = (x.low.min(k), x.n + 1);
            Some((x.l[k..].iter().all(|y| g.coind(y.0)), x.n > 20000))
        });
        if let Some((yes, many)) = again {
            if many {
                GOALS.with_borrow_mut(|x| x.n = 0);
                g.too_deep(tr, args);
            }
            return (
                Sel {
                    tr,
                    args,
                    im: if yes { ProofBits::ITSELF } else { ProofBits::NONE },
                    iargs: t::UNIT,
                },
                false,
            );
        }
        let out = Out;
        let r = f();
        drop(out);
        (
            r,
            GOALS.with_borrow_mut(|x| {
                let last = x.low >= x.l.len();
                if last {
                    (x.low, x.n) = (usize::MAX, 0);
                }
                last
            }),
        )
    }
}

thread_local! { static AUTO: std::cell::RefCell<Vec<(TraitId, Ty)>> = const { std::cell::RefCell::new(vec![]) }; }
/// The goals about auto traits that are being evaluated in this thread, in all searches: an impl may ask for another
/// trait, whose impls ask for an auto trait again. A cycle within one search holds; one that goes through another trait
/// does not, and is an error.
struct Above;
impl Above {
    fn new(g: &G, tr: TraitId, t: Ty, first: bool) -> Above {
        let l = AUTO.with(|l| {
            let mut l = l.borrow_mut();
            let r = (l.len(), first && l.contains(&(tr, t)));
            l.push((tr, t));
            r
        });
        let up = Above; // before `fail`, which may unwind
                        // The type may be too long to print.
        if l.1 || l.0 > g.limits().min(1000) as usize && Above::deep(g) {
            fail(0, format!("overflow evaluating the requirement `_: {}`", g.name(g.traits[tr].name)));
        }
        up
    }
    /// What an async block holds, and what is behind an opaque type, does not count as a step.
    #[cold]
    fn deep(g: &G) -> bool {
        AUTO.with(|l| {
            let l = l.borrow();
            l.len() > 1000
                || l.iter()
                    .filter(|x| {
                        mods(x.1) != 0
                            || g.coro(x.1).is_none() && !matches!(g.itself(x.1), Some(Tk::Proj(it, _)) if g.opaque(it))
                    })
                    .count()
                    > g.limits() as usize
        })
    }
}
impl Drop for Above {
    fn drop(&mut self) {
        AUTO.with(|l| {
            l.borrow_mut().pop();
        });
    }
}

impl G {
    /// Is concrete type `t` an instance of `p`? Binds the parameters of `p` in `b`. The parameters in `rlx` may be a
    /// type without a size.
    pub fn matr(&self, p: Ty, t: Ty, b: &mut [Ty], rlx: u64) -> bool {
        if !self.hasv(p) {
            return p == t;
        }
        if mods(p) != 0 {
            if mods(t) == 0 {
                return false;
            }
            let ((kp, ip), (kt, it)) = (self.deref(p), self.deref(t));
            return kp == kt && self.matr(ip, it, b, rlx);
        }
        if let Some(Tk::Param(i)) = self.itself(p) {
            let x = &mut b[i as usize];
            if *x == Ty::NONE {
                *x = t;
            }
            return *x == t && !(mods(t) == 0 && (i > 63 || rlx >> i & 1 == 0) && self.lacking(t));
        }
        if let Some(Tk::Proj(..)) = self.itself(p) {
            return true;
        } // compared when all parameters are bound
        if mods(t) != 0 {
            return false;
        }
        let mut list = |a: List, c: List| {
            a.len() == c.len() && self.list(a).iter().zip(self.list(c)).all(|(x, y)| self.matr(*x, *y, b, rlx))
        };
        match (self.tys[p], self.tys[t]) {
            (Tk::Array(e, n), Tk::Array(f, m)) => {
                n.ty().map_or(n == m, |n| self.matr(n, self.len_ty(m), b, rlx)) && self.matr(e, f, b, rlx)
            }
            (Tk::Slice(e), Tk::Slice(f)) => self.matr(e, f, b, rlx),
            (Tk::FnPtr(e, x), Tk::FnPtr(f, y)) => x == y && self.matr(e, f, b, rlx),
            (Tk::Dyn(x, e, m), Tk::Dyn(y, f, n)) => x == y && m == n && self.matr(e, f, b, rlx),
            (Tk::App(d, a), Tk::App(e, c)) => d == e && list(a, c),
            (Tk::Tuple(a), Tk::Tuple(c)) => list(a, c),
            _ => false,
        }
    }
    /// Does concrete type `t` have builtin trait `tr`?
    pub fn builtin(&self, tr: TraitId, t: Ty) -> bool {
        if mods(t) != 0 {
            return self.deref(t).0 != MUTREF;
        }
        debug_assert!(tr == COPY || tr == CLONE);
        let nature = self.nature(t);
        if let Some(has) = nature.has_builtin(tr) {
            return has;
        }
        let list = |a: List| {
            let (mut c, mut l) = (true, true);
            for x in self.list(a) {
                c &= self.builtin(COPY, *x);
                l &= self.builtin(CLONE, *x);
            }
            c as u8 | (l as u8) << 1
        };
        let r = match self.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a].derive >> HAND != 0 => {
                self.holds(COPY.into(), t, 0) as u8 | (self.holds(CLONE.into(), t, 0) as u8) << 1
            }
            Tk::Struct(a) | Tk::Enum(a) => self.adts[a].derive,
            // Of something packed, copies of the fields are cloned.
            Tk::App(d, a) => {
                let l = list(a);
                let x = &self.adts[d];
                let r = x.derive & if x.repr & attr::PACKED != 0 { (l & 1) * 3 } else { l };
                if x.asks.len() == 0 || r & 3 == 0 {
                    r
                } else {
                    let lacks = |tr: TraitId| r >> tr.bits() & 1 != 0 && !self.asked_held(tr, t, &[], 0);
                    r & !(lacks(COPY) as u8 | (lacks(CLONE) as u8) << 1)
                }
            }
            Tk::Tuple(a) => list(a),
            Tk::Closure(..) if self.coro(t).is_some() => 0,
            Tk::Closure(c, a) => {
                let c = &self.clos[c];
                let a = self.tuple_of(a);
                let l: Vec<Ty> = self.list(c.caps.peek()).iter().map(|t| self.subst(*t, a)).collect();
                if l.iter().any(|t| self.hasp(*t)) {
                    return false;
                }
                self.builtin(COPY, self.intern_tuple(&l)) as u8
                    | (self.builtin(CLONE, self.intern_tuple(&l)) as u8) << 1
            }
            Tk::FnDef(..) | Tk::FnPtr(_, _) | Tk::Val(..) => 3,
            Tk::Proj(..) => self.by_opaque(COPY.into(), t) as u8 | (self.by_opaque(CLONE.into(), t) as u8) << 1,
            Tk::Array(e, _) => self.builtin(COPY, e) as u8 | (self.builtin(CLONE, e) as u8) << 1,
            _ => {
                if t == t::STR || !t.is_prim() {
                    0
                } else {
                    3
                }
            }
        };
        self.set_nature(t, nature.and(Nature::asked(r))); // racing workers write the same
        r >> tr.bits() & 1 != 0
    }
    /// Does an impl say if `t` has `Copy` or `Clone`?
    pub fn by_hand(&self, tr: TraitId, t: Ty) -> bool {
        self.adt(t).is_some_and(|a| {
            a.derive >> (HAND + tr.bits()) & 1 != 0 && (a.derive >> tr.bits() & 1 == 0 || self.odd_arg(t))
        })
    }
    /// Has `t` an argument without a size? `derive` says nothing of such a type, so an impl may.
    #[cold]
    pub fn odd_arg(&self, t: Ty) -> bool {
        let Some(Tk::App(_, a)) = self.itself(t) else {
            return false;
        };
        self.list(a)
            .iter()
            .any(|x| *x == t::STR || mods(*x) == 0 && matches!(self.itself(*x), Some(Tk::Slice(_) | Tk::Dyn(..))))
    }
    /// Does concrete type `t`, a struct or enum, have `tr` by `derive`?
    fn derived(&self, tr: TraitId, t: Ty) -> bool {
        self.adt(t).unwrap().derive >> tr.bits() & 1 != 0
            && if let Some(Tk::App(_, a)) = self.itself(t) {
                self.list(a).iter().all(|x| self.builtin(tr, *x)) && self.asked_held(tr, t, &[], 0)
            } else {
                true
            }
    }
    /// `find()`, the answer to `goal` under `env`, or what it was before. What needs itself does not hold. `depth`: how
    /// many others this is for, as `find` counts them.
    pub fn asked_once(&self, goal: Goal, env: &[Bound], depth: u32, find: impl FnOnce() -> Option<Ty>) -> Option<Ty> {
        let under = (env.as_ptr() as usize, env.len(), shown());
        /// Another question, asked in the middle of one: that goes on behind it.
        struct Around(Option<Asked>);
        impl Drop for Around {
            fn drop(&mut self) {
                if let Some(old) = self.0.take() {
                    let new = ASKED.replace(old);
                    ASKED.with_borrow_mut(|x| x.is_cut |= new.is_cut);
                }
            }
        }
        let is_other = ASKED.with_borrow(|x| !x.goals.is_empty() && x.under != under);
        let _around = Around(is_other.then(|| ASKED.take()));
        let known = ASKED.with_borrow_mut(|x| {
            if x.goals.is_empty() {
                (x.under, x.first, x.is_cut) = (under, usize::MAX, false);
                x.known.clear();
            } else if let Some(known) = x.known.get(&goal).filter(|known| known.1 <= depth) {
                return Some(known.0);
            } else if let Some(at) = x.goals.iter().position(|y| *y == goal) {
                x.first = x.first.min(at);
                return Some(None);
            }
            x.goals.push(goal);
            None
        });
        if let Some(known) = known {
            return known;
        }
        /// Also after an error.
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                ASKED.with_borrow_mut(|x| x.goals.pop());
            }
        }
        let done = Done;
        let answer = find();
        drop(done);
        ASKED.with_borrow_mut(|x| {
            let depends = x.first < x.goals.len();
            if !depends {
                x.first = usize::MAX;
            }
            if !depends || answer.is_some() {
                x.known.insert(goal, (answer, if x.is_cut { depth } else { 0 }));
            }
        });
        answer
    }
    /// A goal is given up because it is too deep.
    #[cold]
    pub fn cut_short(&self) {
        ASKED.with_borrow_mut(|x| x.is_cut = true);
    }
    /// Does `args: tr` follow from `env`, also with parameters in the types? Says no when that takes inference.
    pub fn follows(&self, tr: Asks, args: Ty, env: &[Bound], depth: u32) -> bool {
        let args = if self.hasj(args) { self.told(args, env) } else { args };
        if env.iter().any(|b| (b.tr, b.args) == (tr, args)) {
            return true;
        }
        // Of a closure that is still being read `env` tells.
        if !self.hasp(args) && !((tr == COPY || tr == CLONE) && self.unread(args)) {
            return self.holds(tr, args, depth);
        }
        if !tr.is_trait() {
            let ((a, t), it) = (self.pair(args), tr.expect_item());
            // Both sides may name others: `B: Future<Output = A::Output>`.
            if self.hasj(args) {
                let l = self.led_in(args, env, depth);
                if l != args {
                    return self.follows(tr, l, env, depth + 1);
                }
            }
            return !t.is_local()
                && (self
                    .output_of(it, a, env)
                    .is_some_and(|x| x == t || self.leads_to(x, t, env, depth))
                    || self
                        .type_by_impl(it, a, env, depth + 1)
                        .is_some_and(|x| x == t || self.led_in(x, env, depth) == t));
        }
        if is_fn_trait(tr) {
            let (f, l) = self.pair(self.led_in(args, env, depth));
            return self.called_with(f, l).is_some_and(|x| x.0 >= fn_rank(tr));
        }
        if self.hasc(args) && !self.unread(args) && self.flows(tr.expect_trait(), args).is_some() {
            return true;
        }
        if is_fn_trait(tr) {
            return false;
        }
        if depth > 32 {
            self.cut_short();
            return false;
        }
        if self.is_auto(tr) {
            let n = LEFT.with_borrow(|l| l.len());
            return self.auto(tr.expect_trait(), args, env, &|_| None, &mut vec![]) == Answer::Yes
                && n == LEFT.with_borrow(|l| l.len());
        }
        self.asked_once(Goal::Holds(tr.expect_trait(), args), env, depth, || {
            self.follows_by_impl(tr.expect_trait(), args, env, depth).then_some(args)
        })
        .is_some()
    }
    /// Does `t` have `TrivialClone` by what it is? Its `clone` is a copy then, and core makes use of that: a `Vec` of
    /// them is copied as a whole. `part`: the same for a part of it. For all other types there are impls in core.
    pub fn trivially_cloned(&self, t: Ty, part: &dyn Fn(Ty) -> bool) -> bool {
        if mods(t) != 0 {
            return false;
        }
        match self.tys[t] {
            Tk::FnDef(..) | Tk::FnPtr(_, _) => true,
            Tk::Tuple(l) => self.list(l).iter().all(|t| part(*t)),
            Tk::Closure(c, a) if self.coro(t).is_none() && !self.unread(t) => {
                let (c, a) = (&self.clos[c], self.tuple_of(a));
                let captured = self.list(c.caps.peek());
                captured.iter().all(|t| part(self.subst(*t, a)))
            }
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => self.derives_a_copy(a),
            _ => t == t::UNIT,
        }
    }
    /// `#[derive(Clone, Copy)]` on a type whose parameters are lifetimes and constants, if it has any: `clone` is
    /// written as a copy, and `TrivialClone` with it.
    pub fn derives_a_copy(&self, a: AdtId) -> bool {
        let both = 1 << COPY.bits() | 1 << CLONE.bits();
        let a = &self.adts[a];
        let takes_types = || {
            let mut types = 0;
            self.generics(a.gt, |_, q| types += (self.tok(q - 1) != crate::lex::kw(crate::lex::s::CONST)) as u32);
            types != 0
        };
        a.derive & (both | both << HAND) == both && (a.np == 0 || !takes_types())
    }
    /// The last part of `follows`: what associated types say, `derive`, and the impls.
    fn follows_by_impl(&self, tr: TraitId, args: Ty, env: &[Bound], depth: u32) -> bool {
        if let (0, Tk::Proj(it, whole)) = (mods(args), self.kind(args)) {
            if self.item_says(it, whole, tr, args) {
                return true;
            }
            if let Some(t) = self.type_by_impl(it, whole, env, depth + 1) {
                return self.follows(tr.into(), t, env, depth + 1);
            }
        }
        if tr <= CLONE && !self.by_hand(tr, args) {
            let all = |a: List| self.list(a).iter().all(|x| self.follows(tr.into(), *x, env, depth + 1));
            if mods(args) != 0 {
                return self.deref(args).0 != MUTREF;
            }
            return match self.tys[args] {
                Tk::App(d, a) => {
                    let x = &self.adts[d];
                    x.derive >> tr.bits() & 1 != 0
                        && all(a)
                        && (x.asks.len() == 0 || self.asked_held(tr, args, env, depth))
                }
                Tk::Tuple(a) => all(a),
                Tk::Array(e, _) => self.follows(tr.into(), e, env, depth + 1),
                Tk::FnDef(..) | Tk::FnPtr(_, _) => true,
                // As what it captures; a coroutine never.
                Tk::Closure(c, a) if self.coro(args).is_none() && !self.unread(args) => {
                    let c = &self.clos[c];
                    let a = self.tuple_of(a);
                    self.list(c.caps.peek())
                        .iter()
                        .all(|x| self.follows(tr.into(), self.subst(*x, a), env, depth + 1))
                }
                _ => false,
            };
        }
        // An impl fits what an associated type in it is, as in `F: FnOnce1<Fut::Output>`.
        if self.hasj(args) {
            let l = self.led_in(args, env, depth);
            if l != args {
                return self.follows(tr.into(), l, env, depth + 1);
            }
        }
        if self.traits[tr].is(La::TRIVIAL)
            && self.trivially_cloned(args, &|t| self.follows(tr.into(), t, env, depth + 1))
        {
            return true;
        }
        [self.head(self.trargs(tr, &args)[0]), ANY].into_iter().any(|h| {
            let mut l = self.impls_for(tr, h, || Some(self.second(tr, args)));
            while let Some((_, im)) = l.next(self) {
                let mut b = vec![Ty::NONE; im.np as usize];
                let l = self.bounds.slice(im.b0, im.nb as usize);
                if self.matr(im.args, args, &mut b, im.rlx)
                    && (!b.contains(&Ty::NONE) || self.bind_rest(l, &mut b, im.rlx, env, depth))
                    && l.iter().all(|x| self.follows(x.tr, self.subst(x.args, &b), env, depth + 1))
                {
                    return true;
                }
            }
            false
        })
    }
    #[inline]
    pub fn is_auto(&self, tr: impl Into<Asks>) -> bool {
        tr.into().as_trait().is_some_and(|tr| tr >= NBT && self.traits[tr].auto)
    }
    /// Is this trait one of those that all types implement, or all tuples, without anyone saying so? With what `La`
    /// that is.
    pub fn innate(&self, tr: TraitId) -> Option<La> {
        let l = self.traits[tr].lang;
        [La::POINTEE, La::DISCR, La::TUPLE, La::DESTRUCT, La::TRYDYN]
            .into_iter()
            .find(|x| l.is(*x))
    }
    /// Is this `FnPtr`, which exactly the fn pointers implement?
    pub fn fn_ptr_trait(&self, tr: TraitId) -> bool {
        self.traits[tr].is(La::FNPTR)
    }
    /// Does auto trait `tr` hold for `t`, given `env`? An impl for the type constructor decides; without one, it is
    /// what all that a value holds has. `caps`: captures of a closure in the body being read. `seen`: goals around this
    /// one, or found to hold. One that comes up again holds.
    pub fn auto(
        &self,
        tr: TraitId,
        t: Ty,
        env: &[Bound],
        caps: &dyn Fn(Ty) -> Option<Vec<Ty>>,
        seen: &mut Vec<(TraitId, Ty)>,
    ) -> Answer {
        // Of a `dyn` type that gives no associated type.
        if self.traits[tr].is(La::TRYDYN) {
            return if t.is_local() {
                Answer::Maybe
            } else if env.iter().any(|b| (b.tr, b.args) == (tr.into(), t))
                || self.is_dyn(t) && matches!(self.itself(t), Some(Tk::Dyn(d, _, _)) if self.shape(d).1.is_empty())
            {
                Answer::Yes
            } else {
                Answer::No
            };
        }
        if let Some(l) = self.innate(tr) {
            return if l != La::TUPLE
                || !t.is_local() && mods(t) == 0 && (t == t::UNIT || matches!(self.itself(t), Some(Tk::Tuple(..))))
                || env.iter().any(|b| (b.tr, b.args) == (tr.into(), t))
            {
                Answer::Yes
            } else {
                Answer::No
            };
        }
        if t.is_local() {
            return Answer::Maybe;
        }
        if seen.contains(&(tr, t)) || env.iter().any(|b| (b.tr, b.args) == (tr.into(), t)) {
            return Answer::Yes;
        }
        // `Sized`, which only bounds on other types than parameters say.
        if tr == self.lang_tr(La::TSIZED) {
            return Answer::sure(!(self.lacking(t) || self.open_proj(t)));
        }
        let n = seen.len();
        let up = Above::new(self, tr, t, n == 0);
        seen.push((tr, t));
        let r = self.auto1(tr, t, env, caps, seen);
        drop(up);
        // What was taken to hold on the way to a no may not.
        if r == Answer::No {
            seen.truncate(n);
        }
        r
    }
    fn auto1(
        &self,
        tr: TraitId,
        t: Ty,
        env: &[Bound],
        caps: &dyn Fn(Ty) -> Option<Vec<Ty>>,
        seen: &mut Vec<(TraitId, Ty)>,
    ) -> Answer {
        if self.fn_ptr_trait(tr) {
            return Answer::sure(matches!(self.kind(t), Tk::FnPtr(_, _) if mods(t) == 0));
        }
        let h = self.head(t);
        for h in [h, ANY] {
            let mut next = self.first_impl(tr, h);
            let any = next.is_some() && h != ANY;
            let mut r = Answer::No;
            while let Some(c) = next {
                let im = self.timpls[c];
                let mut b = vec![Ty::NONE; im.np as usize];
                let l = self.bounds.slice(im.b0, im.nb as usize);
                if !self.matr(im.args, t, &mut b, im.rlx) {
                    next = self.next_impl(c);
                    continue;
                }
                // How a closure is called is not known here before its fn has been read: nobody may ask, as the answer
                // would be kept. `Fx` does it, see `LEFT`. A bound may also ask for that by other impls, as `S: Stream`
                // of an iterator with a closure in it.
                let unread = |i: u32| b[i as usize] != Ty::NONE && self.unread(b[i as usize]);
                let asks_closure = |x: &Bound| {
                    if is_fn_trait(x.tr) || x.tr == Asks::item(OUTPUT) {
                        (0..im.np as u32).any(unread)
                    } else {
                        !self.is_auto(x.tr) && self.mentions(x.args, &unread)
                    }
                };
                if !im.neg && l.iter().any(asks_closure) {
                    LEFT.with_borrow_mut(|l| {
                        if !l.contains(&(tr, t)) {
                            l.push((tr, t));
                        }
                    });
                    r = Answer::Yes;
                } else if !b.contains(&Ty::NONE) || self.bind_rest(l, &mut b, im.rlx, env, 0) {
                    let x = if im.neg {
                        Answer::No
                    } else {
                        l.iter()
                            .map(|x| {
                                let a = self.subst(x.args, &b);
                                if self.is_auto(x.tr) {
                                    self.auto(x.tr.expect_trait(), a, env, caps, seen)
                                } else if a.is_local() {
                                    Answer::Maybe
                                } else {
                                    Answer::sure(self.follows(x.tr, a, env, 0))
                                }
                            })
                            .min()
                            .unwrap_or(Answer::Yes)
                    };
                    // One that says no is not outdone by another.
                    if im.neg {
                        return Answer::No;
                    }
                    r = r.max(x);
                }
                next = self.next_impl(c);
            }
            // For fn pointers core has one of `Unpin`, for `fn(*const T)`, and one for `*const T` with a pattern.
            if any
                && !(mods(t) == 0
                    && match self.tys[t] {
                        Tk::FnPtr(_, _) => true,
                        Tk::App(a, ..) => self.is_lang(a, La::PATTERN),
                        _ => false,
                    })
                || r != Answer::No
            {
                return r;
            }
        }
        let mut all = |l: &[Ty]| {
            let mut r = Answer::Yes;
            for x in l {
                r = r.min(self.auto(tr, *x, env, caps, seen));
                if r == Answer::No {
                    break;
                }
            }
            r
        };
        if mods(t) != 0 {
            return all(&[self.deref(t).1]);
        }
        match self.tys[t] {
            Tk::Prim if t == t::STR => all(&[self.intern(Tk::Slice(t::U8))]),
            Tk::Prim | Tk::Val(..) | Tk::FnDef(..) | Tk::FnPtr(_, _) => Answer::Yes,
            // An opaque type has those of the type it is, which is known after all bodies.
            Tk::Proj(it, a) if self.opaque(it) => {
                if shown() {
                    self.auto(tr, self.reveal(it, a), env, caps, seen)
                } else {
                    GRANTED.set(true);
                    Answer::Yes
                }
            }
            // What its trait says of it, or else what it is by an impl.
            Tk::Proj(it, whole) => {
                if self.item_says(it, whole, tr, t) {
                    return Answer::Yes;
                }
                // What bounds say that it is, or a type in it: `S: Service<R, Future = F>` with `F: Send`.
                let said = self.told_by_items(self.led_in(t, env, 0));
                if said != t {
                    return self.auto(tr, said, env, caps, seen);
                }
                if let Some(t) = self.type_by_impl(it, whole, env, 1) {
                    return self.auto(tr, t, env, caps, seen);
                }
                // What a closure of the body being read returns may tell it: see `LEFT`.
                if self.unread(whole) {
                    LEFT.with_borrow_mut(|l| {
                        if !l.contains(&(tr, t)) {
                            l.push((tr, t));
                        }
                    });
                    return Answer::Yes;
                }
                // Of one that names an opaque type, once it is known what that is.
                let own: Vec<Ty> = (0..t::params()).map(|i| Ty::param(i)).collect();
                let real = if shown() { self.subst(t, &own) } else { t };
                if real != t {
                    self.auto(tr, real, env, caps, seen)
                } else {
                    Answer::No
                }
            }
            Tk::Ptr(_) | Tk::Param(_) => Answer::No,
            Tk::Array(e, _) | Tk::Slice(e) => all(&[e]),
            Tk::Dyn(..) => Answer::sure(self.dyn_bounds(t).contains(&Bound { tr: tr.into(), args: t })),
            Tk::Tuple(a) => all(self.list(a)),
            Tk::App(d, a) if self.is_lang(d, La::PHANTOM) => all(self.list(a)),
            Tk::Closure(c, _) if tr == self.lang_tr(La::UNPIN) && self.clos[c].kind.peek().is_block() => {
                Answer::sure(matches!(self.clos[c].kind.peek(), CloKind::Gen | CloKind::Coroutine))
            }
            // The captures are a tuple in rustc: one step more.
            Tk::Closure(c, a) => {
                let _up = Above::new(self, tr, Ty::NONE, false);
                match caps(t) {
                    Some(l) => all(&l),
                    None => {
                        let c = &self.clos[c];
                        let a = self.tuple_of(a);
                        let l = |a: List| self.list(a);
                        all(&l(if c.kind.peek().is_block() {
                            c.real.peek().part(0, c.st.peek())
                        } else {
                            c.real.peek()
                        })
                        .iter()
                        .chain(l(c.inner.peek()))
                        .map(|t| self.subst(*t, a))
                        .collect::<Vec<_>>())
                    }
                }
            }
            Tk::Struct(a) if self.adts[a].repr & crate::attr::FOREIGN != 0 => Answer::No,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => match caps(t) {
                Some(l) => all(&l),
                None => all(&self.all_fields(t).iter().map(|x| x.2).collect::<Vec<_>>()),
            },
        }
    }
    /// The error where `t: tr` does not hold.
    #[cold]
    pub fn unmet(&self, site: Written, tr: TraitId, t: Ty) -> CompileError {
        self.unmet_for(site, tr, t, vec![], &[])
    }
    /// The same, where `outer` stands between that and what was asked for.
    #[cold]
    pub fn unmet_for(&self, site: Written, tr: TraitId, t: Ty, outer: Vec<Step>, env: &[Bound]) -> CompileError {
        let first = tr;
        let mut why = self.innermost(tr, t, env);
        why.steps.extend(outer);
        let borrowed = crate::unmet::borrowed_instead(self, site, &mut why, env);
        let inner = if borrowed.is_none() {
            crate::unmet::inner_value(self, site, &why)
        } else {
            None
        };
        let crate::unmet::Innermost { goal, steps, root } = why;
        // Of the same type rustc says what was asked for in the first place: `String: Pattern`, not `String: FnMut`.
        let (tr, t) = root.map_or((goal.tr, goal.args), |root| (root.tr, root.args));
        let mut l = if t.is_local() { t::UNIT } else { self.trargs(tr, &t)[0] };
        if let (0, Tk::Proj(it, a)) = (mods(l), self.kind(l)) {
            if self.opaque(it) && shown() && !self.hasp(a) && self.atys[it].hid.get().is_some() {
                l = self.reveal(it, a);
            }
        }
        let co = self.coro(l).map(|c| {
            if self.clos[c.0].kind.peek() == CloKind::Async {
                "future"
            } else {
                "coroutine"
            }
        });
        match (self.name(self.traits[tr].name), co) {
            ("Send", Some(n)) => CompileError::on(site, format!("{n} cannot be sent between threads safely")),
            ("Sync", Some(n)) => CompileError::on(site, format!("{n} cannot be shared between threads safely")),
            _ => {
                let error_for = |tr: TraitId, me: Ty, args: &Ty| {
                    let args = if args.is_local() {
                        &[]
                    } else {
                        &self.trargs(tr, args)[1..]
                    };
                    let names = self
                        .written_args(tr, me, args)
                        .iter()
                        .map(|x| self.tyname(*x))
                        .collect::<Vec<_>>();
                    self.unmet_error(site, tr, &self.tyname(me), &names)
                };
                let mut e = error_for(tr, l, &t);
                // The outermost of the types that hold one another.
                let around = steps.iter().map_while(|step| match step {
                    Step::Within(ty) => Some(*ty),
                    Step::Impl(_) => None,
                });
                let around = around.last().map(|ty| self.tyname(ty));
                if let Some(around) = around.as_ref().filter(|_| e.msg.ends_with("is not satisfied")) {
                    e.msg += &format!(" in `{around}`");
                }
                let more = e.more.get_or_insert_default();
                more.begins = inner;
                if let Some(told) = more.unmet.take() {
                    let mut unmet = told.clone();
                    if root.is_some() {
                        let of_goal = error_for(goal.tr, l, &goal.args).more.and_then(|more| more.unmet);
                        unmet = Unmet { told: Some(Box::new(told)), ..of_goal.unwrap_or(unmet) };
                    }
                    more.unmet = Some(Unmet {
                        me: Some(l),
                        asked: first,
                        within: around,
                        borrowed,
                        chain: self.notes_of_steps(l, &steps),
                        argument: inner.and(site.token()),
                        ..unmet
                    });
                }
                e
            }
        }
    }
    /// The questions in `leaks`, once opaque types are known.
    #[cold]
    pub fn leaked(&self) {
        let mut l = std::mem::take(&mut *self.leaks.lock().unwrap());
        l.sort_by_key(|x| (x.0, x.1.bits()));
        for (tk, tr, t, env) in l {
            let tr = tr.expect_trait();
            if self.auto(tr, t, &env, &|_| None, &mut vec![]) != Answer::Yes {
                self.unmet(Written::at(tk), tr, t).raise();
            }
        }
    }
    /// The same for a type without parameters, remembered.
    fn auto_held(&self, tr: TraitId, t: Ty) -> bool {
        let h = mix((tr.bits() as u64) << 32 | t.bits() as u64, 0x9E37_79B9_7F4A_7C15);
        let eq = |i: u32| {
            let x = &self.sels[i as usize];
            (x.tr, x.args) == (tr, t)
        };
        let i = self.selmap.find(h, eq).unwrap_or_else(|| {
            let was = GRANTED.replace(false);
            let held = self.auto(tr, t, &[], &|_| None, &mut vec![]) == Answer::Yes;
            if held && GRANTED.get() {
                self.leaks.lock().unwrap().push((0, tr.into(), t, vec![]));
            }
            GRANTED.set(was);
            // That is all that is asked of it, not by which impl.
            let im = if held { ProofBits::ITSELF } else { ProofBits::NONE };
            self.selmap
                .add(h, eq, || self.sels.push(Sel { tr, args: t, im, iargs: t::UNIT }))
        });
        self.sels[i as usize].im.is_some()
    }
    /// Is `args: tr` true for concrete types?
    pub fn holds(&self, tr: Asks, args: Ty, depth: u32) -> bool {
        if self.is_auto(tr) {
            self.auto_held(tr.expect_trait(), args)
        } else if !tr.is_trait() {
            let (a, t) = self.pair(args);
            self.try_proj(tr.expect_item(), a) == Some(t)
        } else if (tr == COPY || tr == CLONE) && !self.by_hand(tr.expect_trait(), args) {
            if self.adt(args).is_some_and(|a| a.derive >> HAND != 0) {
                self.derived(tr.expect_trait(), args)
            } else {
                self.builtin(tr.expect_trait(), args)
            }
        } else if is_fn_trait(tr) {
            let (f, a) = self.pair(args);
            match self.callable(f) {
                Some((k, p, _)) => k >= fn_rank(tr) && p == a,
                None => self.sel(tr.expect_trait(), args, depth).im.is_some() || self.by_opaque(tr, args),
            }
        } else if self.called_async(tr.expect_trait(), args).is_some() {
            true
        } else {
            self.sel(tr.expect_trait(), args, depth).im.is_some() || self.by_opaque(tr, args)
        }
    }
    /// Do the bounds of the opaque type that `args` is about say `args: tr`?
    #[cold]
    #[inline(never)]
    fn by_opaque(&self, tr: Asks, args: Ty) -> bool {
        let l = self.trargs(tr.expect_trait(), &args)[0];
        let Tk::Proj(it, a) = self.kind(l) else {
            return false;
        };
        if mods(l) != 0 || !self.opaque(it) {
            return false;
        }
        let (x, a) = (&self.atys[it], self.tuple_of(a));
        let mut l: Vec<Bound> = self
            .bounds
            .slice(x.b0, x.nb as usize)
            .iter()
            .map(|b| Bound { tr: b.tr, args: self.subst(b.args, a) })
            .collect();
        let mut i = 0;
        while i < l.len() {
            let b = l[i];
            i += 1;
            if (b.tr, b.args) == (tr, args) {
                return true;
            }
            if !b.tr.is_trait() {
                continue;
            }
            let t = &self.traits[b.tr.expect_trait()];
            for s in self.bounds.slice(t.b0, t.na as usize) {
                let s = Bound { tr: s.tr, args: self.subst(s.args, self.trargs(b.tr.expect_trait(), &b.args)) };
                if !l.contains(&s) {
                    l.push(s);
                }
            }
        }
        false
    }
    /// The fns of this crate.
    pub fn own_fns(&self) -> impl DoubleEndedIterator<Item = FnId> + ExactSizeIterator + Clone + use<> {
        (self.base.fns.row()..self.fns.len()).map(FnId::new)
    }
    /// The type aliases of this crate.
    pub fn own_aliases(&self) -> impl DoubleEndedIterator<Item = AliasId> + ExactSizeIterator + Clone + use<> {
        (self.base.aliases.row()..self.aliases.len()).map(AliasId::new)
    }
    /// The impls of traits of this crate.
    pub fn own_timpls(&self) -> impl DoubleEndedIterator<Item = TImplId> + ExactSizeIterator + Clone + use<> {
        (self.base.timpls.row()..self.timpls.len()).map(TImplId::new)
    }
    /// The closures of this crate that there are by now.
    pub fn own_clos(&self) -> impl DoubleEndedIterator<Item = CloId> + ExactSizeIterator + Clone + use<> {
        (self.base.clos.row()..self.clos.len()).map(CloId::new)
    }
    /// The associated types and `impl Trait`s of this crate that there are by now.
    pub fn own_atys(&self) -> impl DoubleEndedIterator<Item = ATyId> + ExactSizeIterator + Clone + use<> {
        (self.base.atys.row()..self.atys.len()).map(ATyId::new)
    }
    /// The structs, enums and unions of this crate.
    pub fn own_adts(&self) -> impl DoubleEndedIterator<Item = AdtId> + ExactSizeIterator + Clone + use<> {
        (self.base.adts.row()..self.adts.len()).map(AdtId::new)
    }
    /// The struct or enum that is `l`, where the core is known to have it.
    #[inline]
    pub fn lang_adt(&self, l: La) -> AdtId {
        AdtId::at(self.lang[l as usize].peek())
    }
    /// Is `a` the struct or enum `l`?
    #[inline(always)]
    pub fn is_lang(&self, a: AdtId, l: La) -> bool {
        a.bits() == self.lang[l as usize].peek()
    }
    /// The constants of this crate.
    pub fn own_consts(&self) -> impl DoubleEndedIterator<Item = ConstId> + ExactSizeIterator + Clone + use<> {
        (self.base.consts.row()..self.consts.len()).map(ConstId::new)
    }
    /// The traits of this crate.
    pub fn own_traits(&self) -> impl DoubleEndedIterator<Item = TraitId> + ExactSizeIterator + Clone + use<> {
        (self.base.traits.row()..self.traits.len()).map(TraitId::new)
    }
    /// The trait that is `l`, if the core has it.
    #[inline]
    pub fn lang_trait(&self, l: La) -> Option<TraitId> {
        let row = self.lang[l as usize].peek();
        (row != 0).then(|| TraitId::at(row))
    }
    /// The same where it does not matter: `COPY` if there is none.
    #[inline]
    pub fn lang_tr(&self, l: La) -> TraitId {
        TraitId::at(self.lang[l as usize].peek())
    }
    /// The impl that proves `args: tr` for concrete types, if any.
    pub fn select(&self, tr: TraitId, args: Ty, depth: u32) -> Option<Chosen> {
        let s = self.sel(tr, args, depth);
        let Proof::Impl(im) = s.im.get() else { return None };
        Some(Chosen { im, iargs: self.known(s.iargs), args })
    }
    #[inline]
    fn sel(&self, tr: TraitId, args: Ty, depth: u32) -> Sel {
        let h = mix((tr.bits() as u64) << 32 | args.bits() as u64, 0x9E37_79B9_7F4A_7C15);
        let eq = |i: u32| {
            let x = &self.sels[i as usize];
            (x.tr, x.args) == (tr, args)
        };
        // The table is for what holds without knowing what is behind opaque types.
        let reveals = self.reveals.load(std::sync::atomic::Ordering::Relaxed) && shown();
        if let Some(i) = self.selmap.find(h, eq).filter(|_| !reveals) {
            return self.sels[i as usize];
        }
        let (s, last) = Goals::with(self, tr, args, || self.find_impl(tr, args, depth));
        // Nor is it the last word that there is no impl for a closure, see `no_proj`.
        if last && !reveals && (s.im.is_some() || shown() || !self.hasc(args)) {
            self.selmap.add(h, eq, || self.sels.push(s));
        }
        s
    }
    /// Some impls have become known: asks again for which there was none, of what was asked from number `from` on. Only
    /// one thread runs.
    #[cold]
    pub fn select_again(&self, from: usize) {
        loop {
            let mut new = false;
            for i in from..self.sels.len() {
                let x = self.sels[i];
                if x.im.is_some() {
                    continue;
                }
                let (s, _) = Goals::with(self, x.tr, x.args, || self.find_impl(x.tr, x.args, 0));
                if s.im.is_some() {
                    *self.sels.at(i) = s;
                    new = true;
                }
            }
            if !new {
                return;
            }
        }
    }
    /// The arguments with which impl `im` is one for `args`.
    #[inline]
    pub fn fit(&self, im: &TImpl, args: Ty, depth: u32) -> Option<Vec<Ty>> {
        let mut b = vec![Ty::NONE; im.np as usize];
        // An associated type, also one in the header, is there only if the other bounds hold.
        let holds = |b: &[Ty], assoc: bool| {
            self.bounds
                .slice(im.b0, im.nb as usize)
                .iter()
                .filter(|x| self.hasj(x.args) == assoc)
                .all(|x| self.holds(x.tr, self.subst(x.args, b), depth + 1))
        };
        (self.matr(im.args, args, &mut b, im.rlx)
            && (!b.contains(&Ty::NONE)
                || self.bind_rest(self.bounds.slice(im.b0, im.nb as usize), &mut b, im.rlx, &[], depth))
            && (!self.hasj(im.args)
                || holds(&b, false)
                    && (!self.projects(im.args, 1) || holds(&b, true))
                    && self.subst(im.args, &b) == args)
            && holds(&b, false)
            && holds(&b, true))
        .then_some(b)
    }
    /// Does impl `c` specialize impl `p`?
    #[cold]
    pub fn descends(&self, mut c: TImplId, p: TImplId) -> bool {
        // A constant in a type may ask before `inherit` has looked at the impls.
        let fits = |a: TImplId, b: TImplId| {
            let (a, b) = (&self.timpls[a], &self.timpls[b]);
            self.matr(b.args, a.args, &mut vec![Ty::NONE; b.np as usize], b.rlx)
        };
        if self.feat(Feature::MinSpecialization)
            && self.timpls[c].par.get().is_none()
            && self.timpls[p].par.get().is_none()
            && fits(c, p)
            && !fits(p, c)
        {
            return true;
        }
        loop {
            let Some(up) = self.timpls[c].par.get() else {
                return false;
            };
            if up == p {
                return true;
            }
            c = up;
        }
    }
    /// What the impl selected by `s` has or inherits for item `k` of the trait, perhaps `NONE`, and the
    /// arguments of the impl that it is in.
    #[inline]
    pub fn slot(&self, s: &Chosen, k: u32) -> (ImplItem, Ty) {
        let im = &self.timpls[s.im];
        let v = self.iitems[(im.items + k) as usize];
        match im.par.get() {
            Some(p) if v.is_none() => self.inherited(p, s, k),
            _ => (v, s.iargs),
        }
    }
    #[cold]
    #[inline(never)]
    fn inherited(&self, p: TImplId, s: &Chosen, k: u32) -> (ImplItem, Ty) {
        let (p, v) = self.climb(p, k);
        if v.is_none() {
            return (ImplItem::NONE, s.iargs);
        }
        let b = self.fit(&self.timpls[p], s.args, 0).unwrap();
        (v, self.known(self.intern_tuple(&b)))
    }
    /// The first impl with item `k` from impl `p` upwards, and the item, if there is one.
    pub fn climb(&self, mut p: TImplId, k: u32) -> (TImplId, ImplItem) {
        loop {
            let im = &self.timpls[p];
            let v = self.iitems[(im.items + k) as usize];
            match im.par.get() {
                Some(up) if v.is_none() => p = up,
                _ => return (p, v),
            }
        }
    }
    /// Is item `k` of an impl `default`?
    pub fn is_default(&self, im: &TImpl, k: u32) -> bool {
        im.part
            || im.dfl && {
                let t = &self.traits[im.tr];
                self.iitems[(im.items + t.nf + t.nc + t.nt + k) as usize].is_some()
            }
    }
    /// Is this thread in the middle of a search for the impl for `args: tr`?
    #[cold]
    pub fn is_sought(&self, tr: TraitId, args: Ty) -> bool {
        GOALS.with_borrow(|x| x.l.contains(&(tr, args)))
    }
    /// A wrong object type may be why.
    #[cold]
    pub fn too_deep(&self, tr: TraitId, args: Ty) -> ! {
        self.check_dyns();
        fail(0, format!("overflow evaluating the requirement `{}`", self.brname(tr.into(), args)))
    }
    #[inline(never)]
    fn find_impl(&self, tr: TraitId, args: Ty, depth: u32) -> Sel {
        if self.flows(tr, args).is_some() {
            return Sel { tr, args, im: ProofBits::ITSELF, iargs: Ty::NONE };
        }
        if depth > self.deep() {
            self.too_deep(tr, args);
        }
        let h = self.head(self.trargs(tr, &args)[0]);
        let mut r = Sel { tr, args, im: ProofBits::NONE, iargs: t::UNIT };
        if self.virt(tr, args) && self.dyn_types(tr, args, depth)
            || self.traits[tr].is(La::UNSIZE) && self.unsizes(args)
            || self.traits[tr].is(La::TRANSMUTE) && self.transmutes(args)
            || self.traits[tr].is(La::STRUCTEQ) && mods(args) == 0 && self.adt(args).is_some_and(|a| a.der & 1 != 0)
            || self.traits[tr].is(La::TRIVIAL) && self.trivially_cloned(args, &|t| self.holds(tr.into(), t, depth + 1))
        {
            r.im = ProofBits::ITSELF;
            return r;
        }
        for h in [h, ANY] {
            let mut l = self.impls_for(tr, h, || Some(self.second(tr, args)));
            while let Some((c, im)) = l.next(self) {
                if let Some(b) = self.fit(&im, args, depth) {
                    // Of several the one that specializes the others.
                    if let Proof::Impl(old) = r.im.get() {
                        if !self.traits[tr].may_overlap() && !self.descends(c, old) && !self.descends(old, c) {
                            if self.leaks(&im, args, depth) {
                                continue;
                            }
                            if !self.leaks(&self.timpls[old], args, depth) {
                                self.two_impls(c, old, tr, args);
                            }
                        } else if !self.descends(c, old) {
                            continue;
                        }
                    }
                    (r.im, r.iargs) = (ProofBits::by(c), self.intern_tuple(&b));
                }
            }
        }
        r
    }
    /// Fails because impls `c` and `d` both fit. Those for the same are an error of the later one.
    #[cold]
    fn two_impls(&self, c: TImplId, d: TImplId, tr: TraitId, args: Ty) -> ! {
        let (a, b) = (&self.timpls[c.min(d)], &self.timpls[c.max(d)]);
        if a.args == b.args && a.nb == 0 && b.nb == 0 && c.min(d) >= self.base.timpls {
            crate::overlaps::conflicting(self, a, b.tok, crate::overlaps::conflict_text(self, a, b)).raise();
        }
        fail(b.tok, format!("multiple impls satisfy `{}`", self.brname(tr.into(), args)))
    }
    pub fn coind(&self, tr: impl Into<Asks>) -> bool {
        tr.into().as_trait().is_some_and(|tr| self.traits[tr].is_coinductive())
    }
    pub fn brname(&self, tr: Asks, args: Ty) -> String {
        if !tr.is_trait() {
            let (a, t) = self.pair(args);
            return format!("{} == {}", self.tyname(self.intern(Tk::Proj(tr.expect_item(), a))), self.tyname(t));
        }
        let l = if args.is_local() {
            &[]
        } else {
            self.trargs(tr.expect_trait(), &args)
        };
        let n = self.name(self.traits[tr.expect_trait()].name);
        match l {
            [] => n.into(),
            [s] => format!("{}: {n}", self.tyname(*s)),
            [s, r @ ..] => format!(
                "{}: {n}<{}>",
                self.tyname(*s),
                r.iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", ")
            ),
        }
    }
    /// Is `t` the type `s`, or that of its last field, or the last field of that and so on?
    #[cold]
    pub fn ends_in(&self, mut s: Ty, t: Ty) -> bool {
        // A struct has a size only if its last field has one.
        while s != t {
            if s.is_local() || s.is_prim() || mods(s) != 0 {
                return false;
            }
            s = self.tail_type(s);
        }
        true
    }
    /// Does fn `f` say `PointeeSized` of a type parameter? `?Sized` asks for something whose size a pointer tells.
    #[cold]
    pub fn any_pointee(&self, f: &Func) -> bool {
        let said = |mut q: u32, end: u32| {
            while q < end && !(end == u32::MAX && matches!(self.tok(q).kind(), k::LC | k::SEMI | k::EOF)) {
                if self.tok(q) == tok(k::IDENT, crate::lex::s::POINTEE_SIZED) {
                    return true;
                }
                q += 1;
            }
            false
        };
        let of = f.of_trait().map_or(0, |t| self.traits[t].tok);
        [f.igt, f.gt].iter().any(|q| {
            *q != 0 && {
                let q = q & !GC;
                said(q, self.skip_angles(q))
            }
        }) || f.sig != 0 && said(f.sig + self.tok(f.sig).payload() + 1, u32::MAX)
            || of != 0 && said(of, u32::MAX)
    }
    /// Does one of these bounds say that `t` is `Sized`?
    #[cold]
    pub fn asks_size(&self, t: Ty, l: &[Bound]) -> bool {
        l.iter().any(|b| {
            b.tr.is_trait()
                && self.ends_in(self.bself(b), t)
                && (b.tr == self.lang_tr(La::TSIZED) || self.self_sized(b.tr.expect_trait()))
        })
    }
    /// Must what implements `tr` be `Sized`?
    pub fn self_sized(&self, tr: TraitId) -> bool {
        let t = &self.traits[tr];
        tr <= CLONE
            || t.sized
            || self
                .bounds
                .slice(t.b0, t.ns as usize)
                .iter()
                .any(|b| b.tr.is_trait() && self.self_sized(b.tr.expect_trait()))
    }
    /// Does type `t`, in a trait, hold `Self` by value, or is it `Self` if `top`?
    pub fn holds_self(&self, t: Ty, top: bool) -> bool {
        if t == Ty::NONE || t.is_local() || !self.hasp(t) {
            return false;
        }
        if t.base() == t::PARAM0 {
            return top && mods(t) == 0;
        }
        match self.kind(t) {
            Tk::Array(e, _) | Tk::Slice(e) => self.holds_self(e, true),
            Tk::Ptr(e) => self.holds_self(e, false),
            Tk::App(d, a) => (0..a.len()).any(|i| {
                let x = self.list(a)[i as usize];
                self.holds_self(x, false) || self.holds_self(x, true) && !crate::fx::relaxed(self, d, i)
            }),
            Tk::Tuple(a) => {
                (0..a.len()).any(|i| self.holds_self(self.list(a)[i as usize], i + 1 != a.len() || top && mods(t) == 0))
            }
            Tk::Dyn(_, args, _) | Tk::FnPtr(args, _) => {
                self.tuple_of(args).iter().any(|arg| self.holds_self(*arg, false))
            }
            _ => false,
        }
    }
    /// What a call of trait fn `f` with concrete arguments (a tuple type) calls.
    pub fn resolve(&self, f: FnId, args: Ty, depth: u32) -> CodeRef {
        let (m, l) = self.resolved(f, args);
        if l == Ty::NONE {
            self.plain_fn(m.expect_fn().into())
        } else {
            self.instance_code(m, l, depth)
        }
    }
    /// The definition that trait fn `f` applied to `args` means, and its arguments, `NONE` if it has none.
    pub fn resolved(&self, f: FnId, args: Ty) -> (CallableBits, Ty) {
        let Some(Tk::Tuple(a)) = self.itself(args) else {
            unreachable!()
        };
        let l = self.list(a);
        let tr = self.fns[f].home.expect_trait();
        let t = self.traits[tr];
        let f = if f == FCLONE { t.f0 } else { f };
        let (own, rest) = l.split_at(t.np as usize);
        let ta = if t.np == 1 { own[0] } else { self.intern_tuple(own) };
        if let Some((c, a)) = self.flows(tr, ta) {
            return if f == t.f0 {
                (CallableBits::closure(c), a)
            } else {
                (f.into(), args)
            };
        }
        if tr == CLONE && !self.by_hand(CLONE, ta) {
            return if f == t.f0 {
                (FCLONE.into(), ta)
            } else {
                (f.into(), args)
            };
        }
        if t.auto && self.fn_ptr_trait(tr) && self.holds(tr.into(), ta, 0) {
            let f0 = &self.fns[f];
            return if f0.has_body() {
                (f.into(), args)
            } else {
                (FADDR.into(), f0.ret)
            };
        }
        if is_fn_trait(tr) && self.callable(l[0]).is_some() {
            return (FSPREAD.into(), self.intern_tuple(&[l[0], l[1], fn_rank(tr).tag()]));
        }
        if let Some(by) = self.async_rank(tr).filter(|_| self.called_async(tr, ta).is_some()) {
            // By reference its own coroutine is wanted, and not that of the traits `Fn`.
            return (FSPREAD.into(), self.intern_tuple(&[l[0], l[1], by.tag(), t::UNIT]));
        }
        let Some(s) = self.select(tr, ta, 0) else {
            if self.virt(tr, ta) || t.is(La::TRANSMUTE) {
                return (f.into(), args);
            }
            self.unmet(Written::NOWHERE, tr, ta).raise()
        };
        let (m, iargs) = self.slot(&s, f.behind(t.f0));
        if m.is_none() {
            return (f.into(), args);
        }
        let Some(Tk::Tuple(a)) = self.itself(iargs) else {
            unreachable!()
        };
        if a.is_empty() && rest.is_empty() {
            return (FnId::of(m.def()).into(), Ty::NONE);
        }
        (
            FnId::of(m.def()).into(),
            if rest.is_empty() {
                iargs
            } else {
                self.intern_tuple(Few::new().fill(self.list(a).iter().chain(rest).copied()))
            },
        )
    }
    /// The definition, with its arguments, of const `c` applied to `args`.
    pub fn resolve_const(&self, c: ConstId, args: Ty) -> (ConstId, Ty) {
        let k = &self.consts[c];
        if k.home.as_trait().is_none() {
            return (c, args);
        }
        let tr = k.home.expect_trait();
        let Some(Tk::Tuple(a)) = self.itself(args) else {
            unreachable!()
        };
        let ta = if k.np == 1 { self.list(a)[0] } else { args };
        let Some(s) = self.select(tr, ta, 0) else {
            self.unmet(Written::NOWHERE, tr, ta).raise()
        };
        let (m, iargs) = self.slot(&s, self.iitem(c.def(), tr));
        if m.is_none() {
            (c, args)
        } else {
            (ConstId::of(m.def()), iargs)
        }
    }
    /// Does impl `im` not need item `k` of its trait, as that is `where Self: Sized` and its type has no size?
    #[cold]
    pub fn skips(&self, im: &TImpl, k: u32) -> bool {
        let t = &self.traits[im.tr];
        (if k < t.nf {
            self.fns[t.f0.nth(k)].sized
        } else if k < t.nf + t.nc {
            false
        } else {
            self.atys[t.t0.nth(k - t.nf - t.nc)].sized
        }) && self.no_size(self.trargs(im.tr, &im.args)[0])
    }

    /// Those of the crates below come first.
    pub fn impl_at(&self, i: WrittenId) -> &Impl {
        if i < self.base.impls {
            &self.lib_impls[ImplId::at(i.bits())]
        } else {
            &self.impls[ImplId::at(i.behind(self.base.impls))]
        }
    }
    pub fn items(&self, im: &Impl) -> &[(u32, Def, ModId)] {
        self.assoc.slice(im.items as usize, im.n as usize)
    }
}

impl G {
    /// Has struct, enum or union `adt` an impl of `tr` of its own, for whatever arguments?
    pub fn is_implemented(&self, tr: TraitId, adt: &Adt) -> bool {
        let is_for = |i: TImplId| {
            self.adt(self.trargs(tr, &self.timpls[i].args)[0])
                .is_some_and(|of| of.ty == adt.ty)
        };
        tr <= CLONE && adt.derive >> tr.bits() & 1 != 0 || self.impls_of(tr).into_iter().any(is_for)
    }
}

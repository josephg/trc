//! Which lifetimes of a body must outlive which. The trail says which value goes where (`K::Give`, `K::Call`); by the
//! types of both, each lifetime in the one gets a relation to that in the other. A lifetime from outside of the fn that
//! has to outlive another one, though nothing says that it does, is an error.
//!  What is not known of a lifetime is `UNKNOWN`: it has no relations, which could hide an error. So each place of
//! `Lives::lost` is an error itself.
use super::general::is_own;
use super::{calm::*, graph::*, lifetimes::*, trail::*, *};
use crate::lex::Token;
type HashMap<K, V> = std::collections::HashMap<K, V, crate::glob::Bh>;
use std::rc::Rc;

/// How a lifetime or a type may differ where a type is asked for: it may live longer, shorter, neither. 0: it does not
/// matter.
pub const CO: u8 = 1;
const CONTRA: u8 = 2;
pub(super) const INV: u8 = 3;
/// How `b` counts within something that counts as `a`.
fn within(a: u8, b: u8) -> u8 {
    match a {
        CO => b,
        CONTRA => b >> 1 | (b & 1) << 1,
        0 => 0,
        _ => {
            if b == 0 {
                0
            } else {
                INV
            }
        }
    }
}

/// Why one outlives the other: what rustc blames first comes first.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Why {
    Return,
    Cast,
    Argument,
    Assign,
    /// A type says so.
    Told,
    Predicate,
    /// The value of one way of an `if` or `match`.
    Way,
    Boring,
}
impl Why {
    /// `constraint_interest` of rustc.
    fn rank(self) -> u8 {
        match self {
            Why::Return => 0,
            Why::Cast | Why::Argument | Why::Assign | Why::Told => 2,
            Why::Predicate => 4,
            Why::Way | Why::Boring => 5,
        }
    }
}
/// What holds in the whole body, not from an event on.
pub const EVERYWHERE: u32 = u32::MAX;
/// `long` outlives `short`, from the event `ev` of the trail on. `next`: another one with the same `long`.
#[derive(Clone, Copy)]
pub struct Edge {
    pub long: u32,
    pub short: u32,
    pub ev: u32,
    pub tk: u32,
    pub(super) why: Why,
    next: u32,
}

/// A type with what stands in its slots.
#[derive(Clone)]
pub(super) struct Full {
    pub ty: Ty,
    pub l: Rc<[u32]>,
}

/// The variances of the lifetimes and of the types that an ADT has as parameters.
pub(super) type Vars = (Vec<u8>, Vec<u8>);

#[derive(Default)]
pub struct Lives {
    /// The signature of the fn itself.
    pub(super) sig: Option<Rc<Sig>>,
    /// How many there are; first those of the signature.
    pub n: u32,
    pub edges: Vec<Edge>,
    /// The last call that was looked at: its number, how many edges there were before it, and the lifetimes of the fn
    /// that are others at each call.
    pub(super) call: (usize, usize, Vec<u32>),
    /// The event that is looked at, and whether that gives the value of one way of several.
    at: u32,
    way: bool,
    first: Vec<u32>,
    /// Per place, what is in it.
    pub(super) of: Vec<Option<Option<Full>>>,
    /// Parameters and associated types that have to outlive a lifetime: which, that, where.
    pub(super) types: Vec<(Ty, u32, u32)>,
    /// Questions that found no answer: where in the program, and which line of the checker asked.
    pub lost: Vec<Lost>,
    /// The token of the event that is looked at.
    here: u32,
    /// Per lifetime the closure that the place belongs to in whose type it is; 0: the fn itself.
    pub(super) own: Vec<u32>,
    cur: u32,
    /// Those in the parameters of closures that stand for any lifetime, and which closure that is.
    any: Vec<(u32, u32)>,
    /// Per closure which of them stands for which that is any where it is asked for: the same if it is asked for again,
    /// by a method of a struct that has it.
    asked: HashMap<u32, HashMap<u32, u32>>,
    /// Per lifetime the second of these, or `NONE`.
    any_in: Vec<u32>,
    /// Is there a closure whose parameters nothing says the types of, see `trail::ALONE`?
    pub(super) alone: bool,
    /// What is hidden behind the `impl Trait` of the result: its type, and where it is given.
    hidden: Vec<(Full, u32)>,
    /// Each type that came into the body, and where: see `Maker::all_hold`.
    pub(super) entered: Vec<(Full, u32)>,
    /// The places of the made-up calls by which a fn becomes a pointer, and the parameters of closures. What their
    /// types say of themselves is for who calls to see to.
    assumed: Vec<u32>,
    /// Which items have to outlive which lifetime, see `Maker::items_outlive`; is it time to answer that?
    items_last: Vec<(Full, u32, u32, Why)>,
    at_end: bool,
    /// The lifetimes that leave a body in what it gives back without a type that says so: which body, 0 for that of the
    /// fn, and which lifetime.
    pub(super) leaving: Vec<(u32, u32)>,
    /// Bounds that do not hold for any lifetime: the type, the trait, where.
    unmet: Vec<(Ty, TraitId, u32)>,
    /// See `general.rs`. `narrow`: closures that take only certain lifetimes where any may come, as the trait and
    /// where.
    pub(super) placed: Vec<general::Placed>,
    pub(super) narrow: Vec<(Option<TraitId>, u32)>,
    /// What the types that a closure is asked to take and to give say of its lifetimes that stand for any: which
    /// outlives which.
    given: Vec<(u32, u32)>,
    /// The same of parameters and associated types.
    given_types: Vec<(Ty, u32)>,
    /// What fn items give for arguments with these lifetimes, in the call that is looked at.
    gave: Vec<(Ty, Rc<[u32]>, Vec<u32>)>,
    /// The declared result of the fn as it is known here, once it was asked for: `Result<S::Ok, S::Error>` is it at
    /// each `?`.
    result: Option<Ty>,
    /// Those that stand for several others, of which each has to outlive them: what these have to outlive is not known
    /// by them.
    vague: Vec<u32>,
    /// The call that is read is in code that cannot be reached.
    dead: bool,
    /// Lifetimes in the type of a pointer to a fn that this binds itself, though the type cannot say so: that of
    /// `<Y as Tr<'a>>::Out` in its result. Which one it is there.
    stands_for: HashMap<u32, u32>,
    /// The lifetimes of calls of closures that change what they capture.
    during: Vec<u32>,
    /// The closures around the event, and those that are done, by their types.
    open: Vec<Inner>,
    pub(super) clos: HashMap<Ty, Rc<Inner>>,
}
/// A closure. All that it captures outlives `all`, and `types` are the parameters and associated types in the types of
/// that. Its results go to the place `ret`.
#[derive(Clone)]
pub(super) struct Inner {
    pub own: u32,
    /// Its type, once it is known.
    pub ty: Ty,
    by_move: bool,
    asy: bool,
    pub all: u32,
    types: Vec<Ty>,
    pub ret: u32,
    tk: u32,
    /// Pointers made to places outside of it, where they live, and which of these places it changes.
    pub lent: Vec<(u32, u32, u32)>,
    changed: Vec<u32>,
}
/// What `Lives::reach` finds, and for which lifetimes: first that from which it goes.
#[derive(Default)]
struct Reach {
    by: Vec<u32>,
    to: Vec<u32>,
}
/// See `Lives::lost`: `of`, the types that it was about, if any.
pub struct Lost {
    tk: u32,
    by: &'static std::panic::Location<'static>,
    of: [Ty; 2],
}

impl Lives {
    /// With `n` lifetimes from outside, `'static` included.
    pub(super) fn given(n: u32) -> Self {
        let mut s = Lives { at: EVERYWHERE, ..Default::default() };
        for _ in 0..n {
            s.fresh();
        }
        s
    }
    /// A question found no answer. The place in the text of the checker that calls this says which.
    #[cold]
    #[track_caller]
    pub(super) fn lose(&mut self, of: [Ty; 2]) {
        self.lost.push(Lost { tk: self.here, by: std::panic::Location::caller(), of });
    }
    /// What one call of closure `c` takes and gives, where it takes `l` and gives `ret` in its body: what stands for
    /// any lifetime is a new one with each call, and so is all that depends on these.
    fn one_call(&mut self, c: u32, l: Vec<Option<Full>>, ret: Option<Full>) -> (Vec<Option<Full>>, Option<Full>) {
        let any: Vec<u32> = self.any.iter().filter(|x| x.1 == c).map(|x| x.0).collect();
        if any.is_empty() {
            return (l, ret);
        }
        let of_any = self.reached(any.iter().copied());
        // Each with those that it has to outlive.
        let mut new: Vec<(u32, u32, Vec<bool>)> = vec![];
        for x in l.iter().chain([&ret]).flatten().flat_map(|a| a.l.iter().copied()) {
            if x >= BOUND || x == STATIC || new.iter().any(|n| n.0 == x) {
                continue;
            }
            let to = self.reached([x].into_iter());
            if of_any[x as usize] || any.iter().any(|p| to[*p as usize]) {
                new.push((x, self.fresh(), to));
            }
        }
        for (x, y, to) in &new {
            for (_, now, _) in new.iter().filter(|n| n.0 != *x && to[n.0 as usize]) {
                self.edge(*y, *now, self.here, Why::Boring);
            }
            // What it has from elsewhere, as from what the closure captures.
            let from = self.reaching(*x);
            for z in (1..from.len()).filter(|z| from[*z] && *z as u32 != *x && !of_any[*z]) {
                self.edge(z as u32, *y, self.here, Why::Boring);
            }
        }
        let now = |mut a: Full| {
            let to = |x: &u32| new.iter().find(|n| n.0 == *x).map_or(*x, |n| n.1);
            a.l = a.l.iter().map(to).collect();
            a
        };
        (l.into_iter().map(|a| a.map(now)).collect(), ret.map(now))
    }
    /// The type `a` as a body writes it: a lifetime that is left out there is one to be found.
    pub(super) fn written(&mut self, mut a: Full) -> Full {
        if a.l.contains(&UNKNOWN) {
            a.l = a.l.iter().map(|x| if *x == UNKNOWN { self.fresh() } else { *x }).collect();
        }
        a
    }
    /// Does each of them have to outlive the other?
    fn same(&self, x: u32, y: u32) -> bool {
        x == y || x < BOUND && y < BOUND && self.reach(x)[y as usize] != NONE && self.reach(y)[x as usize] != NONE
    }
    /// The lifetime `r` stands for any in closure `c`.
    fn make_any(&mut self, r: u32, c: u32) {
        self.any.push((r, c));
        self.any_in[r as usize] = c;
    }
    fn is_any(&self, r: u32, c: u32) -> bool {
        self.any_in.get(r as usize) == Some(&c)
    }
    pub(super) fn fresh(&mut self) -> u32 {
        self.first.push(NONE);
        self.any_in.push(NONE);
        self.own.push(self.cur);
        self.n += 1;
        self.n - 1
    }
    #[track_caller]
    pub(super) fn edge(&mut self, long: u32, short: u32, tk: u32, why: Why) {
        if long == short || long == STATIC || is_own(long) && is_own(short) {
            return;
        }
        if long >= BOUND || short >= BOUND {
            return self.lose([Ty::NONE, Ty::NONE]);
        }
        let next = std::mem::replace(&mut self.first[long as usize], self.edges.len() as u32);
        self.edges.push(Edge { long, short, ev: self.at, tk, why, next });
    }
    /// Which ones those of `from` have to outlive in the end, and these themselves.
    pub(super) fn reached(&self, from: impl Iterator<Item = u32>) -> Vec<bool> {
        let mut r = vec![false; self.n as usize];
        let mut todo: Vec<u32> = from.collect();
        while let Some(x) = todo.pop() {
            if std::mem::replace(&mut r[x as usize], true) {
                continue;
            }
            let mut e = self.first[x as usize];
            while e != NONE {
                let to = &self.edges[e as usize];
                if to.short < self.n && !r[to.short as usize] {
                    todo.push(to.short);
                }
                e = to.next;
            }
        }
        r
    }
    /// Which ones have to outlive `x` in the end, and this itself.
    fn reaching(&self, x: u32) -> Vec<bool> {
        let mut r = vec![false; self.n as usize];
        r[x as usize] = true;
        let mut more = true;
        while std::mem::take(&mut more) {
            for e in self.edges.iter().rev().filter(|e| e.short < BOUND) {
                if r[e.short as usize] && !std::mem::replace(&mut r[e.long as usize], true) {
                    more = true;
                }
            }
        }
        r
    }
    /// What `a` is known to outlive by `given`.
    fn given_to(&self, a: u32) -> Vec<u32> {
        let mut l = vec![a];
        let mut i = 0;
        while i < l.len() {
            for x in &self.given {
                if x.0 == l[i] && !l.contains(&x.1) {
                    l.push(x.1);
                }
            }
            i += 1;
        }
        l
    }
    /// A lifetime that a closure (`c`, or any if that is `NONE`) takes any of and that `a`, which reaches `by`, has to
    /// outlive, though it cannot. In a `|s: &'s Scope<'s, 'e>|` all that outlives `'e` outlives `'s`: there it is asked
    /// to outlive `'e`, so all that this has to outlive. `may`: does `a` outlive that one of the signature?
    fn any_not_given(&self, by: &[u32], a: u32, c: u32, n: u32, may: impl Fn(u32) -> bool) -> Option<u32> {
        let mut l = self
            .any
            .iter()
            .filter(|x| (c == NONE || x.1 == c) && by[x.0 as usize] != NONE)
            .peekable();
        l.peek()?;
        let mut outer: Vec<u32> = self
            .given
            .iter()
            .map(|x| x.0)
            .filter(|y| self.any_in[*y as usize] == NONE)
            .collect();
        outer.sort();
        outer.dedup();
        outer.retain(|y| {
            let asked = self.reached([*y].into_iter());
            *y == a || by[*y as usize] != NONE || (0..n).all(|z| !asked[z as usize] || may(z))
        });
        let known: Vec<u32> = outer.iter().flat_map(|y| self.given_to(*y).split_off(1)).collect();
        if known.contains(&STATIC) {
            return None;
        }
        l.find(|x| !known.contains(&x.0)).map(|x| x.0)
    }
    /// The edges on the shortest way from `a` to each one that it has to outlive, as the last edge of the way.
    pub(super) fn reach(&self, a: u32) -> Vec<u32> {
        let mut r = Reach::default();
        self.reach_in(a, &mut r);
        r.by
    }
    /// The same into `r`, of which only what the last use left is cleared.
    fn reach_in(&self, a: u32, r: &mut Reach) {
        let Reach { by, to: todo } = r;
        by.resize(self.n as usize, NONE);
        for x in todo.drain(..) {
            by[x as usize] = NONE;
        }
        todo.push(a);
        let mut i = 0;
        while i < todo.len() {
            // Those of an edge that was made first come first.
            let mut l = vec![];
            let mut e = self.first[todo[i] as usize];
            while e != NONE {
                l.push(e);
                e = self.edges[e as usize].next;
            }
            for e in l.into_iter().rev() {
                let to = self.edges[e as usize].short;
                if to != a && by[to as usize] == NONE && !self.vague.contains(&to) {
                    by[to as usize] = e;
                    todo.push(to);
                }
            }
            i += 1;
        }
    }
    /// Which edge on the way from `a` to `b` is to blame: the most telling one, and of these the last. What is returned
    /// out of a `match` is so where it stands there.
    pub(super) fn blame(&self, by: &[u32], a: u32, b: u32) -> Edge {
        let mut best = *self.blamed(by, a, b);
        let mut from = best.long;
        while best.why == Why::Return && from != a {
            let e = &self.edges[by[from as usize] as usize];
            if e.why != Why::Way {
                break;
            }
            (best.tk, from) = (e.tk, e.long);
        }
        best
    }
    fn blamed(&self, by: &[u32], a: u32, mut b: u32) -> &Edge {
        let mut best = &self.edges[by[b as usize] as usize];
        while b != a {
            let e = &self.edges[by[b as usize] as usize];
            if e.why.rank() < best.why.rank() {
                best = e;
            }
            b = e.long;
        }
        best
    }
}

impl Maker<'_, '_> {
    /// The errors about lifetimes that come from outside.
    pub fn outlives(&mut self) -> Vec<(u32, String)> {
        let Some(f) = self.fx.cur else { return vec![] };
        let Some(sig) = self.fx.known_sig(f) else {
            if self.fx.has_text(f) {
                let why = self.fx.tl.known.unread.last().map_or(String::new(), |x| format!(": {}", x.1));
                fail(self.g.fns[f].sig, format!("the lifetimes in this signature are not known{why}"));
            }
            return vec![];
        };
        let s = match self.w.lives.take() {
            Some(s) => s,
            None => self.relations(&sig),
        };
        if self.g.bck >= borrowck::SHOW {
            for e in &s.edges {
                eprintln!("  '{} : '{} {:?} at {}", e.long, e.short, e.why, self.g.written(e.tk));
            }
            eprintln!("  lost {}", s.lost.len());
        }
        let params = std::mem::take(&mut self.fx.tl.params);
        let r = self.unproven(&s, &sig, &params);
        self.fx.tl.params = params;
        r
    }
    /// All relations between the lifetimes of the body, whose signature is `sig`.
    pub(super) fn relations(&mut self, sig: &Rc<Sig>) -> Lives {
        let mut s = Lives {
            of: vec![None; self.nodes.len()],
            sig: Some(sig.clone()),
            alone: self.fx.tl.asked.iter().any(|x| x.2 == ALONE),
            ..Lives::given(sig.n)
        };
        if self.fx.cur.is_some() {
            s.here = self.g.fns[self.fx.cur.unwrap()].sig;
        }
        self.shadowed = self.shadows();
        if self.shadowed {
            for i in 0..self.nodes.len() {
                self.nodes[i].ty = self.by_impls(self.nodes[i].ty);
            }
        }
        let params = std::mem::take(&mut self.fx.tl.params);
        self.params(&mut s, sig, &params);
        self.fx.tl.params = params;
        for i in &self.fx.tl.pointed {
            let c = &self.fx.tl.calls[*i as usize];
            s.assumed.extend(self.fx.tl.args_of(c).iter().chain([&c.to]));
        }
        self.values(&mut s, sig);
        self.all_hold(&mut s, sig);
        self.items_outlive(&mut s);
        self.answered(&s);
        s
    }
    /// Have all questions found an answer? One that has not may hide an error of the program, so it is a bug of this
    /// compiler, and `check_trail` stops with it.
    pub(super) fn answered(&mut self, s: &Lives) {
        let unread = std::mem::take(&mut self.fx.tl.known.unread);
        if s.lost.is_empty() && unread.is_empty() {
            return;
        }
        let Some(x) = s.lost.first() else {
            fail(s.here, unread[0].1.clone())
        };
        fail(x.tk, format!("a lifetime is not known: {}", self.said_lost(x)));
    }
    fn said_lost(&self, x: &Lost) -> String {
        let of: Vec<String> =
            x.of.iter()
                .filter(|t| **t != Ty::NONE)
                .map(|t| format!(" `{}`", self.fx.tn(*t)))
                .collect();
        format!(
            "{}:{}{} at `{}`",
            x.by.file().rsplit('/').next().unwrap_or_default(),
            x.by.line(),
            of.join(" and"),
            self.word(x.tk)
        )
    }
    fn params(&mut self, s: &mut Lives, sig: &Sig, params: &[(u32, u32)]) {
        for &(i, n) in params {
            let (Some(p), ty) = (sig.params.get(i as usize), self.ty(n)) else {
                continue;
            };
            if ty == Ty::NONE {
                continue;
            }
            let mut l = self.said_or_looked_up(s, p, ty);
            if l.is_none() && self.names_hidden(i) {
                // `type A = impl Tr` in the fn that defines it.
                l = Some(self.new_lives(s, ty));
            }
            // `Q::Db` of a `Q: for<'f> Sub<'f>` with `trait Sub<'f>: Base<Db = Self::Of>` has any `'f`.
            if l.is_none()
                && p.tys
                    .iter()
                    .any(|t| self.g.opened(*t).n == 0 && lives_in_item(self.g, self.fx.nz(*t)))
            {
                l = Some(self.new_lives(s, ty));
            }
            if l.is_none() {
                s.lose([Ty::NONE; 2]);
            }
            s.of[n as usize] = Some(l);
        }
    }
    /// Is there an `impl Trait` in the type of parameter `i` of the fn that is read?
    fn names_hidden(&self, i: u32) -> bool {
        if self.fx.cur.is_none() {
            return false;
        }
        let fun = &self.g.fns[self.fx.cur.unwrap()];
        let mut l = vec![];
        if i < fun.params.len() as u32 {
            self.opaques_in(self.g.list(fun.params)[i as usize], &mut 0, &mut l);
        }
        !l.is_empty()
    }
    /// A type of the signature, in its own terms: what stands for a parameter has no slots.
    pub(super) fn said(&mut self, p: &Pat, mut ty: Ty) -> Option<Full> {
        // `Self::Iter<'a>` that is `()` here.
        if self.slots(ty) == 0 {
            return Some(Full { ty, l: [].into() });
        }
        if !self.stay(p, ty) {
            return self.said_of_items(p, ty);
        }
        let l: Rc<[u32]> = p.l.iter().filter(|x| matches!(slot(**x), Slot::Region(_))).copied().collect();
        // `Self::Slice` was read as what it is in this impl.
        if l.len() as u32 != self.slots(ty) && self.g.hasj(ty) {
            ty = self.fx.nz(ty);
            if l.len() as u32 != self.slots(ty) {
                return self.said_of_items(p, ty);
            }
        }
        (l.len() as u32 == self.slots(ty)).then_some(Full { ty, l })
    }
    /// Are the associated types with lifetimes in `p` still so in `ty`? What one is that is known here may have as many
    /// lifetimes, but others or in another order.
    fn stay(&self, p: &Pat, ty: Ty) -> bool {
        p.tys.iter().all(|t| self.g.opened(*t).n == 0 || type_in(self.g, ty, *t))
    }
    /// `said`, or what is found where it says nothing: of `C::Result` the bound `C: Tr<Self::Item>` may say more.
    fn said_or_looked_up(&mut self, s: &mut Lives, p: &Pat, ty: Ty) -> Option<Full> {
        let said = self.said(p, ty);
        if said.as_ref().is_some_and(|x| !x.l.contains(&UNKNOWN)) {
            return said;
        }
        self.said_by_items(s, p, ty).or(said)
    }
    /// The same where associated types with lifetimes are known here: `ty` is `(A::Of<'a>, B::Of<'a>)`, and `p` says
    /// `Self::Of<'a>`.
    fn said_by_items(&mut self, s: &mut Lives, p: &Pat, ty: Ty) -> Option<Full> {
        if p.tys.is_empty() {
            return None;
        }
        // All stand for themselves.
        const MOST: u32 = 64;
        let last = p.l.iter().filter_map(|x| match slot(*x) {
            Slot::Region(x) if x < BOUND => Some(x),
            _ => None,
        });
        // A bound may name one that the text does not.
        let of_fn = s.sig.as_ref().map_or(0, |x| x.n);
        let own: Vec<u32> = (1..=last.max().unwrap_or(0).max(of_fn)).collect();
        let args: Vec<Ty> = (0..MOST).map(|i| Ty::param(i)).collect();
        let lost = s.lost.len();
        // It is the signature of the fn itself: what that asks holds.
        let around = std::mem::replace(&mut self.given, s.sig.clone());
        let l = self.put_in(s, p, &own, &[&[][..]; MOST as usize], &args);
        self.given = around;
        s.lost.truncate(lost);
        let l = l.filter(|l| !l.contains(&UNKNOWN))?;
        // The list is that of what is known of the type: `C::Result` with a `C: Tr<Self::Item>` in an impl that says
        // what `Item` is.
        let mut known = std::iter::once(ty).chain(self.known_as(ty, &args));
        let ty = known.find(|t| l.len() as u32 == self.slots(*t))?;
        Some(Full { ty, l: l.into() })
    }
    /// The same where an associated type was read as one that is not known, `Self::Error` of a `Self` with lifetimes,
    /// and is one without any.
    fn said_of_items(&mut self, p: &Pat, ty: Ty) -> Option<Full> {
        let (mut l, mut at) = (vec![], 0);
        while let Some(x) = p.l.get(at) {
            at += 1;
            match slot(*x) {
                Slot::Region(x) => l.push(x),
                Slot::Param(_) => {}
                Slot::Proj(i) => {
                    let t = p.tys[i as usize];
                    let n = self.g.opened(t).n as usize;
                    let is = self.fx.nz(t);
                    if is == t {
                        l.extend(p.l.get(at..at + n)?);
                    } else if self.slots(is) != 0 {
                        return None;
                    }
                    at += n;
                }
            }
        }
        (l.len() as u32 == self.slots(ty)).then_some(Full { ty, l: l.into() })
    }
    /// The type that `p` says of the value `a`: what is written as `_` is what it is there.
    fn said_beside(&mut self, p: &Pat, a: &Full) -> Option<Full> {
        if !p.l.contains(&HOLE) {
            return self.said(p, a.ty);
        }
        let (mut said, mut have, mut l) = (&p.l[..], &a.l[..], vec![]);
        if self.fill_holes(a.ty, &mut said, &mut have, &mut l).is_some() && said.is_empty() && have.is_empty() {
            return Some(Full { ty: a.ty, l: l.into() });
        }
        // Where the text has other parts than the type, no lifetime may be written between the first `_` and the last.
        let first = p.l.iter().position(|x| *x == HOLE)?;
        let last = p.l.iter().rposition(|x| *x == HOLE)?;
        let regions =
            |l: &[u32]| -> Vec<u32> { l.iter().filter(|x| matches!(slot(**x), Slot::Region(_))).copied().collect() };
        if !regions(&p.l[first..last]).is_empty() {
            return None;
        }
        let (before, behind) = (regions(&p.l[..first]), regions(&p.l[last..]));
        let hole = a.l.get(before.len()..a.l.len().checked_sub(behind.len())?)?;
        Some(Full { ty: a.ty, l: [&before, hole, &behind].concat().into() })
    }
    /// One type of that: what `said` and `have` hold of it goes from there to `l`.
    fn fill_holes(&self, ty: Ty, said: &mut &[u32], have: &mut &[u32], l: &mut Vec<u32>) -> Option<()> {
        let n = self.slots(ty) as usize;
        if said.first() == Some(&HOLE) {
            *said = &said[1..];
            l.extend(have.split_off(..n)?);
            return Some(());
        }
        // A parameter without lifetimes.
        if n == 0 && said.first().is_some_and(|x| matches!(slot(*x), Slot::Param(_))) {
            *said = &said[1..];
            return Some(());
        }
        let o = self.g.opened(ty);
        // `T::Of<'a>` has an entry of its own before its lifetimes.
        let (own, item) = if o.open { (n, 1) } else { (o.n as usize, 0) };
        let entry = said.split_off(..item)?;
        if entry.iter().any(|x| !matches!(slot(*x), Slot::Proj(_))) {
            return None;
        }
        have.split_off(..own)?;
        for x in said.split_off(..own)? {
            matches!(slot(*x), Slot::Region(_)).then(|| l.push(*x))?;
        }
        o.parts.iter().try_for_each(|t| self.fill_holes(*t, said, have, l))
    }
    fn values(&mut self, s: &mut Lives, sig: &Sig) {
        let l = std::mem::take(&mut self.fx.tl.l);
        // Behind a `return`, up to where ways may meet again, values go nowhere: only what is written counts. The body
        // of a closure there is one of its own.
        let (mut dead, mut around) = (false, vec![]);
        for (i, e) in l.iter().enumerate() {
            (s.at, s.here) = (i as u32, e.tk);
            match e.k {
                K::Stop | K::Break | K::Continue => dead = true,
                K::Closure => around.push(std::mem::take(&mut dead)),
                K::ClosureEnd => dead = around.pop().unwrap_or(false),
                K::Give | K::Lend | K::Bind | K::Item => {
                    if dead {
                        continue;
                    }
                }
                // `f::<&'a u8>(x)`: that asks of `'a` what `f` does, but not of `x`.
                K::Call => {
                    if dead && self.fx.tl.calls[e.node as usize].said == 0 {
                        continue;
                    } else {
                        s.dead = dead;
                    }
                }
                K::Told
                | K::Let
                | K::Unset
                | K::Dead
                | K::Param
                | K::Use
                | K::Look
                | K::Test
                | K::Ref
                | K::Mut
                | K::Set
                | K::Change
                | K::Nothing => {}
                _ => dead = false,
            }
            // What a closure does with places outside of it asks for the same as if it was done there.
            if !s.open.is_empty() {
                self.crossed(s, e);
            }
            match e.k {
                K::Closure => self.closure(s, sig, e),
                K::ClosureEnd => self.closure_ends(s, e),
                K::Give if e.node == NONE && !s.open.is_empty() => match &sig.out {
                    Some(p) if s.open.len() == 1 => self.give_out(s, p, e.ty, e.tk),
                    _ => {
                        let (own, to) = s.open.last().map(|c| (c.own, c.ret)).unwrap();
                        if self.fx.tl.flows.contains(&own) {
                            self.give_flow(s, to, e);
                        } else {
                            self.give(s, sig, to, e.ty, e.tk);
                        }
                    }
                },
                K::Give if e.x != 0 => {
                    let (Some(a), Some(b)) = (self.held(s, e.ty), self.held(s, e.node)) else {
                        continue;
                    };
                    if mods(b.ty) == 0 || self.g.deref(b.ty).0 <= MUTREF {
                        self.relate(s, &a, &b, CO, e.tk, Why::Cast);
                    } else {
                        self.raw_cast(s, &a, &b, e.x > 1, e.tk);
                    }
                }
                K::Give => {
                    s.way = l[i + 1..]
                        .iter()
                        .find(|e| e.k != K::Ends)
                        .is_some_and(|e| matches!(e.k, K::Arm | K::Join));
                    self.give(s, sig, e.node, e.ty, e.tk);
                }
                K::Lend => self.lend(s, e.node, e.ty, e.tk),
                K::Guard => {
                    for i in 0..self.fx.tl.holds[e.node as usize].len() {
                        let (to, of) = self.fx.tl.holds[e.node as usize][i];
                        self.lend(s, to, of, e.tk);
                    }
                }
                K::Call => {
                    s.call = (e.node as usize, s.edges.len(), vec![]);
                    self.called(s, sig, e.node as usize, e.tk)
                }
                // What is copied has to be `Copy` for these lifetimes, too.
                K::Use if !self.moves(e.node) => {
                    if let Some(a) = self.held(s, e.node).filter(|a| self.has_adt(a.ty)) {
                        self.required(s, COPY, &[], &[a], e.tk);
                    }
                }
                K::Bind => self.bound(s, e),
                K::Told if e.x == constlife::CONSTANT => self.constant(s, sig, e.ty, e.tk),
                K::Told if e.x == constlife::WRITTEN => self.told_args(s, sig, e),
                K::Told => self.told(s, sig, e),
                K::Item if e.x == REIFIED => self.reified(s, e),
                K::Item => self.item(s, e),
                _ => {}
            }
        }
        self.fx.tl.l = l;
        s.at = EVERYWHERE;
    }
    /// The value `from` goes to `to`, or is the result of the fn if that is `NONE`.
    fn give(&mut self, s: &mut Lives, sig: &Sig, to: u32, from: u32, tk: u32) {
        let Some(a) = self.held(s, from) else { return };
        // The future of an `async fn`.
        if to == NONE && sig.out.is_some() {
            return;
        }
        let (b, why) = if to == NONE {
            let ret = self.g.fns[self.fx.cur.unwrap()].ret;
            if let Some(h) = &sig.hides {
                self.leaves_fn(s, &a);
                if !self.only_hidden(ret) {
                    let b = self.said(&sig.ret, ret);
                    return self.beside_hidden(s, Some(sig), &a, b, tk);
                }
                if self.is_opaque(ret) {
                    self.keeps_word(s, sig, ret, &a, tk);
                    for y in &h.outlives {
                        self.all_outlive(s, a.ty, &a.l, *y, tk, Why::Return);
                    }
                }
                return s.hidden.push((a, tk));
            }
            // `Option<&Self::Out>` is an `Option<&T>` here.
            let known = *s.result.get_or_insert_with(|| self.fx.nz(ret));
            let b = match self.said(&sig.ret, ret) {
                Some(b)
                    if b.l.len() as u32 == self.slots(known)
                        && self.stay(&sig.ret, known)
                        && (sig.ret.tys.is_empty() || !b.l.contains(&UNKNOWN)) =>
                {
                    Some(Full { ty: known, ..b })
                }
                b => {
                    let known = self
                        .said_of_items(&sig.ret, known)
                        .filter(|x| !x.l.contains(&UNKNOWN))
                        .or_else(|| self.said_by_items(s, &sig.ret, known));
                    known.or(b)
                }
            };
            (b, Why::Return)
        } else {
            let of = s.open.last().filter(|c| c.ret == to).map(|c| c.own);
            // In a `Box<dyn Fn() + 'a>` the lifetime of the object says how long the closure lives.
            if let Some(of) = of {
                self.closures_leave(s, of, a.ty);
                let ty = self.ty(to);
                self.goes_out(s, ty, tk);
            }
            let why = if of.is_some() {
                Why::Return
            } else if matches!(self.nodes[self.nodes[to as usize].root as usize].el, El::Var(_)) {
                Why::Assign
            } else if s.way {
                Why::Way
            } else {
                Why::Boring
            };
            (self.held(s, to), why)
        };
        let Some(b) = b else {
            s.lose([a.ty, Ty::NONE]);
            return;
        };
        self.relate(s, &a, &b, CO, tk, why);
    }
    /// A coroutine yields or returns a value: `to` is the pair of both.
    fn give_flow(&mut self, s: &mut Lives, to: u32, e: &Ev) {
        let (Some(a), Some(b)) = (self.held(s, e.ty), self.held(s, to)) else {
            return;
        };
        let i = (e.x != YIELDS) as usize;
        if let Some(b) = self.nth_part(&b, i) {
            self.closures_leave(s, s.cur, a.ty);
            self.relate(s, &a, &b, CO, e.tk, Why::Return);
        }
    }
    /// The part `i` of a tuple.
    fn nth_part(&self, a: &Full, i: usize) -> Option<Full> {
        let ty = *self.g.opened(a.ty).parts.get(i)?;
        Some(Full { ty, l: self.segments(a).1.get(i).copied()?.into() })
    }
    /// The fn gives back `a` as an `impl Trait`, which does not say what lives in it: a borrow that is in there has to
    /// outlive the fn.
    fn leaves_fn(&mut self, s: &mut Lives, a: &Full) {
        s.leaving
            .extend(a.l.iter().filter(|x| **x < BOUND && **x != STATIC).map(|x| (0, *x)));
        self.closures_leave(s, 0, a.ty);
    }
    /// The closures in `ty` leave the body `of`.
    fn closures_leave(&mut self, s: &mut Lives, of: u32, ty: Ty) {
        let mut l = vec![];
        self.closures_in(s, ty, &mut l);
        s.leaving.extend(l.iter().map(|c| (of, c.all)));
    }
    /// The closure that is read gives back the closures in `ty`: what they hold is outside of it then.
    fn goes_out(&mut self, s: &mut Lives, ty: Ty, tk: u32) {
        let mut l = vec![];
        self.closures_in(s, ty, &mut l);
        // An `async ||` may lend what it holds to its own future.
        l.retain(|c| !c.asy);
        if l.is_empty() {
            return;
        }
        let around = s.open.len().checked_sub(2).map_or(0, |i| s.open[i].own);
        let cur = std::mem::replace(&mut s.cur, around);
        let out = s.fresh();
        s.cur = cur;
        for c in l {
            s.edge(c.all, out, tk, Why::Return);
        }
    }
    /// The result `from` in the body of an `async fn`, for which its text says `p`.
    fn give_out(&mut self, s: &mut Lives, p: &Pat, from: u32, tk: u32) {
        let g = self.g;
        let Some(it) = g.fns[self.fx.cur.unwrap()].opaques.get() else {
            return;
        };
        let Some(b) = g.bounds.slice(g.atys[it].b0 as usize, 2).get(1) else {
            return;
        };
        let ty = g.tuple_of(b.args)[1];
        let Some(a) = self.held(s, from) else { return };
        if self.fx.known_sig(self.fx.cur.unwrap()).is_some_and(|g| g.hides.is_some()) {
            self.leaves_fn(s, &a);
            if self.only_hidden(ty) {
                return s.hidden.push((a, tk));
            }
            let b = self.said(p, ty);
            return self.beside_hidden(s, None, &a, b, tk);
        }
        let Some(b) = self.said(p, ty) else {
            s.lose([Ty::NONE; 2]);
            return;
        };
        self.relate(s, &a, &b, CO, tk, Why::Return);
    }
    fn is_opaque(&self, t: Ty) -> bool {
        t.is_row() && mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Proj(it, _)) if self.g.is_hidden(it))
    }
    /// Where the slots of each `impl Trait` in `t` are, from `at` on, how many it has with those of its arguments, and
    /// its number.
    fn opaques_in(&self, t: Ty, at: &mut usize, out: &mut Vec<(usize, usize, ATyId)>) {
        if t == Ty::NONE {
            return;
        }
        let o = self.g.opened(t);
        if let (true, Tk::Proj(it, _)) = (t.is_row() && mods(t) == 0, self.g.kind(t)) {
            if self.g.is_hidden(it) {
                out.push((*at, self.slots(t) as usize, it));
            }
        }
        *at += o.n as usize;
        for t in o.parts {
            self.opaques_in(t, at, out);
        }
    }
    /// The slots of `t` that nothing needs while a value of it is in use: an `impl Tr + 'a` is known to live for `'a`,
    /// so of the types that it is given only those count that are known to outlive that.
    pub(super) fn dormant(&mut self, sig: Option<&Sig>, t: Ty) -> Vec<std::ops::Range<usize>> {
        let mut l = vec![];
        self.opaques_in(t, &mut 0, &mut l);
        let mut out = vec![];
        for (at, _, it) in l {
            if self.fx.opaque_bounds(it) == 1 {
                self.dormant_args(it, at, t, &mut out);
            }
        }
        self.lasting_items(sig, t, &mut 0, &mut out);
        out
    }
    /// The same of the associated types in `t`, which begins at slot `at`. What is said that one outlives decides, in a
    /// `where` here (`for<'a> T::Of<'a>: 'static`) or by its trait (`type Of<'a>: 'a`): with `'static` nothing in it is
    /// of a borrow, and with one lifetime alone only that is.
    fn lasting_items(&mut self, sig: Option<&Sig>, t: Ty, at: &mut usize, out: &mut Vec<std::ops::Range<usize>>) {
        if t == Ty::NONE {
            return;
        }
        let g = self.g;
        let (from, n) = (*at, self.slots(t) as usize);
        let for_all = |x: &&(Ty, Vec<u32>, u32)| x.2 == STATIC && x.1.iter().all(|l| *l > BOUND && *l != UNKNOWN);
        // Of `<T::Of<'a> as Id>::Same` it is said of what that is.
        let same = |x: &(Ty, Vec<u32>, u32)| x.0 == t || x.1.len() == n && g.hasj(x.0) && self.fx.nz(x.0) == t;
        let here = sig.is_some_and(|c| c.lasting.iter().filter(for_all).any(same));
        let (mut lasts, mut with) = (vec![], vec![]);
        if let (false, Some(Tk::Proj(it, _))) = (here || n == 0, g.itself(t)) {
            if !g.is_hidden(it) {
                // The slots begin with its own lifetimes, then come those of its trait.
                let (own, around) = (g.own_life_count(it), g.trait_life_count(it));
                let slot_of = |x: u32| if x > around { x - around - 1 } else { own + x - 1 };
                let slot = |x: &u32| (*x != STATIC).then(|| slot_of(*x) as usize);
                let said = self.fx.known_item_lasts(it);
                lasts = said.outlives.iter().filter(|x| **x < BOUND).map(slot).collect();
                // `type Of<'a, 'b: 'a>: 'a`: a value with this `'a` needs the `'b`, too.
                with = said.between.iter().map(|(x, y)| (slot(x), slot(y))).collect();
            }
        }
        if here || lasts.contains(&None) {
            out.push(from..from + n);
        } else if let [Some(only), more @ ..] = &lasts[..] {
            if more.iter().all(|x| *x == Some(*only)) {
                let mut needed = vec![Some(*only)];
                while let Some((x, _)) = with.iter().find(|(x, y)| needed.contains(y) && !needed.contains(x)) {
                    needed.push(*x);
                }
                out.extend((0..n).filter(|i| !needed.contains(&Some(*i))).map(|i| from + i..from + i + 1));
            }
        }
        let o = g.opened(t);
        *at += o.n as usize;
        for t in o.parts {
            self.lasting_items(sig, t, at, out);
        }
    }
    /// The same of the `impl Trait` numbered `it`, which begins at slot `at` of `t`.
    fn dormant_args(&mut self, it: ATyId, at: usize, t: Ty, out: &mut Vec<std::ops::Range<usize>>) {
        let g = self.g;
        let Some(sig) = g.fn_that_hides(it).and_then(|f| self.fx.known_sig(f)) else {
            return;
        };
        let Some(&[to]) = sig.hides.as_ref().map(|h| &h.outlives[..]) else {
            return;
        };
        let mut types = vec![];
        types_of_opaque(g, t, it, &mut types);
        let [args] = types[..] else { return };
        let mut from = at + g.hidden_slots(it) as usize;
        for (i, t) in g.hidden_args(it, args).into_iter().enumerate() {
            let n = self.slots(t) as usize;
            let own = Ty::param(i as u32);
            // As rustc's `live_args_for_alias_params_inner`: also a bound that names both.
            let lives = sig
                .types
                .iter()
                .any(|(u, x)| (*u == own || *u == Ty::NONE) && (*x == to || *x == UNKNOWN))
                || sig.asks.iter().chain(&sig.whole).any(|a| a.who == own && names_life(a, to));
            if !lives {
                out.push(from..from + n);
            }
            from += n;
        }
    }
    /// The fn gives back `a`, and says of it `b`, of which some parts are an `impl Trait`, as in `(impl Debug + 'a, &'b
    /// u8)`.
    ///
    /// `sig` is `None` for what an `async fn` gives.
    fn beside_hidden(&mut self, s: &mut Lives, sig: Option<&Sig>, a: &Full, b: Option<Full>, tk: u32) {
        let outlives = sig.and_then(|g| g.hides.as_ref()).map_or(&[][..], |h| &h.outlives);
        let (mut parts, mut objects) = (vec![], vec![]);
        let Some(l) = b.and_then(|b| self.seen_beside(a, &b, &mut parts, &mut objects)) else {
            return s.lose([a.ty, Ty::NONE]);
        };
        self.relate(s, a, &Full { ty: a.ty, l: l.into() }, CO, tk, Why::Return);
        for (from, to) in objects {
            self.beside_items(s, &from, &to, &mut parts, tk);
        }
        // Of several it is not known which one a `+ 'a` is said of.
        if parts.len() > 1 && !outlives.is_empty() {
            s.lose([a.ty, Ty::NONE]);
        }
        for (part, hidden) in parts {
            if let Some(sig) = sig {
                self.keeps_word(s, sig, hidden, &part, tk);
            }
            for y in outlives {
                self.all_outlive(s, part.ty, &part.l, *y, tk, Why::Return);
            }
            s.hidden.push((part, tk));
        }
    }
    /// The lifetimes of `b`, but where that has an `impl Trait` those that `a` has there, which goes to `parts`.
    /// What becomes an object there goes to `objects`, with that.
    fn seen_beside(
        &mut self,
        a: &Full,
        b: &Full,
        parts: &mut Vec<(Full, Ty)>,
        objects: &mut Vec<(Full, Full)>,
    ) -> Option<Vec<u32>> {
        if a.ty == b.ty {
            return Some(b.l.to_vec());
        }
        if self.is_opaque(b.ty) {
            parts.push((a.clone(), b.ty));
            return Some(a.l.to_vec());
        }
        // `Self::Storage` is written where the value has what the impl says it is.
        if self.g.hasj(b.ty)
            && !lives_in_item(self.g, b.ty)
            && self.slots(a.ty) == self.slots(b.ty)
            && self.fx.nz(b.ty) == a.ty
        {
            return Some(b.l.to_vec());
        }
        let object = |t: Ty| mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Dyn(..)));
        if object(b.ty) && !object(a.ty) {
            objects.push((a.clone(), b.clone()));
            return Some(a.l.to_vec());
        }
        let (x, y) = (self.g.opened(a.ty), self.g.opened(b.ty));
        // Of pointers the outer one: `&&()` where `&impl Deref` is said.
        let same = match (mods(a.ty), mods(b.ty)) {
            (0, 0) => self.kind_of(a.ty) == self.kind_of(b.ty),
            (0, _) | (_, 0) => false,
            _ => self.g.deref(a.ty).0 == self.g.deref(b.ty).0,
        };
        if x.open || y.open || !same || x.n != y.n || x.parts.len() != y.parts.len() {
            return None;
        }
        let ((_, xs), (own, ys)) = (self.segments(a), self.segments(b));
        let mut l = own.to_vec();
        for i in 0..x.parts.len() {
            let part = |ty: Ty, l: &[u32]| Full { ty, l: l.into() };
            l.extend(self.seen_beside(&part(x.parts[i], xs[i]), &part(y.parts[i], ys[i]), parts, objects)?);
        }
        Some(l)
    }
    /// What the fn says of the `impl Trait` in its result, as `impl Tr<'a, X, Item = &'a u8>`, holds for the type `a`
    /// that this hides.
    fn keeps_word(&mut self, s: &mut Lives, sig: &Sig, hidden: Ty, a: &Full, tk: u32) {
        let g = self.g;
        let Tk::Proj(me, _) = g.kind(hidden) else {
            return;
        };
        let Some(by) = g.fn_that_hides(me) else { return };
        for ask in self.fx.asks_at(me, by, sig) {
            // What is said of an `impl Trait` within this one is asked of what that hides, below.
            if !of_itself(g, ask.who) {
                continue;
            }
            // Those of a `for<'a>`, and what closures take and give, are asked for elsewhere.
            let lists = ask.args.iter().chain(ask.items.iter().map(|x| &x.1));
            let any = |x: &u32| *x >= BOUND && *x != UNKNOWN;
            let some = lists.flat_map(regions_of).chain(ask.lifes.clone()).any(|x| any(&x));
            if is_fn_trait(ask.tr) && ask.who == ITSELF {
                self.fn_keeps_word(s, &ask, a, tk);
            }
            if is_fn_trait(ask.tr) || some {
                continue;
            }
            let args = ask.types.iter().zip(&ask.args);
            let args: Option<Vec<Full>> = args.map(|(t, p)| self.said_or_known(s, p, *t)).collect();
            let Some(args) = args else {
                s.lose([a.ty, Ty::NONE]);
                continue;
            };
            if ask.lifes.is_empty() && args.is_empty() && ask.items.is_empty() {
                continue;
            }
            let Some(about) = self.behind_itself(s, &ask, ask.who, a) else {
                s.lose([a.ty, Ty::NONE]);
                continue;
            };
            let of: Vec<Full> = std::iter::once(about).chain(args).collect();
            if !ask.lifes.is_empty() || of.len() > 1 {
                self.has_trait(s, sig, ask.tr, &ask.lifes, &of, tk);
            }
            if ask.who != ITSELF {
                continue;
            }
            let items: Vec<(ATyId, Ty)> = g.item_types(me).filter(|x| self.slots(x.1) != 0).collect();
            for (it, ty) in items {
                let name = g.atys[it].name;
                let Some((_, p)) = ask.items.iter().find(|x| x.0 == name) else {
                    continue;
                };
                let from = self.item_of(s, it, &ask, &of);
                let to = self.said_or_known(s, p, ty);
                let (Some(from), Some(mut to)) = (from, to) else {
                    s.lose([a.ty, ty]);
                    continue;
                };
                if from.ty != to.ty {
                    to = self.item_by_bound(s, &to).unwrap_or(to);
                }
                let mut within = vec![];
                match self.seen_beside(&from, &to, &mut within, &mut vec![]) {
                    Some(l) => self.relate(s, &from, &Full { ty: from.ty, l: l.into() }, INV, tk, Why::Return),
                    None => s.lose([from.ty, to.ty]),
                }
                for (part, hidden) in within {
                    self.keeps_word(s, sig, hidden, &part, tk);
                }
            }
        }
    }
    /// The type `who` that `ask` is about, with `a` for `ITSELF`: that, or an item of it.
    fn behind_itself(&mut self, s: &mut Lives, ask: &Ask, who: Ty, a: &Full) -> Option<Full> {
        if who == ITSELF {
            return Some(a.clone());
        }
        let Tk::Proj(it, of) = self.g.kind(who) else {
            return None;
        };
        let of = self.behind_itself(s, ask, of, a)?;
        self.item_of(s, it, ask, &[of])
    }
    fn said_or_known(&mut self, s: &mut Lives, p: &Pat, ty: Ty) -> Option<Full> {
        self.said_or_looked_up(s, p, ty)
    }
    /// The associated type `it` of `of[0]`, for the bound `ask`.
    fn item_of(&mut self, s: &mut Lives, it: ATyId, ask: &Ask, of: &[Full]) -> Option<Full> {
        let g = self.g;
        let tr = g.trait_of(it);
        // That of a trait above is one without arguments here.
        let (of, lifes) = if tr == ask.tr {
            (of, &ask.lifes[..])
        } else {
            (&of[..1], &[][..])
        };
        if g.traits[tr].np as usize != of.len() {
            return None;
        }
        let types: Vec<Ty> = of.iter().map(|x| x.ty).collect();
        let args = if let [t] = types[..] { t } else { g.intern_tuple(&types) };
        let item = g.intern(Tk::Proj(it, args));
        let ty = guard(|| self.fx.nz(item));
        let ty = self.fx.heard(ty)?;
        // `I::Item` of a parameter.
        if self.slots(ty) == 0 {
            return Some(Full { ty, l: [][..].into() });
        }
        let l = self.project(s, it, lifes, &[], of)?;
        (l.len() as u32 == self.slots(ty)).then_some(Full { ty, l: l.into() })
    }
    /// `a` becomes the object `b`, in whose associated types there is an `impl Trait`, as in `Box<dyn Iterator<Item =
    /// impl Tr>>`: what this hides goes to `parts`.
    fn beside_items(&mut self, s: &mut Lives, a: &Full, b: &Full, parts: &mut Vec<(Full, Ty)>, tk: u32) {
        let Some(life) = b.l.first() else { return };
        self.all_outlive(s, a.ty, &a.l, *life, tk, Why::Return);
        let Some(Tk::Dyn(_, types, _)) = self.g.itself(b.ty) else {
            return;
        };
        let items = self.object_items(b);
        // Those of the items are the last ones of its types.
        let types = self.g.tuple_of(types);
        let types = &types[types.len() - items.len()..];
        for ((it, to), said) in items.into_iter().zip(types) {
            let item = self.g.intern(Tk::Proj(it, a.ty));
            let ty = guard(|| self.fx.nz(item));
            let Some(ty) = self.fx.heard(ty) else { continue };
            let Some(l) = self.project(s, it, &[], &[], std::slice::from_ref(a)) else {
                s.lose([a.ty, Ty::NONE]);
                continue;
            };
            let from = Full { ty, l: l.into() };
            let to = Full { ty: *said, l: to.into() };
            let Some(l) = self.seen_beside(&from, &to, parts, &mut vec![]) else {
                s.lose([a.ty, Ty::NONE]);
                continue;
            };
            self.relate(s, &from, &Full { ty, l: l.into() }, INV, tk, Why::Return);
        }
    }
    /// Are the lifetimes in `t` all those of an `impl Trait`?
    fn only_hidden(&self, t: Ty) -> bool {
        let own =
            t.is_row() && mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Proj(it, _)) if self.g.is_hidden(it));
        let o = self.g.opened(t);
        own || o.n == 0 && o.parts.iter().all(|t| self.only_hidden(*t))
    }
    /// The result `a` of a fn whose signature is `sig` has the lifetimes of what its `impl Trait` captures.
    fn captured_by(&mut self, s: &mut Lives, sig: &Sig, (ret, args): (Ty, &[Ty]), own: &[u32], a: &mut Full, tk: u32) {
        let mut l = vec![];
        self.opaques_in(a.ty, &mut 0, &mut l);
        // That of another fn in the types that it is given has what stands there.
        let (mut named, mut given) = (vec![], vec![]);
        self.opaques_in(ret, &mut 0, &mut named);
        for t in args {
            self.opaques_in(*t, &mut 0, &mut given);
        }
        // Not only those that the result names stay: for a fn of a trait it is the one of the impl.
        l.retain(|x| named.iter().any(|y| y.2 == x.2) || !given.iter().any(|y| y.2 == x.2));
        if l.is_empty() {
            return;
        }
        let of = |l: &[u32]| {
            let mut l: Vec<u32> = l
                .iter()
                .filter(|x| **x < BOUND)
                .map(|x| if *x == STATIC { STATIC } else { own[*x as usize - 1] })
                .collect();
            l.sort();
            l.dedup();
            l
        };
        let bounded = sig.hides.as_ref().is_some_and(|h| !h.outlives.is_empty());
        let all = match (&sig.hides, &sig.out) {
            // A bound says how long it lives, whatever is in it.
            (Some(h), _) if bounded => of(&h.outlives[..1]),
            (Some(h), _) if !h.all => of(&h.may),
            (Some(_), _) | (_, Some(_)) => own.to_vec(),
            _ => return,
        };
        let all = match all[..] {
            [] => STATIC,
            [x] => x,
            _ => {
                let y = s.fresh();
                s.vague.push(y);
                for x in all {
                    s.edge(x, y, tk, Why::Boring);
                }
                y
            }
        };
        let mut to = a.l.to_vec();
        // So nothing in the types that it captures is kept alive either.
        let forever = all == STATIC && bounded;
        for (i, n, it) in l {
            to[i] = all;
            // `sig` is that of the fn of the trait where `it` is what the one of the impl hides: of the same place.
            let it_here = match named[..] {
                [(.., x)] if self.g.hidden_slots(x) == self.g.hidden_slots(it) => x,
                _ => it,
            };
            let items = match &sig.out {
                Some(p) if i == 0 => p.l.clone(),
                _ => self.fx.known_hidden(it_here, sig).iter().flat_map(|p| p.l.clone()).collect(),
            };
            let items = items
                .into_iter()
                .filter_map(|x| if let Slot::Region(x) = slot(x) { Some(x) } else { None });
            let count = self.g.hidden_slots(it) as usize - 1;
            // Of what is not said here nothing is asked: a new one.
            to[i + 1..i + 1 + count].fill_with(|| s.fresh());
            for (to, x) in to[i + 1..i + 1 + count].iter_mut().zip(items) {
                // One that is not written is that of an `impl Trait` in there.
                let x = match x {
                    STATIC => STATIC,
                    UNKNOWN => all,
                    // One that a `for<..>` in its bound binds is none of the value.
                    x if x >= BOUND => continue,
                    x => own[x as usize - 1],
                };
                // What says itself how long it lives keeps nothing else alive.
                if !bounded || x == all {
                    *to = x;
                }
            }
            if forever {
                to[i + 1 + count..i + n].fill_with(|| s.fresh());
            }
        }
        a.l = to.into();
    }
    /// The associated type `it` of an `impl Trait`.
    fn hidden_item(&mut self, s: &mut Lives, it: ATyId, of: &Full) -> Option<Vec<u32>> {
        let Some(Tk::Proj(me, args)) = self.g.itself(of.ty) else {
            return None;
        };
        if !self.g.is_hidden(me) {
            return None;
        }
        let mut at = 1;
        let Some((_, t)) = self.g.item_types(me).find(|x| {
            let found = x.0 == it;
            if !found {
                at += self.g.life_slots(x.1) as usize;
            }
            found
        }) else {
            return self.item_above_hidden(s, it, of, me, args);
        };
        let mut p = Pat::default();
        self.fx.unknown(t, &mut p.l, &mut p.tys);
        for (i, x) in p.l.iter_mut().filter(|x| **x == UNKNOWN).enumerate() {
            *x = i as u32 + 1;
        }
        let (own, parts) = self.segments(of);
        let args = self.g.hidden_args(me, args);
        let mut r = self.put_in(s, &p, own.get(at..)?, &parts, &args)?;
        // Those that a pointer to a fn in it binds are no lifetimes of the whole.
        if let Some(is) = self.known_as(t, &args).filter(|t| self.about(*t) & MARKED != 0) {
            let mut bound = vec![];
            self.g.bound_slots(is, &mut 0, &mut bound);
            for b in bound {
                r.get_mut(b.0 as usize).into_iter().for_each(|x| *x = BOUND);
            }
        }
        if r.contains(&UNKNOWN) {
            s.lose([of.ty, t]);
        }
        Some(r)
    }
    /// The associated type `it` of the `impl Trait` `of` by what a trait above says, as in `impl Lines<&D>` with `trait
    /// Lines<I>: Iterator<Item = I>`. That has no slots of its own in the type: a lifetime of the fn is what the whole
    /// has captured, see `captured_by`.
    fn item_above_hidden(&mut self, s: &mut Lives, it: ATyId, of: &Full, me: ATyId, args: Ty) -> Option<Vec<u32>> {
        let g = self.g;
        let x = &g.atys[me];
        let given = |b: &&Bound| b.tr.is_trait() && g.traits[b.tr.expect_trait()].np > 1;
        g.bounds.slice(x.b0 as usize, x.nb as usize).iter().find(given)?;
        let by = g.fn_that_hides(me)?;
        let sig = self.fx.known_sig(by)?;
        let mut asks = self.fx.asks_at(me, by, &sig);
        asks.retain(|a| a.who == ITSELF);
        let name = g.atys[it].name;
        let mut p = self.below(&asks, g.trait_of(it)).find_map(|a| self.fx.item_above(a, name, 0))?;
        for x in &mut p.l {
            if matches!(slot(*x), Slot::Region(x) if x != STATIC && x < BOUND) {
                *x = 1;
            }
        }
        let (own, parts) = self.segments(of);
        self.put_in(s, &p, own.get(..1)?, &parts, &g.hidden_args(me, args))
    }
    fn captures(&mut self, s: &Lives, sig: &Sig, known: &[Vec<bool>], l: &mut Vec<(u32, String)>) {
        let Some(h) = sig.hides.as_ref().filter(|h| !h.all) else {
            return;
        };
        let ways: Vec<Vec<u32>> = (1..sig.n).map(|a| s.reach(a)).collect();
        let may = |a: u32, c: u32| a == c || known[a as usize][c as usize];
        for (hidden, tk) in &s.hidden {
            let slot_ok = |x: u32| {
                let from: Vec<u32> = (1..sig.n)
                    .filter(|a| *a == x || ways[*a as usize - 1].get(x as usize).is_some_and(|e| *e != NONE))
                    .collect();
                x >= BOUND || std::iter::once(&STATIC).chain(&h.may).any(|c| from.iter().all(|a| may(*a, *c)))
            };
            let mut inner = vec![];
            self.closures_in(s, hidden.ty, &mut inner);
            // The lifetimes in a closure are not kept apart: each for itself.
            let closure_ok = |c: &Rc<Inner>| {
                (1..sig.n).all(|a| {
                    ways[a as usize - 1][c.all as usize] == NONE
                        || std::iter::once(&STATIC).chain(&h.may).any(|c| may(a, *c))
                })
            };
            if hidden.l.iter().all(|x| slot_ok(*x)) && inner.iter().all(closure_ok) {
                continue;
            }
            l.push((*tk, "hidden type for `impl Trait` captures lifetime that does not appear in bounds".into()));
        }
    }
    /// A pointer to the place `n` is made, which is the value `to`.
    fn lend(&mut self, s: &mut Lives, to: u32, n: u32, tk: u32) {
        let (Some(a), Some(p)) = (self.held(s, n), self.held(s, to)) else {
            return;
        };
        if mods(p.ty) == 0 || p.l.is_empty() {
            return;
        }
        let ty = self.g.deref(p.ty);
        if ty.0 > MUTREF {
            return;
        }
        self.relate(
            s,
            &a,
            &Full { ty: ty.1, l: p.l[1..].into() },
            if ty.0 == MUTREF { INV } else { CO },
            tk,
            Why::Boring,
        );
        self.lent_on(s, n, p.l[0], tk);
    }
    /// What the place `n` is behind lives as long as the loan `r` of it.
    fn lent_on(&mut self, s: &mut Lives, mut n: u32, r: u32, tk: u32) {
        while self.nodes[n as usize].par != NONE {
            let x = self.nodes[n as usize];
            n = x.par;
            // By an own `Deref` or `Index` the loan is one of what that is called for: a `&'r P`, so all in `P`
            // outlives `r`.
            if x.el == El::Over {
                if let Some(p) = self.held(s, n) {
                    for x in p.l.iter().filter(|x| !is_own(**x)) {
                        s.edge(*x, r, tk, Why::Boring);
                    }
                }
                continue;
            }
            if x.el != El::Deref || !self.pointer(self.ty(n)) {
                continue;
            }
            let kind = self.g.deref(self.ty(n)).0;
            if kind > MUTREF {
                return;
            }
            if let Some(p) = self.held(s, n) {
                s.edge(p.l[0], r, tk, Why::Boring);
            }
            if kind == REF {
                return;
            }
        }
    }
    /// The type of `a` as an operator or a method takes it that was not called by name: its lifetimes may be shorter
    /// there, as the value is only lent or goes to a parameter.
    fn shorter(&mut self, s: &mut Lives, a: &Full, tk: u32) -> Full {
        let b = self.new_lives(s, a.ty);
        self.relate(s, a, &b, CO, tk, Why::Boring);
        b
    }
    /// What must hold so that there can be the types of this body. Each comes in with a place: a variable, a value
    /// without a name, one that is cast or built. So nobody else asks for what a type demands.
    fn all_hold(&mut self, s: &mut Lives, here: &Sig) {
        for (tr, left, right, tk) in std::mem::take(&mut self.fx.tl.compared) {
            let (Some(mut a), Some(b)) = (self.held(s, left), self.held(s, right)) else {
                continue;
            };
            // It is only looked at, by way of a pointer.
            if mods(a.ty) != 0 && mods(b.ty) == 0 && self.g.deref(a.ty).0 == REF {
                a = Full { ty: self.g.deref(a.ty).1, l: a.l[1..].into() };
            }
            // In a closure these are lifetimes of its body.
            let was = std::mem::replace(&mut s.cur, self.nodes[left as usize].own);
            let of = [self.shorter(s, &a, tk), self.shorter(s, &b, tk)];
            self.required(s, tr, &[], &of, tk);
            s.cur = was;
        }
        let mut asked = std::collections::HashSet::new();
        // A variable that nobody uses has a type, too.
        for n in 0..self.nodes.len() as u32 {
            let x = self.nodes[n as usize];
            if let (NONE, El::Var(tk)) = (x.par, x.el) {
                s.here = tk;
                self.held(s, n);
            }
        }
        for (a, tk) in std::mem::take(&mut s.entered) {
            // `St<T>` has no lifetime, but asks how long `T` lives.
            let some = !a.l.is_empty() || self.g.hasp(a.ty);
            if some && !a.ty.is_local() && asked.insert((a.ty, a.l.clone())) {
                self.formed(s, &a, tk);
                self.bounds_hold(s, here, &a, tk);
            }
        }
    }
    /// Is it a struct or enum, or a tuple or array with one, whose impl of `Copy` may ask something?
    fn has_adt(&self, t: Ty) -> bool {
        self.kind_of(t).is_some() || mods(t) == 0 && self.g.opened(t).parts.iter().any(|t| self.has_adt(*t))
    }
    /// `where T::Item: 'static` of an item that has these lifetimes and types: what `T::Item` is has to live so long.
    /// Of one with lifetimes `Sig::lasting` says it.
    #[allow(clippy::too_many_arguments)]
    fn items_live(
        &mut self,
        s: &mut Lives,
        sig: &Rc<Sig>,
        types: &[(Ty, u32)],
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        let of_item =
            |t: Ty| t != Ty::NONE && matches!(self.g.itself(t), Some(Tk::Proj(..))) && self.g.life_slots(t) == 0;
        let items: Vec<(Ty, u32)> = types.iter().filter(|x| x.1 & PERHAPS == 0 && of_item(x.0)).copied().collect();
        for (t, b) in items {
            let to = if b == STATIC {
                Some(STATIC)
            } else {
                own.get((b as usize).wrapping_sub(1)).copied()
            };
            let Some(to) = to.filter(|x| *x < BOUND) else { continue };
            let mut p = Pat::default();
            self.fx.unknown(t, &mut p.l, &mut p.tys);
            let around = self.given.replace(sig.clone());
            let is = self.asked(s, &p, t, own, parts, args);
            self.given = around;
            match is {
                Some(a) => self.all_outlive(s, a.ty, &a.l, to, tk, Why::Predicate),
                None => s.lose([t, Ty::NONE]),
            }
        }
    }
    /// The traits that the structs and enums in `a` ask for.
    fn bounds_hold(&mut self, s: &mut Lives, here: &Sig, a: &Full, tk: u32) {
        let o = self.g.opened(a.ty);
        if a.l.is_empty() && !self.g.hasp(a.ty) || o.open {
            return;
        }
        let (own, parts) = self.segments(a);
        let args: Vec<Ty> = o.parts.iter().copied().collect();
        if let Some(id) = self.kind_of(a.ty) {
            let x = &self.g.adts[id];
            if x.nb != 0 {
                let Some(fields) = self.fx.known_fields(id) else {
                    return s.lose([a.ty, Ty::NONE]);
                };
                self.items_live(s, &fields.sig, &fields.said_types, own, &parts, &args, tk);
                for b in self.g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    self.bound_asks(s, here, b, &fields.sig, own, &parts, &args, tk);
                }
            }
        }
        for (ty, l) in args.into_iter().zip(parts) {
            self.bounds_hold(s, here, &Full { ty, l: l.into() }, tk);
        }
    }
    /// What the type asks of its lifetimes.
    pub(super) fn formed(&mut self, s: &mut Lives, a: &Full, tk: u32) {
        if a.ty.is_local() {
            return;
        }
        let p = self.pattern_of(a);
        self.ask_form(s, a.ty, &p, tk);
    }
    /// As a pattern, in which what stands for a parameter has a place.
    pub(super) fn pattern_of(&mut self, a: &Full) -> Pat {
        let mut p = Pat::default();
        self.fx.unknown(a.ty, &mut p.l, &mut p.tys);
        let mut l = a.l.iter();
        for x in &mut p.l {
            if *x == UNKNOWN {
                *x = l.next().copied().unwrap_or(UNKNOWN);
            }
        }
        p
    }
    /// The type itself must be one that there can be.
    fn ask_form(&mut self, s: &mut Lives, ty: Ty, p: &Pat, tk: u32) {
        let mut asks = Implied::default();
        self.fx.implied(ty, &p.l, &p.tys, &mut asks);
        for (x, y) in asks.outlives {
            if y & PERHAPS == 0 {
                s.edge(x, y, tk, Why::Predicate);
            }
        }
        for (t, y) in asks.types {
            if t != Ty::NONE {
                s.types.push((t, y, tk));
            }
        }
    }
    /// The same of `impl Fn(&u8) -> &u8` for a fn or a pointer to one.
    fn fn_keeps_word(&mut self, s: &mut Lives, ask: &Ask, a: &Full, tk: u32) {
        let item = mods(a.ty) == 0 && matches!(self.g.kind(a.ty), Tk::FnDef(..));
        if !item && self.fn_type(a).is_none() {
            return;
        }
        let types: Vec<Ty> = ask.sugar.iter().map(|t| self.fx.nz(*t)).collect();
        let part = |me: &mut Self, p: Option<&Pat>, i: usize| me.said(p?, *types.get(i)?);
        let l: Vec<Option<Full>> = (0..ask.args.len()).map(|i| part(self, ask.args.get(i), i)).collect();
        let ret = part(self, ask.items.first().map(|x| &x.1), ask.args.len());
        if item {
            self.item_as(s, a.ty, l, ret, tk);
        } else {
            self.pointer_as(s, a, l, ret, Some(FN), tk);
        }
    }
    /// A type was written for a place.
    fn told(&mut self, s: &mut Lives, sig: &Sig, e: &Ev) {
        let Some(a) = self.held(s, e.node) else { return };
        let Some((ty, p)) = self.fx.known_type_at(e.ty, sig, false) else {
            return s.lose([a.ty, Ty::NONE]);
        };
        // `let _: fn(&'static u8) = f;` with an `f` that takes any: the value goes where the type is asked for.
        if !ty.is_local() && ty != a.ty && self.g.but_marks(ty, a.ty) {
            if let Some(b) = self.said(&p, ty) {
                let b = s.written(b);
                self.relate(s, &a, &b, CO, e.tk, Why::Told);
                return s.entered.push((b, e.tk));
            }
        }
        let Some(b) = self.said_beside(&p, &a) else {
            // `let f: for<'a> fn(<_ as Tr<'a>>::Of)` names no lifetime but its own, so it asks nothing.
            if regions_of(&p).iter().any(|x| *x < BOUND) {
                s.lose([a.ty, Ty::NONE]);
            }
            return;
        };
        let mut b = s.written(b);
        // `let f: for<'a> fn(<T as Tr<'a>>::Of)`: the type does not say that it binds this one, so the place holds a
        // pointer that takes one lifetime: that asks more of those who call it, never less.
        let open = |(x, y): (&u32, &u32)| *x < BOUND && is_own(*y);
        if a.l.iter().zip(b.l.iter()).filter(|x| open(*x)).count() == 1 {
            b.l = a.l.iter().zip(b.l.iter()).map(|x| if open(x) { *x.0 } else { *x.1 }).collect();
        }
        // `let (ref y, _): (&'a u8, u8) = (&22, 1);`: what is taken out of a value without a name has the lifetimes
        // that are told.
        let own = e.x == 0
            || matches!(self.nodes[e.node as usize], n if n.par == NONE && matches!(n.el, El::Value | El::Temp));
        self.relate(s, &a, &b, if own { INV } else { CO }, e.tk, Why::Told);
        s.entered.push((b, e.tk));
    }
    fn bound(&mut self, s: &mut Lives, e: &Ev) {
        match (e.x & !OF_PARAM) as u32 {
            0 => {
                let (Some(a), Some(b)) = (self.held(s, e.ty), self.held(s, e.node)) else {
                    return;
                };
                self.relate(s, &a, &b, CO, e.tk, Why::Boring);
            }
            _ => self.lend(s, e.node, e.ty, e.tk),
        }
    }

    // ------------------------------------------------------------ what is in a place
    /// The type of a place, with a lifetime in each of its slots.
    pub(super) fn held(&mut self, s: &mut Lives, n: u32) -> Option<Full> {
        if n == NONE {
            return None;
        }
        if let Some(x) = &s.of[n as usize] {
            return x.clone();
        }
        let (x, ty) = (self.nodes[n as usize], self.ty(n));
        let r = if ty == Ty::NONE {
            None
        } else if self.slots(ty) == 0 {
            if x.el == El::Over {
                self.over_asks(s, n);
            }
            let a = Full { ty, l: [].into() };
            // `St<T>` asks how long `T` lives.
            if x.par == NONE && self.g.hasp(ty) && !s.assumed.contains(&n) {
                s.entered.push((a.clone(), s.here));
            }
            Some(a)
        } else if x.par == NONE || self.ty(x.par) == t::NEVER {
            // Of what there never is, as `a` in `let (a, b) = return;`, all is new, too.
            let was = std::mem::replace(&mut s.cur, x.own);
            let mut r = self.new_lives(s, ty);
            // What is in a static is there for ever.
            if matches!(x.el, El::Static | El::Frozen(_)) {
                r.l = r.l.iter().map(|x| if *x >= BOUND { *x } else { STATIC }).collect();
            }
            s.cur = was;
            if !s.assumed.contains(&n) {
                s.entered.push((r.clone(), s.here));
            }
            Some(r)
        } else if x.el == El::Over {
            Some(self.over(s, n, ty))
        } else {
            let up = self.held(s, x.par);
            up.and_then(|up| self.part(s, &up, x.el, ty))
        };
        // The type of what never is may be open, and nothing is asked of it.
        if r.is_none() && self.ty(x.root) != t::NEVER {
            s.lose([ty, Ty::NONE]);
        }
        s.of[n as usize] = Some(r.clone());
        r
    }
    /// A type of which nothing is known yet: lifetimes of its own.
    pub(super) fn new_lives(&mut self, s: &mut Lives, ty: Ty) -> Full {
        let mut l = vec![];
        self.own_lives(s, ty, &mut l);
        Full { ty, l: l.into() }
    }
    fn own_lives(&mut self, s: &mut Lives, ty: Ty, l: &mut Vec<u32>) {
        if self.about(ty) & MARKED == 0 {
            return l.extend((0..self.slots(ty)).map(|_| s.fresh()));
        }
        let mut bound = vec![];
        self.g.bound_slots(ty, &mut 0, &mut bound);
        for i in 0..self.slots(ty) {
            l.push(if bound.iter().any(|b| b.0 == i) {
                BOUND
            } else {
                s.fresh()
            });
        }
    }
    /// The slots of the parts of a type, after its own ones.
    fn segments<'a>(&self, x: &'a Full) -> (&'a [u32], Vec<&'a [u32]>) {
        let o = self.g.opened(x.ty);
        let mut at = o.n as usize;
        let l = o
            .parts
            .iter()
            .map(|t| {
                let n = self.slots(*t) as usize;
                let r = x.l.get(at..at + n).unwrap_or(&[]);
                at += n;
                r
            })
            .collect();
        (x.l.get(..o.n as usize).unwrap_or(&[]), l)
    }
    /// The part `el` of `up`, which is of type `ty`.
    fn part(&mut self, s: &mut Lives, up: &Full, el: El, ty: Ty) -> Option<Full> {
        let (own, parts) = self.segments(up);
        let l: Rc<[u32]> = match el {
            El::Deref | El::Index | El::At(..) | El::Rest(_) | El::Tail(_) => (*parts.first()?).into(),
            El::Field(f) if f & PART != 0 => (*parts.get((f & !PART) as usize)?).into(),
            El::Field(f) => {
                let a = self.g.adt(up.ty)?;
                let i = f.checked_sub(a.f0)?;
                let (Tk::App(id, ..) | Tk::Struct(id) | Tk::Enum(id)) = self.g.tys[up.ty] else {
                    return None;
                };
                let known = self.fx.known_fields(id)?;
                let args = self.g.opened(up.ty).parts;
                self.put_in(s, known.l.get(i as usize)?, own, &parts, &args)?.into()
            }
            _ => return None,
        };
        (l.len() as u32 == self.slots(ty)).then_some(Full { ty, l })
    }
    /// The slots of `p`, with these lifetimes and those of these types for the parameters.
    fn put_in(&mut self, s: &mut Lives, p: &Pat, own: &[u32], parts: &[&[u32]], args: &[Ty]) -> Option<Vec<u32>> {
        let region = |x: u32| {
            if x == STATIC || x >= BOUND {
                Some(x)
            } else {
                own.get(x as usize - 1).copied()
            }
        };
        let (mut l, mut at) = (vec![], 0);
        while let Some(x) = p.l.get(at) {
            at += 1;
            match slot(*x) {
                Slot::Region(x) => l.push(region(x)?),
                Slot::Param(i) => l.extend(*parts.get(i as usize)?),
                Slot::Proj(i) => {
                    let t = p.tys[i as usize];
                    let n = self.g.opened(t).n as usize;
                    let gat: Option<Vec<u32>> = p.l.get(at..at + n)?.iter().map(|x| region(*x)).collect();
                    at += n;
                    l.extend(self.projected(s, t, &gat?, own, parts, args)?);
                }
            }
        }
        Some(l)
    }
    /// The slots of the associated type `t` of an item, for these arguments. `gat`: those that it has there.
    fn projected(
        &mut self,
        s: &mut Lives,
        t: Ty,
        gat: &[u32],
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
    ) -> Option<Vec<u32>> {
        let whole = self.known_as(t, args)?;
        let n = self.slots(whole);
        if n == 0 {
            return Some(vec![]);
        }
        let none = Some(vec![UNKNOWN; n as usize]);
        // What the `impl Trait` in the result of a fn of a trait has is told by the fn: see `captured_by`.
        if mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Proj(it, _)) if self.g.atys[it].name == s::IMPL) {
            return none;
        }
        let at = s.lost.len();
        s.lose([t, whole]);
        let Some(Tk::Proj(it, a)) = self.g.itself(t) else {
            return none;
        };
        if self.deep > ITEMS_DEEP || self.g.is_hidden(it) {
            return none;
        }
        // The types in its own list come behind those of the trait.
        let (a, more) = match self.g.atys[it].np {
            0 => (a, vec![]),
            _ => {
                let l = self.g.tuple_of(a);
                (l[0], self.g.tuple_of(l[1]).to_vec())
            }
        };
        let mut l = vec![];
        let of = self.g.trargs(self.g.trait_of(it), &a).to_vec();
        // `T::Item` in a signature with `T: Tr<'a, &'b u8>`: the lifetimes in the arguments of the trait are those of
        // the bound.
        let sig = self.given.clone();
        let tr = self.g.trait_of(it);
        let g = self.g;
        let same = |x: &Ask| x.who == of[0] && x.tr == tr && given_these(g, x, &of[1..]);
        let mut ask = sig.as_ref().and_then(|c| c.asks.iter().find(|x| same(x))).cloned();
        // `Self::Item` in `trait Sub<'a>: Tr<'a>`, `C::Result` with `C: Sub<&'a u8>`.
        if ask.is_none() && (self.g.trait_life_count(it) != 0 || of.len() > 1) {
            ask = sig
                .iter()
                .flat_map(|c| &c.asks)
                .filter(|x| x.who == of[0])
                .find_map(|x| self.fx.above_with(x, tr, Some(&of[1..]), 0));
        }
        let region = |x: &u32| {
            if *x == STATIC || *x >= BOUND {
                *x
            } else {
                own.get((*x as usize).wrapping_sub(1)).copied().unwrap_or(UNKNOWN)
            }
        };
        // Any lifetime, as `'a` in `for<'a> Fn(<T as Tr<'a>>::Item)`, is one of its own until the impl has answered.
        let mut any: Vec<(u32, u32)> = vec![];
        let mut one = |s: &mut Lives, x: u32| {
            if x < BOUND || x == UNKNOWN {
                return x;
            }
            if let Some(y) = any.iter().find(|y| y.0 == x) {
                return y.1;
            }
            any.push((x, s.fresh()));
            any.last().unwrap().1
        };
        let mut lifes: Vec<u32> = ask
            .as_ref()
            .map_or(vec![], |a| a.lifes.iter().map(region).map(|x| one(s, x)).collect());
        // What the slots say of them, if nothing else does.
        lifes.resize(self.g.trait_life_count(it) as usize, UNKNOWN);
        let slots = gat.get(self.g.own_life_count(it) as usize..).unwrap_or(&[]);
        // `<A as Ka<'a>>::Key` says it itself, also where the bound is `A: for<'b> Ka<'b>`.
        for (x, y) in lifes.iter_mut().zip(slots).filter(|(x, y)| **x == UNKNOWN || **y < BOUND) {
            *x = *y;
        }
        // `F::Output` with `F: FnOnce() -> T` is what `T` stands for.
        let certain = |p: &Pat| !p.l.iter().any(|x| matches!(slot(*x), Slot::Region(BOUND..) | Slot::Proj(_)));
        let is = sig
            .as_ref()
            .and_then(|c| self.item_said(&c.asks, it, &of))
            .map(|x| x.1)
            .filter(|x| certain(&x.1));
        if let Some(l) = is
            .and_then(|x| self.put_in(s, &x.1, own, parts, args))
            .filter(|l| l.len() == n as usize && !l.contains(&UNKNOWN))
        {
            s.lost.remove(at);
            return Some(l);
        }
        // Behind these stand the lifetimes in each type that the trait and the item are given. What is not known there
        // the bound says.
        let around = self.g.own_life_count(it) + self.g.trait_life_count(it);
        let mut behind = gat.get(around as usize..).unwrap_or(&[]);
        for (i, t) in of.into_iter().chain(more).enumerate() {
            let (p, with) = self.fx.in_slots(t, &mut behind, own);
            let Some(ty) = self.known_as(t, args) else { return none };
            // The bound first: to look up `Self::Item` without its lifetimes would be undecided.
            let said = ask.as_ref().filter(|_| with[own.len()..].contains(&UNKNOWN));
            let said = said.and_then(|a| a.args.get(i.wrapping_sub(1)));
            let said = said.filter(|p| !p.l.iter().any(|x| *x > BOUND && x & PARAM == 0));
            let said = said.cloned().and_then(|p| self.put_in(s, &p, own, parts, args));
            let said = said.filter(|l| l.len() == self.slots(ty) as usize);
            let Some(x) = said.or_else(|| self.put_in(s, &p, &with, parts, args)) else {
                return none;
            };
            l.push(Full { ty, l: x.into_iter().map(|x| one(s, x)).collect() });
        }
        // It is still not known what it is. An impl may say that `<&&T as Tr>::Of` is `<&T as Tr>::Of`.
        let still = mods(whole) == 0
            && matches!(self.g.itself(whole), Some(Tk::Proj(x, a)) if x == it
                && self.types_given(it, a).eq(l.iter().map(|x| x.ty)));
        let mut r = if still {
            // As `G::opened` counts them.
            let own = self.g.own_life_count(it) as usize;
            let around = own + self.g.trait_life_count(it) as usize;
            let mut r = gat.to_vec();
            r.resize(around, UNKNOWN);
            for (x, y) in r[own..].iter_mut().zip(&lifes).filter(|(_, y)| **y != UNKNOWN) {
                *x = *y;
            }
            if n as usize > around {
                r.extend(l.iter().flat_map(|x| x.l.iter().copied()));
            }
            Some(r)
        } else {
            self.project(s, it, &lifes, gat, &l)
        };
        for x in r.iter_mut().flatten() {
            *x = any.iter().find(|y| y.1 == *x).map_or(*x, |y| y.0);
        }
        match r {
            Some(r) if r.len() == n as usize => {
                // The text of the item had a lifetime there that is not known here.
                if still || self.all_told(whole, &r) {
                    s.lost.remove(at);
                }
                Some(r)
            }
            _ => none,
        }
    }
    /// The types in the arguments `a` of the associated type `it`: those of its trait, then its own.
    fn types_given(&self, it: ATyId, a: Ty) -> impl Iterator<Item = Ty> {
        let g = self.g;
        let (a, more) = match g.atys[it].np {
            0 => (a, vec![]),
            _ => {
                let l = g.tuple_of(a);
                (l[0], g.tuple_of(l[1]).to_vec())
            }
        };
        let of = g.trargs(g.trait_of(it), &a).to_vec();
        of.into_iter().chain(more)
    }
    /// Are all of these lifetimes of type `ty` known? In an `impl Tr` some are left open, and only the first one
    /// counts: see `captured_by`.
    fn all_told(&self, ty: Ty, l: &[u32]) -> bool {
        if !l.contains(&UNKNOWN) {
            return true;
        }
        let mut hidden = vec![];
        self.opaques_in(ty, &mut 0, &mut hidden);
        let open = |i: usize| hidden.iter().any(|(at, n, _)| (at + 1..at + n).contains(&i));
        l.iter().enumerate().all(|(i, x)| *x != UNKNOWN || open(i))
    }
    /// The slots of the associated type `it`, with the lifetimes `gat` of its own, that the impl for these types gives.
    fn project(&mut self, s: &mut Lives, it: ATyId, lifes: &[u32], gat: &[u32], of: &[Full]) -> Option<Vec<u32>> {
        // What an impl says has names of its own.
        let sig = self.given.take();
        let l = self.project_any(s, it, lifes, of);
        self.given = sig;
        let mut l = l?;
        for x in l.iter_mut().filter(|x| **x > BOUND && **x != UNKNOWN) {
            *x = gat.get((*x - BOUND - 1) as usize).copied().unwrap_or(UNKNOWN);
        }
        Some(l)
    }
    /// The same, with `BOUND + 1` and up for its own lifetimes.
    fn project_any(&mut self, s: &mut Lives, it: ATyId, lifes: &[u32], of: &[Full]) -> Option<Vec<u32>> {
        let g = self.g;
        let tr = g.trait_of(it);
        // What stands for the types in its own list.
        let (of, more) = of.split_at(of.len().min(g.traits[tr].np as usize));
        // What a bound here says of it.
        if let Some(sig) = s.sig.clone() {
            let name = g.atys[it].name;
            let mut asks: Vec<Ask> = sig.asks.iter().filter(|a| a.who == of[0].ty).cloned().collect();
            // Those that name it themselves come first.
            asks.sort_by_key(|a| !a.items.iter().any(|x| x.0 == name));
            asks.extend(self.plain_asks(of[0].ty));
            let below: Vec<&Ask> = self.below(&asks, tr).collect();
            if let Some((a, p)) = below.iter().find_map(|a| Some((a, self.fx.item_above(a, name, 0)?))) {
                // With `T: for<'a> Tr<&'a u8, Item = &'a u8>` it has the lifetime that the argument has.
                let args = a.args.iter().zip(of.get(1..).unwrap_or(&[])).flat_map(|(p, f)| {
                    let known = regions_of(p);
                    let same = if known.len() == f.l.len() { &f.l[..] } else { &[] };
                    known.into_iter().zip(same.to_vec())
                });
                let given: Vec<(u32, u32)> = a.lifes.iter().copied().zip(lifes.iter().copied()).chain(args).collect();
                let now = |x: u32| {
                    let known = given.iter().find(|y| y.0 == x && x > BOUND && x != UNKNOWN);
                    known.map_or(x, |y| y.1)
                };
                return Some(regions_of(&with_own(p, &of[0])).into_iter().map(now).collect());
            }
        }
        // `where &'a F: IntoIterator<Item = &'a Field>`
        if let Some(l) = self.item_of_whole(s, it, &of[0]) {
            return Some(l);
        }
        // The future of an `async` block gives what that gives, and a `gen` block what it yields. A coroutine has both.
        let gives = match g.kind(of[0].ty) {
            Tk::Closure(i, _) if mods(of[0].ty) == 0 => match g.clos[i].kind.get() {
                CloKind::Async => Some(La::FUTURE),
                CloKind::Gen => Some(La::ITERATOR),
                CloKind::AsyncGen => Some(La::AITER),
                _ => None,
            },
            _ => None,
        };
        if let Some(c) = s.clos.get(&of[0].ty).cloned() {
            if self.fx.tl.flows.contains(&c.own) && tr == self.fx.lang_tr(La::COROUTINE) {
                let i = it.behind(g.traits[tr].t0) as usize;
                return self.held(s, c.ret).and_then(|a| self.nth_part(&a, i)).map(|a| a.l.to_vec());
            }
        }
        if let (Some(of), Some(c)) = (gives, s.clos.get(&of[0].ty).cloned()) {
            if it == g.traits[self.fx.lang_tr(of)].t0 {
                return self.held(s, c.ret).map(|a| a.l.to_vec());
            }
        }
        if mods(of[0].ty) == 0 && self.is_opaque(of[0].ty) {
            if let Some(l) = self.hidden_item(s, it, &of[0]) {
                return Some(l);
            }
        }
        if let Some((_, l)) = self.object_items(&of[0]).into_iter().find(|x| x.0 == it) {
            return l.iter().all(|x| *x < BOUND).then_some(l);
        }
        if let Some(p) = self.object_ask(&of[0]).and_then(|a| self.fx.item_above(&a, g.atys[it].name, 0)) {
            return Some(regions_of(&p));
        }
        if let Some(l) = self.declared_item(s, it, lifes, &of[0]) {
            return Some(l);
        }
        if it == g.traits[FNONCE].t0 {
            if let Some(l) = self.gives(s, &of[0], of.get(1)?) {
                return Some(l);
            }
        }
        if tr == self.fx.lang_tr(La::POINTEE) {
            return self.metadata(s, of[0].clone());
        }
        let types: Vec<Ty> = of.iter().map(|x| x.ty).collect();
        let args = if types.len() == 1 {
            types[0]
        } else {
            g.intern_tuple(&types)
        };
        // `where Iter<'a, T>: Iterator<Item = &'a T>` here is less than what the impl for that type says.
        let (im, params) = self.fx.chosen(tr, args).or_else(|| {
            // Those that turned up in the body may still have its variables.
            let about = |b: &&Bound| match b.tr {
                _ if b.args.is_local() => false,
                x if x.is_trait() => g.trargs(x.expect_trait(), &b.args)[0] != types[0],
                x if x.as_operator().is_none() => {
                    let it = &g.atys[x.expect_item()];
                    it.np == 0 && {
                        let of = &g.tuple_of(b.args)[0];
                        !of.is_local() && g.trargs(it.of.peek().expect_trait(), of)[0] != types[0]
                    }
                }
                _ => false,
            };
            let env: Vec<Bound> = self.fx.env.iter().filter(about).copied().collect();
            self.fx
                .read(|fx| {
                    fx.reset();
                    fx.env = env;
                    fx.chosen(tr, args)
                })
                .flatten()
        })?;
        let head = self.fx.known_head(im)?;
        let mut same = vec![];
        let (mut own, mut parts) = self.matched(&head, &params, of, &mut same)?;
        // Those that only the trait is given, as `'d` of `impl<'d> Tr<'d> for u8`.
        for (x, y) in head.lifes.iter().zip(lifes) {
            if let Some(o) = own.get_mut((*x as usize).wrapping_sub(1)).filter(|o| **o == UNKNOWN) {
                *o = *y;
            }
        }
        self.deep += 1;
        self.by_bounds(s, im, &params, &mut own, &mut parts);
        self.deep -= 1;
        let Some((_, p)) = head.items.iter().find(|x| x.0 == g.atys[it].name) else {
            // The impl leaves it to the trait, which says it in its own terms.
            let p = self.fx.known_default_of_item(it).filter(|_| more.is_empty())?;
            let parts: Vec<&[u32]> = of.iter().map(|x| &x.l[..]).collect();
            self.deep += 1;
            let r = self.put_in(s, &p, lifes, &parts, &types);
            self.deep -= 1;
            return r;
        };
        let parts: Vec<&[u32]> = parts.iter().map(|x| &x[..]).chain(more.iter().map(|x| &x.l[..])).collect();
        let params: Vec<Ty> = params.into_iter().chain(more.iter().map(|x| x.ty)).collect();
        // `T::Inner` of `impl<'b, T: Follow<'b>> Follow<'b> for Skip<T>` has the lifetimes of that bound.
        if p.l.iter().any(|x| matches!(slot(*x), Slot::Proj(_))) {
            self.given = self
                .fx
                .known_needs(im)
                .map(|x| Sig { asks: x.asks.clone(), ..Default::default() }.into());
        }
        self.deep += 1;
        let r = self.put_in(s, p, &own, &parts, &params);
        self.deep -= 1;
        self.given = None;
        r
    }
    /// `<T as Pointee>::Metadata`: that of an object, which may be the last field, names the object.
    fn metadata(&mut self, s: &mut Lives, of: Full) -> Option<Vec<u32>> {
        let tail = self.tail(s, of)?;
        let object = mods(tail.ty) == 0 && matches!(self.g.itself(tail.ty), Some(Tk::Dyn(..)));
        Some(if object { tail.l.to_vec() } else { vec![] })
    }
    /// The last field of the last field .. of a value of this type.
    fn tail(&mut self, s: &mut Lives, mut of: Full) -> Option<Full> {
        let g = self.g;
        while mods(of.ty) == 0 {
            let (el, ty) = match g.kind(of.ty) {
                Tk::Tuple(..) => {
                    let l = g.tuple_of(of.ty);
                    (El::Field(PART | (l.len() as u32 - 1)), *l.last()?)
                }
                Tk::App(..) | Tk::Struct(_) => {
                    let a = g.adt(of.ty)?;
                    let Some(last) = a.nf.checked_sub(1) else { break };
                    let f = &g.fields[(a.f0 + last) as usize];
                    (El::Field(a.f0 + last), self.known_as(f.ty, &g.opened(of.ty).parts)?)
                }
                _ => break,
            };
            of = self.part(s, &of, el, ty)?;
        }
        Some(of)
    }
    /// `F::Output`: what a closure, a fn, a pointer to one or a parameter gives for this tuple of arguments.
    fn gives(&mut self, s: &mut Lives, f: &Full, tuple: &Full) -> Option<Vec<u32>> {
        let types = match (mods(tuple.ty), self.g.kind(tuple.ty)) {
            _ if tuple.ty == t::UNIT => vec![],
            (0, Tk::Tuple(..)) => self.g.tuple_of(tuple.ty).to_vec(),
            _ => return None,
        };
        let given: Vec<Option<Full>> = types
            .iter()
            .zip(self.segments(tuple).1)
            .map(|(t, l)| Some(Full { ty: *t, l: l.into() }))
            .collect();
        let f = self.behind_refs(f.clone());
        if let Some(c) = s.clos.get(&f.ty).cloned() {
            return self.closure_gives(s, &c, &mut |_, _, i| given.get(i)?.clone());
        }
        // `fn bar<T: FnOnce<()>>(t: T, x: T::Output) -> T::Output` with a `fn foo<'a>() -> &'a u8`: the same `'a` in
        // both.
        if let Some((.., l)) = s.gave.iter().find(|x| x.0 == f.ty && x.1 == tuple.l) {
            return Some(l.clone());
        }
        if let Some(r) = self.item_gives(s, f.ty, &given) {
            s.gave.push((f.ty, tuple.l.clone(), r.l.to_vec()));
            return Some(r.l.to_vec());
        }
        self.pointer_gives(s, &f, &given)
    }
    /// What runs if `f` is called: `map(&f)` calls the same closure or parameter as `map(f)`, and so does a `Box`.
    fn behind_refs(&self, mut f: Full) -> Full {
        loop {
            let ty = match mods(f.ty) {
                0 if self.g.is_box(f.ty) => self.g.opened(f.ty).parts[0],
                0 => return f,
                _ => match self.g.deref(f.ty) {
                    (..=MUTREF, ty) => ty,
                    _ => return f,
                },
            };
            let l = self.segments(&f).1.first().map_or(Rc::default(), |l| Rc::from(*l));
            f = Full { ty, l };
        }
    }
    /// The lifetimes that the text of the associated type `of` may name: those of its trait, then its own.
    fn around_item(&mut self, s: &Lives, of: &Full) -> Vec<u32> {
        let g = self.g;
        let Tk::Proj(me, args) = g.kind(of.ty) else {
            return vec![];
        };
        let tr = g.trait_of(me);
        let n = g.lifes_of(g.traits[tr].lt).len();
        let own = of.l.get(..g.own_life_count(me) as usize).unwrap_or(&[]);
        let mut l = of.l.get(own.len()..own.len() + n).unwrap_or(&[]).to_vec();
        if l.contains(&UNKNOWN) && g.atys[me].np == 0 {
            let who = g.trargs(tr, &args)[0];
            let slots = self.slots(who) as usize;
            let behind = of.l.get(own.len() + n..own.len() + n + slots).unwrap_or(&[]);
            let asks = s.sig.iter().flat_map(|x| &x.asks).filter(|a| a.who == who && a.tr == tr);
            l = match asks.map(|a| &a.lifes).next() {
                Some(l) => l.iter().map(|x| if *x < BOUND { *x } else { UNKNOWN }).collect(),
                None if behind.len() == slots => self
                    .declared_ask(s, &Full { ty: who, l: behind.into() }, tr)
                    .map_or(vec![], |a| a.lifes),
                None => vec![],
            };
        }
        l.resize(n, UNKNOWN);
        l.extend(own);
        l
    }
    /// What its trait says of the associated type `of`, as `type Node<'a>: Tr<'a>`, if that is only said once.
    fn declared_ask(&mut self, s: &Lives, of: &Full, tr: TraitId) -> Option<Ask> {
        let g = self.g;
        let Tk::Proj(me, _) = (if mods(of.ty) == 0 { g.kind(of.ty) } else { Tk::Prim }) else {
            return None;
        };
        if g.is_hidden(me) || g.traits[tr].np > 1 || g.traits[tr].lt == 0 {
            return None;
        }
        let known = self.fx.known_item(me)?;
        let itself = self.fx.item_itself(me);
        let mut asks = known.iter().filter(|a| a.who == itself && a.tr == tr);
        let (Some(ask), None) = (asks.next(), asks.next()) else {
            return None;
        };
        let around = self.around_item(s, of);
        let mut ask = ask.clone();
        for x in ask.lifes.iter_mut().filter(|x| **x != STATIC && **x < BOUND) {
            *x = around.get(*x as usize - 1).copied().unwrap_or(UNKNOWN);
        }
        Some(ask)
    }
    /// The associated type `it` of an associated type, if the trait of that says what it is, as in `type IntoIter:
    /// Iterator<Item = Self::Item>`.
    fn declared_item(&mut self, s: &mut Lives, it: ATyId, lifes: &[u32], of: &Full) -> Option<Vec<u32>> {
        let g = self.g;
        let (0, Tk::Proj(me, args)) = (mods(of.ty), g.kind(of.ty)) else {
            return None;
        };
        let x = &g.atys[me];
        if x.np != 0 || self.deep > ITEMS_DEEP {
            return None;
        }
        let name = g.atys[it].name;
        let bounds = g.bounds.slice(x.b0 as usize, x.nb as usize);
        let (any, mut p, t) = match bounds.iter().find(|b| b.tr == Asks::item(it)) {
            Some(b) => {
                let t = g.tuple_of(b.args)[1];
                let itself = self.fx.item_itself(me);
                let said = self.fx.known_item(me).and_then(|l| {
                    let mut items = l
                        .iter()
                        .filter(|a| a.who == itself)
                        .flat_map(|a| a.items.iter().map(move |x| (a, x)));
                    items.find(|(_, x)| x.0 == name).map(|(a, x)| (a.lifes.clone(), x.1.clone()))
                });
                let (any, said) = said.unzip();
                let p = said.unwrap_or_else(|| {
                    let mut p = Pat::default();
                    self.fx.unknown(t, &mut p.l, &mut p.tys);
                    p
                });
                (any, p, t)
            }
            // `type Parts<'a>: Parts<'a>` with `trait Parts<'a>: Iterator<Item = Self::Part>`.
            None => (None, self.item_of_supers(me, name)?, of.ty),
        };
        if p.l.contains(&UNKNOWN) {
            s.lose([of.ty, t]);
        }
        let args = g.trargs(x.of.peek().expect_trait(), &args).to_vec();
        let lost = s.lost.len();
        let (mut own, mut parts) = self.given_to(s, x.of.peek().expect_trait(), &args);
        // Behind the lifetimes of the trait come its own, and then what an `impl Trait` in `Self` has captured.
        let n = g.own_life_count(me) as usize;
        let around = self.around_item(s, of);
        own.resize(around.len() - n, UNKNOWN);
        for (x, y) in own.iter_mut().zip(&around).filter(|x| *x.0 == UNKNOWN) {
            *x = *y;
        }
        own.extend(of.l.get(..n)?);
        // Those of `type Item: for<'a> Tr<'a, Of = Self::Lent<'a>>` are the ones that `Tr` is given here.
        for (x, y) in any.iter().flatten().zip(lifes).filter(|(x, _)| **x != UNKNOWN) {
            // `trait Node<'a> { type Object: Object<'a, Node = Self::Of<'a>>; }`: it is that of the trait around it.
            if *x < BOUND {
                if let Some(z) = own.get_mut((*x as usize).wrapping_sub(1)).filter(|z| **z == UNKNOWN) {
                    *z = *y;
                }
                continue;
            }
            own.push(*y);
            for z in p.l.iter_mut().filter(|z| *z == x) {
                *z = own.len() as u32;
            }
        }
        let mut at = n + g.trait_life_count(me) as usize;
        if of.l.len() > at {
            s.lost.truncate(lost);
            parts = args
                .iter()
                .map(|t| {
                    let n = self.slots(*t) as usize;
                    at += n;
                    of.l.get(at - n..at).map(<[u32]>::to_vec)
                })
                .collect::<Option<_>>()?;
        }
        let parts: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
        self.deep += 1;
        let r = self.put_in(s, &p, &own, &parts, &args);
        self.deep -= 1;
        r
    }
    /// What a trait above one that the associated type `me` has says of its item `name`: in terms of the lifetimes
    /// around `me`, then its own.
    fn item_of_supers(&mut self, me: ATyId, name: u32) -> Option<Pat> {
        let g = self.g;
        let asks = self.fx.known_item(me)?;
        let tr = g.trait_of(me);
        let who = self.fx.item_itself(me);
        let mut own = asks.iter().filter(|a| a.who == who);
        let mut p = own.find_map(|a| self.fx.item_above(a, name, 0))?;
        let around = g.lifes_of(g.traits[tr].lt).len() as u32;
        let own: Vec<u32> = (around + 1..).take(g.own_life_count(me) as usize).chain(1..=around).collect();
        for i in 0..p.l.len() {
            let Slot::Proj(j) = slot(p.l[i]) else { continue };
            // `Self::Part` has the lifetimes of `Self`, if none of its own.
            let is_of_who = match g.kind(p.tys[j as usize]) {
                Tk::Proj(x, args) => g.own_life_count(x) == 0 && g.trargs(g.trait_of(x), &args) == [who],
                _ => false,
            };
            if is_of_who || p.tys[j as usize] == who {
                let at = match g.kind(p.tys[j as usize]) {
                    Tk::Proj(x, _) if is_of_who => i + 1 + g.trait_life_count(x) as usize,
                    _ => i + 1,
                };
                p.l.get_mut(at..at + own.len())?.copy_from_slice(&own);
            }
        }
        Some(p)
    }
    /// The lifetimes in the associated type `t` that the bounds of the signature tell: those that its trait is given.
    fn slots_of_item(&mut self, s: &mut Lives, t: Ty) -> Option<Vec<u32>> {
        let g = self.g;
        let (0, Tk::Proj(it, args)) = (mods(t), g.kind(t)) else {
            return None;
        };
        if g.is_hidden(it) || g.atys[it].np != 0 || g.own_life_count(it) != 0 {
            return None;
        }
        let tr = g.trait_of(it);
        let args = g.trargs(tr, &args).to_vec();
        let (own, parts) = self.given_to(s, tr, &args);
        Some(own.into_iter().chain(parts.into_iter().flatten()).collect())
    }
    /// The lifetimes of the trait `tr`, and those in its arguments: a type that holds an associated type of it has no
    /// slots for them, so it is what the bound here says.
    fn given_to(&mut self, s: &mut Lives, tr: TraitId, args: &[Ty]) -> (Vec<u32>, Vec<Vec<u32>>) {
        let known = |l: &[u32]| -> Vec<u32> { l.iter().map(|x| if *x > BOUND { UNKNOWN } else { *x }).collect() };
        let sig = s.sig.clone();
        let ask = sig
            .as_ref()
            .and_then(|c| c.asks.iter().find(|a| a.who == args[0] && a.tr == tr));
        // Or the trait of an associated type says it: `<D as Dc<'d>>::Seq` with `type Seq: Sd<'d>`.
        let declared = match (&sig, ask) {
            (Some(c), None) => self.fx.declared_among(&c.asks, args[0]).into_iter().find(|a| a.tr == tr),
            _ => None,
        };
        let of_item = declared.as_ref().and_then(|_| self.slots_of_item(s, args[0]));
        let ask = ask.or(declared.as_ref());
        let own = ask.map_or(vec![], |a| known(&a.lifes));
        // `where &'a F: IntoIterator`: it is that lifetime, if there is only one such bound.
        let mut whole = sig.iter().flat_map(|c| &c.whole).filter(|a| a.who == args[0] && a.tr == tr);
        let me = whole.next().filter(|_| whole.next().is_none()).map(|a| known(&a.own));
        let parts = args
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let n = self.slots(*t) as usize;
                let said = ask
                    .and_then(|a| a.args.get(i.wrapping_sub(1)))
                    .map(|p| known(&regions_of(p)))
                    .or_else(|| me.clone().or(of_item.clone()).filter(|l| i == 0 && !l.contains(&UNKNOWN)))
                    .filter(|l| l.len() == n);
                if n == 0 {
                    vec![]
                } else {
                    said.unwrap_or_else(|| {
                        s.lose([*t, Ty::NONE]);
                        vec![UNKNOWN; n]
                    })
                }
            })
            .collect();
        (own, parts)
    }
    /// If it is an object: the associated types that are written in its type, and their slots.
    fn object_items(&self, x: &Full) -> Vec<(ATyId, Vec<u32>)> {
        let Some(Tk::Dyn(d, l, _)) = self.g.itself(x.ty) else {
            return vec![];
        };
        let (items, types) = (self.g.shape(d).1, self.g.tuple_of(l));
        let mut at = self.g.opened(x.ty).n as usize;
        let mut slots = |t: &Ty| {
            let n = self.slots(*t) as usize;
            at += n;
            x.l.get(at - n..at).unwrap_or(&[]).to_vec()
        };
        let all: Vec<Vec<u32>> = types.iter().map(&mut slots).collect();
        items
            .iter()
            .copied()
            .zip(all.into_iter().skip(types.len() - items.len()))
            .collect()
    }
    /// What an `impl Tr<..>` in the result of a fn says of `tr`, as a bound on it or on its `Item`, as `impl
    /// Iterator<Item: Tr<'a>>`.
    fn hidden_ask(&mut self, s: &mut Lives, x: &Full, tr: TraitId) -> Option<Ask> {
        let g = self.g;
        if g.traits[tr].np < 2 && g.traits[tr].lt == 0 || mods(x.ty) != 0 {
            return None;
        }
        let whole = x;
        // `impl Iterator<Item: Iterator<Item: Tr<'a>>>`
        let (mut of, mut items) = (x.ty, vec![]);
        while !self.is_opaque(of) {
            let Some(Tk::Proj(it, a)) = g.itself(of) else {
                return None;
            };
            if g.atys[it].np != 0 || g.traits[g.trait_of(it)].np != 1 {
                return None;
            }
            items.push(it);
            of = a;
        }
        if self.slots(of) as usize != x.l.len() {
            return None;
        }
        let who = items.iter().rfold(ITSELF, |t, it| g.intern(Tk::Proj(*it, t)));
        let x = Full { ty: of, l: x.l.clone() };
        let x = &x;
        let Some(Tk::Proj(me, args)) = g.itself(x.ty) else {
            return None;
        };
        let by = g.fn_that_hides(me)?;
        let sig = self.fx.known_sig(by)?;
        let mut asks = self.fx.asks_at(me, by, &sig);
        asks.retain(|a| a.who == who);
        let ask = self.below(&asks, tr).next()?.clone();
        // What it captures has one slot, so which lifetime is meant is known if there is just one.
        let (own, parts) = self.segments(x);
        let one = vec![if sig.n == 2 { own[0] } else { BOUND }; sig.n as usize - 1];
        let args_of = g.hidden_args(me, args);
        let mut put = |p: &Pat| {
            let l = self.put_in(s, p, &one, &parts, &args_of)?;
            Some(Pat { l, ..Default::default() })
        };
        let args = ask.args.iter().map(&mut put).collect::<Option<_>>()?;
        let lifes = put(&Pat { l: ask.lifes.clone(), ..Default::default() })?.l;
        let types = ask.types.iter().map(|t| self.known_as(*t, &args_of)).collect::<Option<_>>()?;
        Some(Ask {
            who: whole.ty,
            tr: ask.tr,
            lifes,
            types,
            args,
            items: vec![],
            sugar: vec![],
            own: vec![],
            said: None,
            of_items: vec![],
        })
    }
    /// The trait of an object as a bound on it.
    fn object_ask(&mut self, x: &Full) -> Option<Ask> {
        if mods(x.ty) != 0 || !matches!(self.g.itself(x.ty), Some(Tk::Dyn(..))) {
            return None;
        }
        let tr = self.g.dyn_ref(x.ty, x.ty)?;
        let types = self.g.trargs(tr.tr.expect_trait(), &tr.args)[1..].to_vec();
        // Its own lifetime comes first, then those of the trait.
        let mut at = self.g.opened(x.ty).n as usize;
        let lifes = x.l.get(1..at)?.to_vec();
        let args = types
            .iter()
            .map(|t| {
                let n = self.slots(*t) as usize;
                at += n;
                Some(Pat { l: x.l.get(at - n..at)?.to_vec(), ..Default::default() })
            })
            .collect::<Option<_>>()?;
        Some(Ask {
            who: x.ty,
            tr: tr.tr.expect_trait(),
            lifes,
            types,
            args,
            items: vec![],
            sugar: vec![],
            own: vec![],
            said: None,
            of_items: vec![],
        })
    }
    /// A value of type `a` becomes the object `b`: the associated types that this names are those of `a`. `a` becomes
    /// the object `b`: it has to have its trait for these lifetimes. What binds one, as `dyn for<'a> Tr<'a>`, is left
    /// to `items_become`.
    fn has_trait_of(&mut self, s: &mut Lives, a: &Full, b: &Full, tk: u32) {
        let Some(ask) = self.object_ask(b).filter(|x| !is_fn_trait(x.tr)) else {
            return;
        };
        if ask.lifes.iter().chain(ask.args.iter().flat_map(|p| &p.l)).any(|x| *x >= BOUND) {
            return;
        }
        let args = ask.types.iter().zip(&ask.args).map(|(t, p)| Full { ty: *t, l: p.l[..].into() });
        let of: Vec<Full> = std::iter::once(a.clone()).chain(args).collect();
        self.required(s, ask.tr, &ask.lifes, &of, tk);
    }
    fn items_become(&mut self, s: &mut Lives, a: &Full, b: &Full, tk: u32) {
        let Some(tr) = self.g.dyn_ref(b.ty, b.ty) else { return };
        if is_fn_trait(tr.tr) || tr.args != b.ty || self.deep > 4 {
            return;
        }
        // `dyn for<'a> Tr<'a, Item = &'a u8>`: that is asked of `a` for any `'a`.
        let b = self.numbered(b);
        let items: Vec<(ATyId, Vec<u32>)> = self.object_items(&b);
        let lifes = self.object_ask(&b).map_or(vec![], |x| x.lifes);
        let of = items.iter().map(|x| Full { ty: Ty::NONE, l: x.1[..].into() }).collect();
        let mut asked = general::Asked { tr: tr.tr.as_trait(), lifes, of };
        let (start, first) = (s.edges.len(), s.placed.len());
        general::place(s, &mut asked, tk);
        let placed = first..s.placed.len();
        if !placed.is_empty() {
            if let Some(here) = s.sig.clone() {
                let lifes = asked.lifes.clone();
                self.by_impl(s, &here, &general::Asked { tr: tr.tr.as_trait(), lifes, of: vec![a.clone()] }, tk, 0);
            }
        }
        self.items_are(s, a, tr.tr.expect_trait(), &items, &asked, tk);
        for i in placed {
            general::reach_back(s, i, start, &[]);
        }
    }
    /// The associated types `items` of `a` have the lifetimes in `asked`.
    fn items_are(
        &mut self,
        s: &mut Lives,
        a: &Full,
        tr: TraitId,
        items: &[(ATyId, Vec<u32>)],
        asked: &general::Asked,
        tk: u32,
    ) {
        for ((it, _), to) in items.iter().zip(&asked.of) {
            let (it, to) = (*it, &to.l);
            if to.is_empty() || !self.g.atys[it].of.peek().is_trait(tr) {
                continue;
            }
            let Some(from) = self.project(s, it, &asked.lifes, &[], std::slice::from_ref(a)) else {
                s.lose([Ty::NONE; 2]);
                continue;
            };
            // Without lifetimes it is anything, also an `impl Trait`.
            if from.is_empty() {
                continue;
            }
            if from.len() != to.len() {
                s.lose([Ty::NONE; 2]);
                continue;
            }
            for (x, y) in from.iter().zip(to.iter()) {
                s.edge(*x, *y, tk, Why::Cast);
                s.edge(*y, *x, tk, Why::Cast);
            }
        }
    }
    /// These types have to have the trait. As with rustc a bound here goes before an impl, also where that would take
    /// more: `where (): Tr<'a>` beside an `impl Tr<'static> for ()`.
    fn has_trait(&mut self, s: &mut Lives, here: &Sig, tr: TraitId, lifes: &[u32], of: &[Full], tk: u32) {
        if !self.by_ask(s, here, tr, lifes, of, tk) {
            self.required(s, tr, lifes, of, tk);
        }
    }
    /// The impl of `tr` for these types is asked for: what it takes for the same type or lifetime has to be the same.
    fn required(&mut self, s: &mut Lives, tr: TraitId, lifes: &[u32], of: &[Full], tk: u32) {
        // Those that a closure takes and gives are not in its type.
        let hold = |x: &Full| x.l.len() + s.clos.contains_key(&x.ty) as usize;
        if lifes.len() + of.iter().map(hold).sum::<usize>() > 0 {
            self.impl_asks(s, tr, lifes, of, tk);
        }
    }
    /// The same if there is one lifetime, which may have to be `'static`.
    pub(super) fn impl_asks(&mut self, s: &mut Lives, tr: TraitId, lifes: &[u32], of: &[Full], tk: u32) {
        let g = self.g;
        let types: Vec<Ty> = of.iter().map(|x| x.ty).collect();
        let args = if types.len() == 1 {
            types[0]
        } else {
            g.intern_tuple(&types)
        };
        let Some((im, params)) = self.fx.chosen(tr, args) else {
            return;
        };
        let Some(head) = self.fx.known_head(im) else {
            return s.lose([args, Ty::NONE]);
        };
        let mut same = vec![];
        let Some((mut own, mut parts)) = self.matched(&head, &params, of, &mut same) else {
            return s.lose([args, Ty::NONE]);
        };
        for (x, y) in head.lifes.iter().zip(lifes).filter(|x| *x.1 != UNKNOWN) {
            match own.get_mut((*x as usize).wrapping_sub(1)) {
                Some(o) if *o == UNKNOWN => *o = *y,
                Some(o) => same.push((*o, *y)),
                None if *x == STATIC => same.push((STATIC, *y)),
                None => {}
            }
        }
        // What is any lifetime is seen to by `general`.
        for (a, b) in same.into_iter().filter(|x| !is_own(x.0) && !is_own(x.1)) {
            s.edge(a, b, tk, Why::Predicate);
            s.edge(b, a, tk, Why::Predicate);
        }
        if self.deep > 4 {
            return;
        }
        self.deep += 1;
        self.by_bounds(s, im, &params, &mut own, &mut parts);
        // Any lifetime will do for `'a` of `impl<'a, K: Key, R: Borrow<K::Of<'a>>> Tr<K> for Range<R>`.
        let named: Vec<u32> = head
            .args
            .iter()
            .flat_map(regions_of)
            .chain(head.lifes.iter().copied())
            .collect();
        for (i, x) in own.iter_mut().enumerate() {
            if *x == UNKNOWN && !named.contains(&(i as u32 + 1)) {
                *x = s.fresh();
            }
        }
        // Nor does anybody say which one an own parameter has that is told by no other.
        for x in parts.iter_mut().flatten().filter(|x| **x == UNKNOWN) {
            *x = s.fresh();
        }
        self.impl_bounds(s, im, &params, &own, &parts, tk);
        self.deep -= 1;
    }
    /// What the lifetimes and the parameters of an impl stand for, for these arguments of its trait. `same`: two that
    /// stand for the same one.
    pub(super) fn matched(
        &mut self,
        head: &Head,
        params: &[Ty],
        of: &[Full],
        same: &mut Vec<(u32, u32)>,
    ) -> Option<(Vec<u32>, Vec<Vec<u32>>)> {
        let mut own = vec![UNKNOWN; head.n as usize];
        let mut put = |at: &mut u32, x: u32| {
            if *at == UNKNOWN {
                *at = x
            } else if x != *at {
                same.push((*at, x))
            }
        };
        let mut parts: Vec<Vec<u32>> = params.iter().map(|t| vec![UNKNOWN; self.slots(*t) as usize]).collect();
        for (p, f) in head.args.iter().zip(of) {
            let (mut at, mut own_ones) = (0, 0);
            for x in &p.l {
                // Those of `T::Item<'a>` have been counted with it.
                if own_ones != 0 {
                    own_ones -= 1;
                    continue;
                }
                match slot(*x) {
                    Slot::Region(i) => {
                        let y = *f.l.get(at)?;
                        if i == STATIC {
                            put(&mut { STATIC }, y);
                        } else if let Some(o) = own.get_mut((i as usize).wrapping_sub(1)) {
                            put(o, y);
                        }
                        at += 1;
                    }
                    Slot::Param(i) => {
                        let q = parts.get_mut(i as usize)?;
                        let n = q.len();
                        for (q, x) in q.iter_mut().zip(f.l.get(at..at + n)?) {
                            put(q, *x);
                        }
                        at += n;
                    }
                    Slot::Proj(i) => {
                        let t = self.known_as(p.tys[i as usize], params)?;
                        at += self.slots(t) as usize;
                        own_ones = self.g.opened(p.tys[i as usize]).n;
                    }
                }
            }
            if at != f.l.len() {
                return None;
            }
        }
        Some((own, parts))
    }
    /// Parameters of impl `im` that only its bounds tell, as `B` of `impl<B, I: Iterator, F: FnMut(I::Item) -> B>
    /// Iterator for Map<I, F>`.
    pub(super) fn by_bounds(
        &mut self,
        s: &mut Lives,
        im: TImplId,
        params: &[Ty],
        own: &mut [u32],
        parts: &mut [Vec<u32>],
    ) {
        let g = self.g;
        // The last one of `own` is not in use: see `Head::n`.
        let lifes_open = own.split_last().is_some_and(|(_, l)| l.contains(&UNKNOWN));
        if self.deep > ITEMS_DEEP || !lifes_open && !parts.iter().any(|p| p.contains(&UNKNOWN)) {
            return;
        }
        let x = &g.timpls[im];
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            if b.tr.as_item().is_none() {
                continue;
            }
            let it = b.tr.expect_item();
            let l = g.tuple_of(b.args);
            let (of, is) = (l[0], l[1]);
            // `Option<B>` in the bound of `FilterMap` tells `B`, too.
            let mut to = Pat::default();
            self.fx.unknown(is, &mut to.l, &mut to.tys);
            let tr = g.trait_of(it);
            let types = g.trargs(tr, &of);
            // Only the text names lifetimes: `impl<'a, I: Iterator<Item = &'a u8>>`, `T: Tr<'a, Item = C>`.
            let needs = if lifes_open && to.l.contains(&UNKNOWN) || g.traits[tr].lt != 0 {
                self.fx.known_needs(im)
            } else {
                None
            };
            let ask = needs.iter().flat_map(|n| &n.asks);
            let ask = ask.filter(|a| a.who == types[0] && a.tr == tr && a.types == types[1..]);
            let name = g.atys[it].name;
            let ask = ask
                .into_iter()
                .find_map(|a| Some((a, &a.items.iter().find(|x| x.0 == name)?.1)));
            if let Some((_, p)) = ask.filter(|x| x.1.l.len() == to.l.len()) {
                to = p.clone();
            }
            let lifes: Vec<u32> = ask.map_or(vec![], |(a, _)| a.lifes.iter().map(|x| in_impl(*x, own)).collect());
            let open = |x: &u32| match slot(*x) {
                Slot::Param(i) => parts.get(i as usize).is_some_and(|p| p.contains(&UNKNOWN)),
                Slot::Region(x) => x != STATIC && x < BOUND && in_impl(x, own) == UNKNOWN,
                Slot::Proj(_) => false,
            };
            if !to.l.iter().any(open) || g.atys[it].np != 0 {
                continue;
            }
            let of = g.trargs(g.trait_of(it), &of).to_vec();
            let found = if it == g.traits[FNONCE].t0 {
                let i = of[0].param_number() as usize;
                let Some(ty) = params.get(i) else { continue };
                let f = self.behind_refs(Full { ty: *ty, l: parts[i][..].into() });
                let c = s.clos.get(&f.ty).cloned();
                let l = match of.get(1) {
                    Some(t) if mods(*t) == 0 => match g.tys[*t] {
                        Tk::Tuple(..) => g.tuple_of(*t).to_vec(),
                        _ => vec![],
                    },
                    _ => vec![],
                };
                if let Some(c) = c {
                    self.result_of(s, &c, &l, own, parts, params)
                } else {
                    let now: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
                    // `F: FnOnce(&'a A) -> B` with an `'a` of the impl; those of a `for<'a>` are not known.
                    let needs = l.iter().any(|t| self.slots(*t) != 0).then(|| self.fx.known_needs(im)).flatten();
                    let mut told = needs.iter().flat_map(|n| &n.asks);
                    let told = told.find(|a| a.who == of[0] && is_fn_trait(a.tr) && a.args.len() == l.len());
                    let given: Vec<_> = l
                        .iter()
                        .enumerate()
                        .map(|(i, t)| {
                            let mut p = Pat::default();
                            self.fx.unknown(*t, &mut p.l, &mut p.tys);
                            if let Some(q) = told.map(|a| &a.args[i]).filter(|q| q.l.len() == p.l.len()) {
                                p = q.clone();
                                p.l.iter_mut().filter(|x| lay::is_bound(**x)).for_each(|x| *x = UNKNOWN);
                            }
                            self.asked(s, &p, *t, own, &now, params)
                        })
                        .collect();
                    self.item_gives(s, f.ty, &given)
                        .map(|r| r.l.to_vec())
                        .or_else(|| self.pointer_gives(s, &f, &given))
                }
            } else {
                let now: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
                let of: Option<Vec<Full>> = of
                    .into_iter()
                    .map(|t| {
                        let mut p = Pat::default();
                        self.fx.unknown(t, &mut p.l, &mut p.tys);
                        self.asked(s, &p, t, own, &now, params)
                    })
                    .collect();
                of.and_then(|of| self.project(s, it, &lifes, &[], &of))
            };
            if let Some(l) = found {
                taken(&to, &l, own, parts);
            }
        }
    }
    /// What the pointer to a fn, the object, the `impl Fn(..)` or the parameter `f` gives for these arguments.
    fn pointer_gives(&mut self, s: &mut Lives, f: &Full, given: &[Option<Full>]) -> Option<Vec<u32>> {
        let sig = s.sig.clone();
        let ask = sig
            .as_ref()
            .and_then(|c| c.asks.iter().find(|a| a.who == f.ty && is_fn_trait(a.tr)));
        let (takes, ret): (Vec<Option<Full>>, Vec<u32>) = match ask {
            Some(ask) => {
                let types = self.asks_of(f.ty);
                let l = ask.args.iter().zip(types).map(|(p, t)| self.said(p, t)).collect();
                let regions = |p: &Pat| p.l.iter().copied().filter(|x| matches!(slot(*x), Slot::Region(_))).collect();
                (l, regions(&ask.items.first()?.1))
            }
            None => {
                let (l, ret) = self.fn_type(f).or_else(|| self.opaque_fn(s, f))?;
                (l, ret?.l.to_vec())
            }
        };
        let mut any: HashMap<u32, u32> = HashMap::default();
        for (a, b) in takes.iter().zip(given) {
            if let (Some(a), Some(b)) = (a, b) {
                for (x, y) in a.l.iter().zip(b.l.iter()) {
                    if *x > BOUND {
                        any.entry(*x).or_insert(*y);
                    }
                }
            }
        }
        Some(
            ret.into_iter()
                .map(|x: u32| {
                    if x > BOUND {
                        any.get(&x).copied().unwrap_or(UNKNOWN)
                    } else {
                        x
                    }
                })
                .collect(),
        )
    }
    /// What the fn item of type `t` gives for these arguments.
    fn item_gives(&mut self, s: &mut Lives, t: Ty, given: &[Option<Full>]) -> Option<Full> {
        if mods(t) != 0 || t.is_local() {
            return None;
        }
        let Some(Tk::FnDef(f, a)) = self.g.itself(t) else {
            return None;
        };
        let fun = &self.g.fns[f];
        let sig = self.fx.known_sig(f)?;
        // What an `impl Trait` in it captures is not in its type.
        if sig.hides.is_none() && sig.out.is_none() && self.about(fun.ret) & (LIVES | OPEN) == 0 {
            return None;
        }
        let args = if a == t::UNIT {
            vec![]
        } else {
            self.g.tuple_of(a).to_vec()
        };
        let mut own = vec![UNKNOWN; sig.n as usize - 1];
        let mut parts: Vec<Vec<u32>> = args.iter().map(|t| vec![UNKNOWN; self.slots(*t) as usize]).collect();
        let put = |to: &mut u32, x: u32| {
            if *to == UNKNOWN {
                *to = x;
            }
        };
        for (p, a) in sig.params.iter().zip(given) {
            let Some(a) = a else { continue };
            let mut at = 0;
            for x in &p.l {
                let n = match slot(*x) {
                    Slot::Region(i) => {
                        if let (Some(o), Some(y)) = (own.get_mut((i as usize).wrapping_sub(1)), a.l.get(at)) {
                            put(o, *y);
                        }
                        1
                    }
                    Slot::Param(i) => {
                        let Some(q) = parts.get_mut(i as usize) else { break };
                        for (q, y) in q.iter_mut().zip(a.l.get(at..).unwrap_or(&[])) {
                            put(q, *y);
                        }
                        q.len()
                    }
                    Slot::Proj(_) => break,
                };
                at += n;
            }
        }
        // `Into::into` for an `impl Into<&'a str>`, and `Tr::get` with `fn get(self) -> &'p T` in a `trait Tr<'p, T>`:
        // what the bound or the impl says of the rest.
        let rest = own.iter().chain(parts.iter().flatten()).any(|x| *x == UNKNOWN);
        if let Some(tr) = fun.of_trait().filter(|_| rest) {
            for x in own.iter_mut().chain(parts.iter_mut().flatten()).filter(|x| **x == UNKNOWN) {
                *x = s.fresh();
            }
            let names = own_lifes(self.g, self.g.traits[tr].lt);
            let lifes: Vec<u32> = names
                .iter()
                .map(|n| sig.names.iter().find(|x| x.0 == *n).map_or(UNKNOWN, |x| own[x.1 as usize - 1]))
                .collect();
            let of: Vec<Full> = (0..self.g.traits[tr].np as usize)
                .map(|i| Full { ty: args[i], l: parts[i][..].into() })
                .collect();
            let here = s.sig.clone().unwrap_or_default();
            let said = self.by_ask(s, &here, tr, &lifes, &of, s.here);
            self.impl_asks(s, tr, &lifes, &of, s.here);
            let args = if let [t] = &of[..] {
                t.ty
            } else {
                self.g.intern_tuple(&args[..of.len()])
            };
            if !said && lifes.len() + of.len() > 1 && self.fx.chosen(tr, args).is_none() {
                s.lose([of[0].ty, Ty::NONE]);
            }
        }
        // `Span::raw`, a `fn raw<T: Into<Cow<'a, str>>>(t: T) -> Span<'a>`: no argument has `'a`, but the bounds say
        // what it is.
        let open = fun.of_trait().is_none() && own.iter().chain(parts.iter().flatten()).any(|x| *x == UNKNOWN);
        if open {
            for x in own.iter_mut().chain(parts.iter_mut().flatten()).filter(|x| **x == UNKNOWN) {
                *x = s.fresh();
            }
        }
        let parts: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
        // The associated types in it are those of the traits that the fn asks for, or of its own.
        let around = self.given.replace(sig.clone());
        let r = self.asked(s, &sig.ret, fun.ret, &own, &parts, &args);
        self.given = around;
        let mut r = r?;
        if let (true, Some(here)) = (open, s.sig.clone()) {
            for b in self.g.bounds.slice(fun.b0 as usize, fun.nb as usize) {
                self.bound_asks(s, &here, b, &sig, &own, &parts, &args, s.here);
            }
            self.general(s, &here, f, &sig, &own, &parts, &args, s.here);
        }
        if sig.hides.is_some() || sig.out.is_some() {
            self.captured_by(s, &sig, (fun.ret, &args), &own, &mut r, fun.sig);
        }
        Some(r)
    }
    /// What the closure `c` gives for arguments of these types: a lifetime that may be any there is that of the
    /// argument.
    fn result_of(
        &mut self,
        s: &mut Lives,
        c: &Inner,
        types: &[Ty],
        own: &[u32],
        parts: &[Vec<u32>],
        params: &[Ty],
    ) -> Option<Vec<u32>> {
        let now: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
        self.closure_gives(s, c, &mut |me, s, i| {
            let t = *types.get(i)?;
            let mut p = Pat::default();
            me.fx.unknown(t, &mut p.l, &mut p.tys);
            me.asked(s, &p, t, own, &now, params)
        })
    }
    /// The same if `given` says what the arguments are.
    fn closure_gives(
        &mut self,
        s: &mut Lives,
        c: &Inner,
        given: &mut dyn FnMut(&mut Self, &mut Lives, usize) -> Option<Full>,
    ) -> Option<Vec<u32>> {
        let a = self.held(s, c.ret)?;
        let any = |s: &Lives, x: u32| s.is_any(x, c.own);
        if !a.l.iter().any(|x| any(s, *x)) {
            return Some(a.l.to_vec());
        }
        let to: Vec<u32> = self.fx.tl.asked_of(c.own).iter().map(|x| x.1).collect();
        let mut is: HashMap<u32, u32> = HashMap::default();
        for (i, n) in to.into_iter().enumerate() {
            let (Some(b), Some(a)) = (self.held(s, n), given(self, s, i)) else {
                continue;
            };
            if a.l.len() == b.l.len() {
                for (x, y) in b.l.iter().zip(a.l.iter()) {
                    is.entry(*x).or_insert(*y);
                }
            }
        }
        Some(
            a.l.iter()
                .map(|x| {
                    if any(s, *x) {
                        is.get(x).copied().unwrap_or(UNKNOWN)
                    } else {
                        *x
                    }
                })
                .collect(),
        )
    }
    /// The type of an associated type of `tr`, its first one, for the types of `of`.
    fn first_type(&mut self, s: &mut Lives, tr: La, of: &[Full], ty: Ty) -> Option<Full> {
        let it = self.g.traits[self.fx.lang_tr(tr)].t0;
        let l = self.project(s, it, &[], &[], of)?;
        (l.len() as u32 == self.slots(ty)).then_some(Full { ty, l: l.into() })
    }
    /// The place `n`, of type `ty`, to which an own `Deref` or `Index` leads.
    /// The impl of `Index` or `Deref` by which the place `n` is reached asks something, also where no lifetime is in
    /// what it gives.
    fn over_asks(&mut self, s: &mut Lives, n: u32) {
        let Some(up) = self
            .held(s, self.nodes[n as usize].par)
            .filter(|a| !a.l.is_empty() && mods(a.ty) == 0)
        else {
            return;
        };
        let by = self.fx.tl.indices.get(&n).copied().map(|by| self.full(by));
        let of = match by {
            Some(Ty::NONE) => return,
            Some(by) => vec![up, self.new_lives(s, by)],
            None => vec![up],
        };
        let tr = self.fx.lang_tr(if by.is_some() { La::INDEX } else { La::DEREF });
        let tk = s.here;
        let of: Vec<Full> = of.iter().map(|a| self.shorter(s, a, tk)).collect();
        self.required(s, tr, &[], &of, tk);
    }
    fn over(&mut self, s: &mut Lives, n: u32, ty: Ty) -> Full {
        self.over_asks(s, n);
        let by = self.fx.tl.indices.get(&n).copied();
        let known = self.held(s, self.nodes[n as usize].par).and_then(|up| {
            // A range of a slice or an array is a slice of the same.
            if mods(up.ty) == 0 && mods(ty) == 0 {
                if let Some(Tk::Slice(of)) = self.g.itself(ty) {
                    if up.ty == ty || matches!(self.g.itself(up.ty), Some(Tk::Array(x, _)) if x == of) {
                        return Some(Full { ty, l: up.l });
                    }
                }
            }
            let Some(by) = by else {
                return self.first_type(s, La::DEREF, &[up], ty);
            };
            let by = self.full(by);
            if by == Ty::NONE {
                return None;
            }
            let by = self.new_lives(s, by);
            // The own `Deref`s of a value on the way to what has an `Index`, as in `list.lock().unwrap()[1..]`.
            let mut up = up;
            let index = self.fx.lang_tr(La::INDEX);
            for _ in 0..8 {
                let of = self.g.intern_tuple(&[up.ty, by.ty]);
                if mods(up.ty) != 0 || self.fx.chosen(index, of).is_some() {
                    break;
                }
                let Some(to) = self.deref_to(up.ty) else { break };
                up = self.first_type(s, La::DEREF, &[up], to)?;
            }
            self.first_type(s, La::INDEX, &[up, by], ty)
        });
        known.unwrap_or_else(|| {
            s.lose([ty, Ty::NONE]);
            self.new_lives(s, ty)
        })
    }
    /// A fn has become the pointer `e.node`: what this takes goes where the fn takes it, and what the fn gives is what
    /// the pointer gives, whatever the lifetimes are that the pointer binds.
    fn reified(&mut self, s: &mut Lives, e: &Ev) {
        let c = self.fx.tl.calls[s.call.0];
        let Some(ptr) = self.held(s, e.node) else { return };
        let Some((mut of, ret)) = self.fn_type(&ptr) else {
            return;
        };
        of.push(ret);
        let Some(of) = of.into_iter().collect::<Option<Vec<Full>>>() else {
            return s.lose([ptr.ty, Ty::NONE]);
        };
        let nodes: Vec<u32> = self.fx.tl.args_of(&c).iter().copied().chain([c.to]).collect();
        let given: Option<Vec<Full>> = nodes.iter().map(|n| self.held(s, *n)).collect();
        match given.filter(|l| l.len() == of.len()) {
            Some(given) => {
                let (_, start, mut late) = std::mem::take(&mut s.call);
                late.extend(given.iter().flat_map(|x| x.l.iter()));
                self.for_any_call(s, of, given, (None, start), &late, e.tk)
            }
            // Some type in it is not known.
            None => s.lose([ptr.ty, Ty::NONE]),
        }
    }
    /// A value of an iterator, or of a future.
    fn item(&mut self, s: &mut Lives, e: &Ev) {
        let (Some(a), Some(b)) = (self.held(s, e.ty), self.held(s, e.node)) else {
            return;
        };
        if e.x >= HOLDS {
            for x in a.l.iter() {
                s.edge(*x, b.l[0], e.tk, Why::Boring);
            }
            return;
        }
        let (gives, into) = if e.x == 0 {
            (La::ITERATOR, La::INTO_ITER)
        } else {
            (La::FUTURE, La::INTO_FUTURE)
        };
        // An `impl Iterator` says itself that it is one.
        if !self.is_opaque(a.ty) {
            let tr = self.fx.lang_tr(into);
            let of = self.shorter(s, &a, e.tk);
            self.required(s, tr, &[], &[of], e.tk);
        }
        let first = self.g.traits[self.fx.lang_tr(gives)].t0;
        let name = self.g.atys[first].name;
        let tr = &self.g.traits[self.fx.lang_tr(into)];
        let own = tr.t0.run(tr.nt).find(|i| self.g.atys[*i].name == name);
        // An `impl Iterator` says it of that trait.
        let mut found = None;
        for it in if self.is_opaque(a.ty) {
            [Some(first), own]
        } else {
            [own, None]
        }
        .into_iter()
        .flatten()
        {
            if found.is_none() {
                found = self.project(s, it, &[], &[], std::slice::from_ref(&a));
            }
        }
        match found {
            Some(l) if l.len() == b.l.len() => {
                let a = Full { ty: b.ty, l: l.into() };
                self.relate(s, &a, &b, CO, e.tk, Why::Boring);
            }
            // Nothing in it lives only for a time.
            _ if b.l.is_empty() => {}
            _ => s.lose([a.ty, b.ty]),
        }
    }
    /// The type `t` in terms of an item, for these arguments.
    fn known_as(&mut self, t: Ty, args: &[Ty]) -> Option<Ty> {
        if !self.g.hasp(t) && !self.g.hasj(t) {
            return Some(t);
        }
        let t = self.fx.with_args(t, args);
        let t = self.looked_up(t);
        (t != Ty::NONE).then_some(t)
    }

    /// `Maker::full`, also where a bound is in the way.
    fn looked_up(&mut self, t: Ty) -> Ty {
        let t = self.full(t);
        if self.shadowed {
            self.by_impls(t)
        } else {
            t
        }
    }
    /// `t` with what impls say of the associated types in it. A bound here that says as little as `Vec<&'a T>: Tr` is
    /// taken before the impl, and then `<Vec<&'a T> as Tr>::Item` has no slot for its `'a`.
    fn by_impls(&mut self, t: Ty) -> Ty {
        if t == Ty::NONE || t.is_local() || self.about(t) & HIDDEN == 0 {
            return t;
        }
        let g = self.g;
        let me = std::cell::RefCell::new(self);
        g.with_items(t, &|it, a| {
            // An `impl Trait` belongs to no trait.
            if g.opaque(it) {
                return None;
            }
            let mut me = me.borrow_mut();
            if g.is_hidden(it) {
                return None;
            }
            let of = g.trargs(g.trait_of(it), &a)[0];
            if of.is_row() && me.has_impls(of) {
                me.item_by_impl(it, a)
            } else {
                None
            }
        })
    }
    /// Is there such a bound here?
    fn shadows(&self) -> bool {
        let g = self.g;
        if self.fx.cur.is_none() {
            return false;
        }
        let fun = &g.fns[self.fx.cur.unwrap()];
        let mut bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize).iter();
        bounds.any(|b| b.tr.is_trait() && self.has_impls(g.trargs(b.tr.expect_trait(), &b.args)[0]))
    }
    /// Is `t` a struct, a reference or the like, which only an impl gives a trait?
    fn has_impls(&self, t: Ty) -> bool {
        mods(t) != 0 || !matches!(self.g.itself(t), Some(Tk::Param(_) | Tk::Proj(..)))
    }
    /// What the impl for the types `args` of its trait says that the associated type `it` is.
    fn item_by_impl(&mut self, it: ATyId, args: Ty) -> Option<Ty> {
        let g = self.g;
        if g.is_hidden(it) || g.atys[it].np != 0 {
            return None;
        }
        let tr = g.trait_of(it);
        let (im, params) = self.fx.chosen(tr, args)?;
        let is = g.iitems[(g.timpls[im].items + g.iitem(it.def(), tr)) as usize];
        (is.is_some()).then(|| self.fx.nz(g.subst(is.ty(), &params)))
    }

    // ------------------------------------------------------------ relations
    /// `a` goes where `b` is asked for.
    #[track_caller]
    pub(super) fn relate(&mut self, s: &mut Lives, a: &Full, b: &Full, var: u8, tk: u32, why: Why) {
        if a.l.is_empty() && b.l.is_empty() && self.about(a.ty) & OPEN == 0 {
            return;
        }
        if a.ty != b.ty && !self.g.but_marks(a.ty, b.ty) && !self.same_pointer(a, b) {
            return self.unsized_to(s, a, b, var, tk);
        }
        // Pointers to fns, or `dyn Fn`, that bind other lifetimes.
        if a.ty != b.ty && self.by_marks(s, a, b, var, tk, why) {
            return;
        }
        let mut l = vec![];
        self.variances(b.ty, var, &mut l);
        if l.len() != a.l.len() || l.len() != b.l.len() {
            s.lose([a.ty, b.ty]);
            return;
        }
        if !self.exact {
            self.shorter_objects(b.ty, var, &mut l);
        }
        // The type of an object of a trait alias does not say what it binds: one that takes any lifetime takes this
        // one.
        let taken = |(x, y): (&u32, &u32)| var == CO && is_own(*x) && *y < BOUND;
        let one = a.l.iter().zip(b.l.iter()).filter(|x| taken(*x)).count() == 1;
        for ((x, y), v) in a.l.iter().zip(b.l.iter()).zip(l) {
            if one && taken((x, y)) {
                s.stands_for.insert(*y, *x);
                continue;
            }
            if v & CO != 0 {
                s.edge(*x, *y, tk, why);
            }
            if v & CONTRA != 0 {
                s.edge(*y, *x, tk, why);
            }
        }
    }
    /// An object behind a pointer is coerced to one that lives shorter, also in what coerces as the pointer in it does,
    /// as a `Pin` or a `Cell`; and so is a struct that ends in one, as `Archive<dyn Read + 'a>`. `l`: the variances.
    fn shorter_objects(&self, ty: Ty, var: u8, l: &mut [u8]) {
        let (mut at, mut t) = (0, ty);
        while let Some(holds) = self.coerces_by_first(t) {
            let o = self.g.opened(t);
            (at, t) = (at + o.n as usize, o.parts[0]);
            if !holds {
                if let Some(x) = self.object_at(t).and_then(|i| l.get_mut(at + i)) {
                    *x = var;
                }
                break;
            }
        }
        if mods(t) != 0 {
            let to = self.g.deref(t).1;
            if let Some(x) = self.object_at(to).and_then(|i| l.get_mut(at + self.g.opened(t).n as usize + i)) {
                *x = var;
            }
        }
    }
    /// The types differ only in which lifetimes the pointers to fns in them bind: `for<'x> fn(&'x u8)` goes where a
    /// `fn(&'static u8)` is asked for, not the other way. False if it is about something else.
    fn by_marks(&mut self, s: &mut Lives, a: &Full, b: &Full, var: u8, tk: u32, why: Why) -> bool {
        let g = self.g;
        if let (Some((x, to)), Some((y, from))) = (self.fn_type(a), self.fn_type(b)) {
            let object = matches!(g.kind(b.ty), Tk::Dyn(..));
            if let (true, Some(x), Some(y)) = (object, a.l.first(), b.l.first()) {
                if var & CO != 0 {
                    s.edge(*x, *y, tk, why);
                }
                if var & CONTRA != 0 {
                    s.edge(*y, *x, tk, why);
                }
            }
            let tr = object.then_some(FN);
            if var & CO != 0 {
                self.pointer_as(s, a, y, from, tr, tk);
            }
            if var & CONTRA != 0 {
                self.pointer_as(s, b, x, to, tr, tk);
            }
            return true;
        }
        let (at, bt) = (g.opened(a.ty).parts, g.opened(b.ty).parts);
        if at.is_empty() || at.len() != bt.len() || matches!(g.kind(b.ty), Tk::Dyn(..) if mods(b.ty) == 0) {
            return false;
        }
        // The variance of its own lifetimes, and of each type in it.
        let (own, parts) = if mods(b.ty) != 0 {
            let changes = matches!(g.deref(b.ty).0, MUTREF | MPTR);
            (vec![var], vec![if changes { within(var, INV) } else { var }])
        } else if let Some(Tk::App(x, ..)) = g.itself(b.ty) {
            let v = self.variance_of(x);
            (v.0.iter().map(|x| within(var, *x)).collect(), v.1.iter().map(|x| within(var, *x)).collect())
        } else {
            (vec![], vec![var; at.len()])
        };
        let ((xo, xs), (yo, ys)) = (self.segments(a), self.segments(b));
        for ((x, y), v) in xo.iter().zip(yo.iter()).zip(own) {
            if v & CO != 0 {
                s.edge(*x, *y, tk, why);
            }
            if v & CONTRA != 0 {
                s.edge(*y, *x, tk, why);
            }
        }
        for i in 0..at.len() {
            let part = |ty: Ty, l: &[u32]| Full { ty, l: l.into() };
            let v = parts.get(i).copied().unwrap_or(INV);
            self.relate(s, &part(at[i], xs[i]), &part(bt[i], ys[i]), v, tk, why);
        }
        true
    }
    /// `fn(&u8)` as `unsafe fn(&u8)`: what these take and give is the same.
    fn same_pointer(&self, a: &Full, b: &Full) -> bool {
        let of = |t: Ty| self.g.itself(t).unwrap_or(Tk::Prim);
        match (of(a.ty), of(b.ty)) {
            (Tk::FnPtr(x, _), Tk::FnPtr(y, _)) => {
                let ((p, r, _), (q, t, _)) = (self.g.ptr_sig(x), self.g.ptr_sig(y));
                a.l.len() == b.l.len() && p == q && r == t
            }
            _ => false,
        }
    }
    /// Which of the lifetimes in `t` is that of the object that a value of it ends in?
    fn object_at(&self, t: Ty) -> Option<usize> {
        if mods(t) != 0 {
            return None;
        }
        let a = match self.g.tys[t] {
            Tk::Dyn(..) => return Some(0),
            Tk::App(a, ..) => a,
            _ => return None,
        };
        let (o, i) = (self.g.opened(t), self.g.adts[a].tail.param_number() as usize);
        let at = self.object_at(*o.parts.get(i)?)?;
        Some(o.n as usize + o.parts[..i].iter().map(|p| self.slots(*p) as usize).sum::<usize>() + at)
    }
    /// A pointer to a value becomes one to an object or a slice, or a `&mut` a `&`.
    fn unsized_to(&mut self, s: &mut Lives, a: &Full, b: &Full, var: u8, tk: u32) {
        if self.slots(b.ty) == 0 || a.ty == t::NEVER {
            return;
        }
        if mods(b.ty) == 0 && matches!(self.g.itself(b.ty), Some(Tk::FnPtr(..))) {
            return self.closure_to(s, a.ty, b, tk);
        }
        let ((x, xs), (y, ys)) = (self.segments(a), self.segments(b));
        let (at, bt) = (self.g.opened(a.ty).parts, self.g.opened(b.ty).parts);
        let sub = |ty: Ty, l: &[u32]| Full { ty, l: l.into() };
        if mods(a.ty) != 0 && mods(b.ty) != 0 {
            let to = sub(bt[0], ys[0]);
            if let (Some(l), Some(by)) = (self.follow(s, a, bt[0]), y.first()) {
                for x in l.1 {
                    s.edge(x, *by, tk, Why::Boring);
                }
                // An object is coerced once more, to one that lives shorter.
                let object = mods(to.ty) == 0 && matches!(self.g.itself(to.ty), Some(Tk::Dyn(..)));
                return self.relate(
                    s,
                    &l.0,
                    &to,
                    if self.g.deref(b.ty).0 == MUTREF && !object {
                        INV
                    } else {
                        CO
                    },
                    tk,
                    Why::Boring,
                );
            }
            // The arms of a `match` meet in the type of the first, `&&str`, and only then become `&str`.
            if let (Some(l), Some(x)) = (self.follow(s, b, at[0]).filter(|_| var == CO), x.first()) {
                for y in l.1 {
                    s.edge(*x, y, tk, Why::Boring);
                }
                return self.relate(s, &sub(at[0], xs[0]), &l.0, CO, tk, Why::Boring);
            }
            if let (Some(x), Some(y)) = (x.first(), y.first()) {
                s.edge(*x, *y, tk, Why::Cast);
            }
            // `p as *const T` for a `*mut u8`: what `T` has in it is up to the text there.
            if self.g.deref(a.ty).0 > MUTREF && self.g.deref(b.ty).0 > MUTREF && self.other_thing(at[0], bt[0]) {
                return;
            }
            let inner = if self.g.deref(b.ty).0 == MUTREF { INV } else { CO };
            return self.pointee(s, &sub(at[0], xs[0]), &sub(bt[0], ys[0]), within(var, inner), tk);
        }
        let tuples = matches!((self.g.kind(a.ty), self.g.kind(b.ty)), (Tk::Tuple(..), Tk::Tuple(..)));
        let same = tuples || matches!((self.kind_of(a.ty), self.kind_of(b.ty)), (Some(x), Some(y)) if x == y);
        if !same || at.is_empty() || at.len() != bt.len() {
            // The value that defines `type A<'a> = impl Tr`: it may hold nothing that ends before the lifetimes of `A`.
            if self.is_opaque(b.ty) {
                let types = s.types.len();
                for y in b.l.iter() {
                    self.all_outlive(s, a.ty, &a.l, *y, tk, Why::Return);
                }
                // A type that `A` is given may be in it, however long that lives, if `A` does not say how long it does.
                if let Tk::Proj(it, _) = self.g.kind(b.ty) {
                    if self.fx.opaque_bounds(it) == 0 {
                        s.types.truncate(types);
                    }
                }
                return;
            }
            // And where such a value is used as what it is: that lives as long as `A` says at most.
            if self.is_opaque(a.ty) {
                for x in a.l.iter() {
                    for y in b.l.iter() {
                        s.edge(*x, *y, tk, Why::Cast);
                    }
                }
                return;
            }
            // The value of a `try` block becomes what this gives.
            if let Some(x) = self.first_type(s, La::TRY, std::slice::from_ref(b), a.ty) {
                return self.relate(s, a, &x, var, tk, Why::Cast);
            }
            // `Self::Item<'_>` in the signature may still be written so, with the lifetimes of what it is.
            let (x, y) = (self.behind_item(s, a), self.behind_item(s, b));
            if x.is_none() && y.is_none() {
                return s.lose([a.ty, b.ty]);
            }
            return self.relate(s, x.as_ref().unwrap_or(a), y.as_ref().unwrap_or(b), var, tk, Why::Cast);
        }
        for i in 0..x.len().min(y.len()) {
            s.edge(x[i], y[i], tk, Why::Cast);
        }
        for i in 0..at.len() {
            let (x, y) = (sub(at[i], xs[i]), sub(bt[i], ys[i]));
            // The pointer in a `Pin`.
            if i == 0 && !self.is_pin(a.ty) {
                self.pointee(s, &x, &y, var, tk);
            } else {
                self.relate(s, &x, &y, var, tk, Why::Cast);
            }
        }
    }
    /// What a bound here says that the associated type `a` is, as `T: Tr<'a, Item = &'a u8>`.
    fn item_by_bound(&mut self, s: &mut Lives, a: &Full) -> Option<Full> {
        let g = self.g;
        let (0, Tk::Proj(it, args)) = (mods(a.ty), g.kind(a.ty)) else {
            return None;
        };
        let sig = s.sig.clone().filter(|_| !g.is_hidden(it))?;
        let types = g.trargs(g.trait_of(it), &args).to_vec();
        let (ask, p) = self.item_said(&sig.asks, it, &types).map(|(a, x)| (a.clone(), x.1.clone()))?;
        let ty = self.fx.nz(a.ty);
        let is = self.said(&p, ty).filter(|_| ty != a.ty)?;
        // Those of a `for<'x> T: Tr<'x>` are the ones that it has here.
        let own = a.l.get(g.own_life_count(it) as usize..).unwrap_or(&[]);
        let given = |x: &u32| match ask.lifes.iter().position(|y| y == x) {
            Some(i) if *x > BOUND => own.get(i).copied().unwrap_or(UNKNOWN),
            _ => *x,
        };
        let l: Rc<[u32]> = is.l.iter().map(given).collect();
        (!l.contains(&UNKNOWN)).then_some(Full { ty, l })
    }
    /// What the impl says that an associated type is.
    fn behind_item(&mut self, s: &mut Lives, a: &Full) -> Option<Full> {
        let g = self.g;
        let (0, Tk::Proj(it, args)) = (mods(a.ty), g.kind(a.ty)) else {
            return None;
        };
        let tr = g.trait_of(it);
        let ty = self.item_by_impl(it, args)?;
        if g.own_life_count(it) + g.trait_life_count(it) == 0 {
            return Some(Full { ty, l: a.l.clone() });
        }
        // Those in `Self` may not be known; but in a fn of the impl that is what its header says.
        let me = s.sig.as_ref().and_then(|x| x.me.as_ref()).map(regions_of);
        let own = self.fx.cur.map(|f| g.fns[f].self_ty);
        let around = (g.own_life_count(it) + g.trait_life_count(it)) as usize;
        let mut caught = a.l.get(around..).unwrap_or(&[]);
        let of: Vec<Full> = g
            .trargs(tr, &args)
            .iter()
            .map(|t| {
                let n = self.slots(*t) as usize;
                let said = if caught.is_empty() {
                    me.clone().filter(|l| own == Some(*t) && l.len() == n)
                } else {
                    let (l, rest) = caught.split_at(n.min(caught.len()));
                    caught = rest;
                    Some(l.to_vec()).filter(|l| l.len() == n)
                };
                Full { ty: *t, l: said.unwrap_or_else(|| vec![UNKNOWN; n]).into() }
            })
            .collect();
        // The same of those that only its trait is given, `'q` in `impl<'q, T> Load<'q> for T`.
        let head = s.sig.as_ref().and_then(|x| x.of_impl.as_ref());
        let around = g.own_life_count(it) as usize;
        let lifes = match a.l.get(around..around + g.trait_life_count(it) as usize) {
            Some(l) if !l.is_empty() && !l.contains(&UNKNOWN) => l.to_vec(),
            _ => head
                .filter(|a| own == Some(of[0].ty) && a.tr == tr)
                .map_or(vec![], |a| a.lifes.clone()),
        };
        let l = self.project(s, it, &lifes, &a.l, &of)?;
        if l.contains(&UNKNOWN) {
            s.lose([a.ty, ty]);
        }
        Some(Full { ty, l: l.into() })
    }
    /// One `*const` becomes any other, but the methods of an object stay those of one that lives so long. A reference
    /// that becomes a pointer keeps the lifetimes behind it: only a cast from there may say others.
    /// `lent`: `a` was made of one.
    fn raw_cast(&mut self, s: &mut Lives, a: &Full, b: &Full, lent: bool, tk: u32) {
        if mods(a.ty) == 0 {
            return;
        }
        let (from, to) = (self.g.deref(a.ty), self.g.deref(b.ty));
        let object = |t: Ty| mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Dyn(..)));
        let (objects, by_ref) = (object(from.1) && object(to.1), from.0 <= MUTREF);
        let kept = by_ref || lent;
        if !objects && !kept {
            // `*mut Wrap<dyn Tr + 'a>`: the same, as the pointer has the methods of that object.
            if self.g.opened(from.1).parts.is_empty() || self.g.opened(to.1).parts.is_empty() {
                return;
            }
            let behind = |x: &Full, ty: Ty| Full { ty, l: x.l.clone() };
            let (x, y) = (self.tail(s, behind(a, from.1)), self.tail(s, behind(b, to.1)));
            if let (Some(x), Some(y)) = (x, y) {
                if object(x.ty) && object(y.ty) {
                    self.pointee(s, &x, &y, CO, tk);
                }
            }
            return;
        }
        let (mut a, b) = (Full { ty: from.1, l: a.l[by_ref as usize..].into() }, Full { ty: to.1, l: b.l.clone() });
        // `&[T; 3]` as `*const T`.
        if let (true, Tk::Array(t, _)) = (kept && mods(a.ty) == 0 && a.ty != b.ty, self.g.kind(a.ty)) {
            if t == b.ty || self.g.but_marks(t, b.ty) {
                a.ty = t;
            }
        }
        self.pointee(s, &a, &b, if to.0 == MPTR && !objects { INV } else { CO }, tk);
    }
    /// Where the pointer `a` leads to a value of type `to`, perhaps by an own `Deref`: what is there, and the lifetimes
    /// that a loan of it needs.
    fn follow(&mut self, s: &mut Lives, a: &Full, to: Ty) -> Option<(Full, Vec<u32>)> {
        let mut by = vec![];
        let mut a = a.clone();
        for _ in 0..12 {
            a = if mods(a.ty) != 0 {
                let (k, ty) = self.g.deref(a.ty);
                if k > MUTREF {
                    return None;
                }
                if k == REF {
                    by.clear();
                }
                by.push(a.l[0]);
                Full { ty, l: a.l[1..].into() }
            } else {
                // An object has no impl, `dyn Deref<Target = T>` says it itself. An associated type and a parameter
                // have bounds, perhaps of a trait below `Deref`.
                let says = matches!(self.g.itself(a.ty), Some(Tk::Dyn(..) | Tk::Proj(..) | Tk::Param(_)));
                if !says && self.fx.chosen(self.fx.lang_tr(La::DEREF), a.ty).is_none() {
                    return None;
                }
                let t = self.deref_to(a.ty)?;
                self.first_type(s, La::DEREF, &[a], t)?
            };
            if a.ty == to || self.g.but_marks(a.ty, to) {
                return Some((a, by));
            }
        }
        None
    }
    /// What an own `Deref` of this type leads to.
    fn deref_to(&mut self, t: Ty) -> Option<Ty> {
        let tr = self.fx.lang_tr(La::DEREF);
        let it = self.g.traits[tr].t0;
        if self.kind_of(t).is_some() && self.fx.chosen(tr, t).is_none() {
            return None;
        }
        // Not every object, parameter or associated type has one: that is an answer, no error to be put into words.
        let missed = std::mem::replace(&mut self.fx.missed, 1);
        let p = self.g.intern(Tk::Proj(it, t));
        let to = guard(|| self.fx.nz(p));
        if std::mem::replace(&mut self.fx.missed, missed) != 1 {
            return None;
        }
        let t = to.ok()?;
        (t != Ty::NONE
            && !t.is_local()
            && (mods(t) != 0 || !matches!(self.g.itself(t), Some(Tk::Proj(x, _)) if x == it)))
        .then_some(t)
    }
    /// Is `t` a struct with an impl of `CoerceUnsized`? All that have one coerce by their first type: true if that is
    /// the pointer, held by value as in a `Cell`, and false if it is what they point to, as in an `Rc`.
    fn coerces_by_first(&self, t: Ty) -> Option<bool> {
        let g = self.g;
        let coerces = |t: Ty| match g.itself(t).unwrap_or(Tk::Prim) {
            Tk::App(d, ..) if g.adts[d].repr & crate::attr::COERCE != 0 => Some(&g.adts[d]),
            _ => None,
        };
        let mut a = coerces(t).filter(|_| !g.opened(t).parts.is_empty())?;
        loop {
            let fields = g.fields.slice(a.fields as usize, a.nfields as usize);
            if fields.iter().any(|f| f.ty == t::PARAM0) {
                return Some(true);
            }
            let within = |f: &Field| coerces(f.ty).filter(|_| g.opened(f.ty).parts.first() == Some(&t::PARAM0));
            match fields.iter().find_map(within) {
                Some(x) => a = x,
                None => return Some(false),
            }
        }
    }
    fn is_pin(&self, t: Ty) -> bool {
        self.kind_of(t).is_some_and(|a| a.row() != 0 && self.g.is_lang(a, La::PIN))
    }
    /// Which struct or enum is it?
    pub(super) fn kind_of(&self, t: Ty) -> Option<AdtId> {
        if mods(t) != 0 {
            return None;
        }
        match self.g.tys[t] {
            Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a) => Some(a),
            _ => None,
        }
    }
    /// Can a value of type `b` not be one of type `a` that has lost its size?
    fn other_thing(&self, a: Ty, b: Ty) -> bool {
        let sized = |t: Ty| mods(t) != 0 || matches!(self.g.itself(t), Some(Tk::Prim | Tk::Struct(_) | Tk::Enum(_)));
        let kinds = (self.kind_of(a), self.kind_of(b));
        a != b
            && !self.g.but_marks(a, b)
            && (sized(a) && sized(b) || matches!(kinds, (_, Some(y)) if kinds.0 != Some(y)))
    }
    fn pointee(&mut self, s: &mut Lives, a: &Full, b: &Full, var: u8, tk: u32) {
        if a.ty == b.ty || self.g.but_marks(a.ty, b.ty) {
            return self.relate(s, a, b, var, tk, Why::Cast);
        }
        let object = mods(b.ty) == 0 && matches!(self.g.itself(b.ty), Some(Tk::Dyn(..)));
        if !object && a.l.is_empty() && b.l.is_empty() {
            return;
        }
        // `Cell<&T>` becomes `Cell<&dyn Tr>`.
        if mods(a.ty) != 0 && mods(b.ty) != 0 {
            return self.unsized_to(s, a, b, var, tk);
        }
        if mods(b.ty) != 0 || mods(a.ty) != 0 && !object {
            // The value of a `try` block becomes what this gives.
            let nominal = self.kind_of(b.ty).is_some();
            if let Some(x) = self.first_type(s, La::TRY, std::slice::from_ref(b), a.ty).filter(|_| nominal) {
                return self.relate(s, a, &x, var, tk, Why::Cast);
            }
            s.lose([a.ty, b.ty]);
            return;
        }
        match (if mods(a.ty) != 0 { Tk::Prim } else { self.g.tys[a.ty] }, self.g.tys[b.ty]) {
            // Also the other way, if the first arm of a `match` is an array.
            (Tk::Array(x, _), Tk::Slice(y)) | (Tk::Slice(x), Tk::Array(y, _)) => {
                self.relate(s, &Full { ty: x, l: a.l.clone() }, &Full { ty: y, l: b.l.clone() }, var, tk, Why::Cast)
            }
            // The object lives as long as each lifetime in it.
            (Tk::Dyn(..), Tk::Dyn(..)) => {
                if let (Some(x), Some(y)) = (a.l.first(), b.l.first()) {
                    s.edge(*x, *y, tk, Why::Cast);
                }
                self.upcast(s, a, b, tk);
            }
            (_, Tk::Dyn(..)) => {
                let Some(y) = b.l.first() else { return };
                self.all_outlive(s, a.ty, &a.l, *y, tk, Why::Cast);
                match self.fn_type(b).filter(|_| self.fn_type(a).is_some()) {
                    Some((l, ret)) => self.pointer_as(s, a, l, ret, Some(FN), tk),
                    None => self.closure_to(s, a.ty, b, tk),
                }
                self.items_become(s, a, b, tk);
                self.has_trait_of(s, a, b, tk);
            }
            // The last field of a struct has become unsized, and with it one parameter.
            (Tk::App(x, ..), Tk::App(y, ..)) if x == y => {
                let ((own, xs), (to, ys)) = (self.segments(a), self.segments(b));
                let (at, bt) = (self.g.opened(a.ty).parts, self.g.opened(b.ty).parts);
                for (x, y) in own.iter().zip(to.iter()) {
                    s.edge(*x, *y, tk, Why::Cast);
                }
                for i in 0..at.len().min(bt.len()) {
                    self.pointee(
                        s,
                        &Full { ty: at[i], l: xs[i].into() },
                        &Full { ty: bt[i], l: ys[i].into() },
                        var,
                        tk,
                    );
                }
            }
            (Tk::Proj(..), _) | (_, Tk::Proj(..)) => self.unsized_to(s, a, b, var, tk),
            _ => s.lose([a.ty, b.ty]),
        }
    }
    /// An object `dyn Sub<'a>` becomes one of a trait above, `dyn Tr<'a>`: what this is given is what `trait Sub<'a>:
    /// Tr<'a>` says.
    fn upcast(&mut self, s: &mut Lives, a: &Full, b: &Full, tk: u32) {
        if b.l.len() < 2 {
            return;
        }
        let (Some(from), Some(to)) = (self.object_ask(a), self.object_ask(b)) else {
            return s.lose([a.ty, b.ty]);
        };
        let from = if from.tr == to.tr {
            Some(from)
        } else {
            self.fx.above_with(&from, to.tr, Some(&to.types), 0)
        };
        let Some(from) = from.filter(|x| x.lifes.len() == to.lifes.len() && x.args.len() == to.args.len()) else {
            return s.lose([a.ty, b.ty]);
        };
        for (x, y) in from.lifes.iter().zip(&to.lifes).filter(|(x, y)| x != y) {
            s.edge(*x, *y, tk, Why::Cast);
            s.edge(*y, *x, tk, Why::Cast);
        }
        for ((x, y), t) in from.args.iter().zip(&to.args).zip(&to.types) {
            let (Some(x), Some(y)) = (self.said(x, *t), self.said(y, *t)) else {
                s.lose([a.ty, *t]);
                continue;
            };
            self.relate(s, &x, &y, INV, tk, Why::Cast);
        }
    }
    /// The lifetimes and the open types in `ty`, but not those that an `impl Tr + 'a` captures: it says itself how long
    /// it lives.
    fn not_told(&mut self, ty: Ty, l: &[u32], lifes: &mut Vec<u32>, types: &mut Vec<Ty>) {
        if let (0, Tk::Proj(it, _)) = (mods(ty), self.g.kind(ty)) {
            if self.g.is_hidden(it) && self.fx.opaque_lives(it) {
                return lifes.extend(l.first());
            }
            if self.g.is_hidden(it) && self.fx.opaque_for_ever(it) {
                return;
            }
            // `type Item: 'static` in a trait.
            if !self.g.is_hidden(it) && self.fx.item_lives_for_ever(it) {
                return;
            }
        }
        let o = self.g.opened(ty);
        if o.open && ty != Ty::NONE {
            types.push(ty);
        }
        let mut at = o.n as usize;
        lifes.extend(l.iter().take(if o.parts.is_empty() { l.len() } else { at }));
        for t in o.parts {
            let n = self.slots(t) as usize;
            self.not_told(t, l.get(at..at + n).unwrap_or(&[]), lifes, types);
            at += n;
        }
    }
    /// All in a type outlives `y`.
    #[track_caller]
    pub(super) fn all_outlive(&mut self, s: &mut Lives, ty: Ty, l: &[u32], y: u32, tk: u32, why: Why) {
        // `&'b <T as Tr<'a>>::Item` says it of the item with that `'a`. Which lifetimes are the same is known at the
        // end.
        let sig = s.sig.clone();
        if !s.at_end && sig.iter().flat_map(|c| &c.lasting).any(|x| x.0 == ty && x.1.len() == l.len()) {
            return s.items_last.push((Full { ty, l: l.into() }, y, tk, why));
        }
        self.parts_outlive(s, ty, l, y, tk, why)
    }
    /// The items of which something is known as a whole: do they live as long as they have to by that, or else by their
    /// parts?
    fn items_outlive(&mut self, s: &mut Lives) {
        let Some(sig) = s.sig.clone() else { return };
        s.at_end = true;
        let known = outlived(&sig);
        for (a, y, tk, why) in std::mem::take(&mut s.items_last) {
            // The lifetimes from outside that `y` has to outlive itself. Either way will do, so it is the one that is
            // long enough for these.
            let asked = (y < BOUND).then(|| s.reach(y));
            let enough = |to: u32| {
                asked.as_ref().is_some_and(|by| {
                    (0..sig.n).all(|b| b != y && by[b as usize] == NONE || known[to as usize][b as usize])
                })
            };
            let whole = sig.lasting.iter().find(|(ty, own, to)| {
                let same = |(x, y): (&u32, &u32)| s.same(*x, *y);
                *ty == a.ty && own.len() == a.l.len() && own.iter().zip(a.l.iter()).all(same) && enough(*to)
            });
            match whole {
                Some((_, _, to)) => s.edge(*to, y, tk, why),
                None => self.parts_outlive(s, a.ty, &a.l, y, tk, why),
            }
        }
    }
    fn parts_outlive(&mut self, s: &mut Lives, ty: Ty, l: &[u32], y: u32, tk: u32, why: Why) {
        let (mut lifes, mut types) = (vec![], vec![]);
        self.not_told(ty, l, &mut lifes, &mut types);
        // Those that a pointer to a fn binds are not in it.
        for x in lifes.into_iter().filter(|x| !is_own(*x)) {
            s.edge(x, y, tk, why);
        }
        s.types.extend(types.into_iter().map(|t| (t, y, tk)));
        let mut l = vec![];
        self.closures_seen(s, ty, &mut l);
        for c in l {
            s.edge(c.all, y, tk, why);
            s.types.extend(c.types.iter().map(|i| (*i, y, tk)));
        }
    }
    /// `closures_in`, but not those that an `impl Tr + 'a` captures, as in `not_told`.
    fn closures_seen(&mut self, s: &Lives, t: Ty, l: &mut Vec<Rc<Inner>>) {
        if s.clos.is_empty() {
            return;
        }
        if let Some(c) = s.clos.get(&t) {
            return l.push(c.clone());
        }
        if let (0, Tk::Proj(it, _)) = (mods(t), self.g.kind(t)) {
            if self.g.is_hidden(it) && (self.fx.opaque_lives(it) || self.fx.opaque_for_ever(it)) {
                return;
            }
        }
        for t in self.g.opened(t).parts {
            self.closures_seen(s, t, l);
        }
    }
    pub(super) fn closures_in(&self, s: &Lives, t: Ty, l: &mut Vec<Rc<Inner>>) {
        if s.clos.is_empty() {
            return;
        }
        if let Some(c) = s.clos.get(&t) {
            return l.push(c.clone());
        }
        for t in self.g.opened(t).parts {
            self.closures_in(s, t, l);
        }
    }
    /// The parameters of types in `t`.
    pub(super) fn all_params(&self, t: Ty, f: &mut impl FnMut(u32)) {
        if mods(t) == 0 {
            if let Some(Tk::Param(i)) = self.g.itself(t) {
                return f(i);
            }
        }
        if let (0, Tk::Proj(_, a)) = (mods(t), self.g.kind(t)) {
            return self.all_params(a, f);
        }
        for t in self.g.opened(t).parts {
            self.all_params(t, f);
        }
    }
    /// The parameters and the associated types in `t` that depend on parameters.
    fn all_open(&self, t: Ty, f: &mut impl FnMut(Ty)) {
        let o = self.g.opened(t);
        if o.open && t != Ty::NONE {
            f(t);
        }
        for t in o.parts {
            self.all_open(t, f);
        }
    }
    /// How each slot of `t` counts, where the whole counts as `var`.
    pub(super) fn variances(&mut self, t: Ty, var: u8, out: &mut Vec<u8>) {
        let g = self.g;
        variances(g, t, var, false, &mut |a| self.variance_of(a), out);
    }
    /// The variances of the parameters of an ADT. Those that contain each other are worked out together.
    fn variance_of(&mut self, a: AdtId) -> Rc<Vars> {
        if let Some(x) = self.fx.tl.known.vars.get(&a) {
            return x.clone();
        }
        let g = self.g;
        let (mut all, mut i) = (vec![a], 0);
        let mut now: HashMap<AdtId, Rc<Vars>> = HashMap::default();
        while i < all.len() {
            let id = all[i];
            i += 1;
            crate::ceval::fields(g, id);
            let x = &g.adts[id];
            let (n, np) = (if x.lt == 0 { 0 } else { g.lifes_of(x.lt).len() }, x.np as usize);
            let fixed = if g.is_lang(id, La::PHANTOM) {
                Some(CO)
            } else if g.is_lang(id, La::UNSAFE_CELL) {
                Some(INV)
            } else if g.is_lang(id, La::CO_CELL) {
                Some(CO)
            } else if self.fx.known_fields(id).is_none() {
                Some(CO)
            } else {
                None
            };
            now.insert(id, Rc::new((vec![fixed.unwrap_or(0); n], vec![fixed.unwrap_or(0); np])));
            if fixed.is_some() {
                continue;
            }
            // Also what stands for the associated types in the fields.
            let known = self.fx.known_fields(id);
            let items: Vec<Ty> = known.iter().flat_map(|x| &x.items).map(|x| x.1).collect();
            let fields = g.fields.slice(x.f0 as usize, x.nf as usize).iter().map(|f| f.ty);
            for t in fields.chain(items) {
                adts_in(g, t, &mut |b| {
                    if !all.contains(&b) && !self.fx.tl.known.vars.contains_key(&b) {
                        all.push(b)
                    }
                });
            }
        }
        loop {
            let mut more = false;
            for id in &all {
                let x = &g.adts[*id];
                if g.is_lang(*id, La::PHANTOM) || g.is_lang(*id, La::UNSAFE_CELL) || g.is_lang(*id, La::CO_CELL) {
                    continue;
                }
                let Some(known) = self.fx.known_fields(*id) else {
                    continue;
                };
                let mut r = (*now[id]).clone();
                for (f, p) in g.fields.slice(x.f0 as usize, x.nf as usize).iter().zip(&known.l) {
                    let mut l = vec![];
                    let vars = &self.fx.tl.known.vars;
                    let ty = if known.items.is_empty() {
                        f.ty
                    } else {
                        g.with_items(f.ty, &|it, a| {
                            let t = g.intern(Tk::Proj(it, a));
                            known.items.iter().find(|x| x.0 == t).map(|x| x.1)
                        })
                    };
                    variances(g, ty, CO, true, &mut |a| now.get(&a).or_else(|| vars.get(&a)).unwrap().clone(), &mut l);
                    // In doubt only the relation that nearly all have.
                    if l.len() != p.l.len() {
                        let t = f.ty;
                        self.fx.unknown_fields(t);
                        for x in r.0.iter_mut().chain(&mut r.1) {
                            *x |= CO;
                        }
                        break;
                    }
                    for (x, v) in p.l.iter().zip(l) {
                        match slot(*x) {
                            Slot::Region(x) if x == STATIC || x >= BOUND => {}
                            Slot::Region(x) => {
                                if let Some(y) = r.0.get_mut(x as usize - 1) {
                                    *y |= v;
                                }
                            }
                            Slot::Param(i) => {
                                if let Some(y) = r.1.get_mut(i as usize) {
                                    *y |= v;
                                }
                            }
                            Slot::Proj(i) => self.all_params(p.tys[i as usize], &mut |i| {
                                if let Some(y) = r.1.get_mut(i as usize) {
                                    *y = INV;
                                }
                            }),
                        }
                    }
                }
                if r != *now[id] {
                    now.insert(*id, Rc::new(r));
                    more = true;
                }
            }
            if more {
                continue;
            }
            // Each lifetime is used: one that is not seen is an argument of an associated type.
            for id in &all {
                let hides = |f: &Fields| f.l.iter().flat_map(|p| &p.l).any(|x| matches!(slot(*x), Slot::Proj(_)));
                if !now[id].0.contains(&0) || !self.fx.known_fields(*id).is_some_and(|f| hides(&f)) {
                    continue;
                }
                let mut r = (*now[id]).clone();
                for x in r.0.iter_mut().filter(|x| **x == 0) {
                    *x = INV;
                }
                now.insert(*id, Rc::new(r));
                more = true;
            }
            if !more {
                break;
            }
        }
        self.fx.tl.known.vars.extend(now);
        self.fx.tl.known.vars[&a].clone()
    }

    // ------------------------------------------------------------ calls
    fn called(&mut self, s: &mut Lives, sig: &Sig, i: usize, tk: u32) {
        let c = self.fx.tl.calls[i];
        match c.f {
            None => self.called_value(s, sig, &c, tk),
            Some(_) => self.called_fn(s, sig, &c, tk),
        }
    }
    fn called_fn(&mut self, s: &mut Lives, here: &Sig, c: &Called, tk: u32) {
        s.gave.clear();
        let mut f = c.f.unwrap();
        let mut fun = &self.g.fns[f];
        let mut args: Vec<Ty> = (0..fun.np as u32)
            .map(|i| self.looked_up(self.fx.ltl.get((c.gv + i) as usize).copied().unwrap_or(Ty::NONE)))
            .collect();
        if let Some((of_impl, of)) = self.of_derived(fun, &args) {
            (f, args, fun) = (of_impl, of, &self.g.fns[of_impl]);
        }
        let c = &Called { f: Some(f), ..*c };
        let Some(sig) = self.fx.known_sig(f) else {
            s.lose([Ty::NONE; 2]);
            return;
        };
        if args.contains(&Ty::NONE) {
            s.lose([Ty::NONE; 2]);
            return;
        }
        // No lifetime goes in or out.
        let none = |t: &Ty| self.about(*t) & (LIVES | OPEN) == 0;
        let given = self.fx.tl.args_of(&c);
        if c.said == 0
            && args.iter().all(none)
            && !self.lives_in(c.to)
            && !given.iter().any(|n| self.lives_in(*n))
            && !self.fx.takes_fn(f, c.gv)
            && !self.asks_any(f)
            && !args.iter().any(|t| s.clos.contains_key(t))
        {
            return;
        }
        let own: Vec<u32> = (1..sig.n).map(|_| s.fresh()).collect();
        let parts: Vec<Full> = args.iter().map(|t| self.new_lives(s, *t)).collect();
        let parts: Vec<&[u32]> = parts.iter().map(|p| &*p.l).collect();
        s.call.2 = own.iter().zip(&sig.late[1..]).filter(|x| *x.1).map(|x| *x.0).collect();
        if c.said != 0 {
            if self.g.tok(c.said) == k::LT && self.g.tok(self.g.skip_angles(c.said)) != k::PATH {
                self.said_args(s, here, c, &sig, &own, &parts, &args, tk);
            }
            self.said_type(s, here, f, &sig, &own, &parts, &args, tk);
        }
        if let Some(tr) = fun.of_trait() {
            let lifes = own_lifes(self.g, self.g.traits[tr].lt);
            let lifes: Vec<u32> = lifes
                .iter()
                .map(|n| sig.names.iter().find(|x| x.0 == *n).map_or(UNKNOWN, |x| own[x.1 as usize - 1]))
                .collect();
            let of: Vec<Full> = (0..self.g.traits[tr].np as usize)
                .map(|i| Full { ty: args[i], l: parts[i].into() })
                .collect();
            self.has_trait(s, here, tr, &lifes, &of, tk);
            // `us.go()` with an `impl<F: Fn(&u8)> Go for F`.
            if !is_fn_trait(tr) && of.iter().any(|x| self.holds_code(s, x.ty)) {
                self.general_at(s, here, general::Asked { tr: Some(tr), lifes, of }, tk, 0);
            }
        }
        let at = |x: u32| {
            if x == STATIC || x >= BOUND {
                x
            } else {
                own[x as usize - 1]
            }
        };
        // A fn that becomes a pointer takes what its own parameters say of their lifetimes for granted: `'b: 'a` in a
        // `&mut Cx<'a, 'b>` with a field `&'a mut Of<'b>`. Who calls the pointer sees to that.
        // Nor does rustc ask that of one that is only named.
        let mut granted = Implied::default();
        if c.named || self.fx.tl.pointed.binary_search(&(s.call.0 as u32)).is_ok() {
            let types = self.g.list(fun.params);
            for (p, t) in sig.params.iter().zip(types) {
                self.fx.implied(*t, &p.l, &p.tys, &mut granted);
            }
        }
        for (a, b) in sig
            .outlives
            .iter()
            .filter(|x| x.1 & PERHAPS == 0 && !granted.outlives.contains(x))
        {
            s.edge(at(*a), at(*b), tk, Why::Predicate);
        }
        // That it may outlive any asks for nothing.
        for (i, b) in sig.types.iter().filter(|x| x.1 & PERHAPS == 0 && !granted.types.contains(x)) {
            let Some(i) = i.param_row() else { continue };
            let Some(l) = parts.get(i as usize) else { continue };
            self.all_outlive(s, args[i as usize], l, at(*b), tk, Why::Predicate);
        }
        let of_items: Vec<(Ty, u32)> = sig.types.iter().filter(|x| !granted.types.contains(x)).copied().collect();
        self.items_live(s, &sig, &of_items, &own, &parts, &args, tk);
        let types = self.g.list(fun.params);
        let around = self.given.replace(sig.clone());
        for (i, n) in given.iter().enumerate() {
            if s.dead {
                break;
            }
            let (Some(p), Some(t)) = (sig.params.get(i), types.get(i)) else {
                break;
            };
            let Some(a) = self.held(s, *n) else { continue };
            if let Some(b) = self.asked(s, p, *t, &own, &parts, &args) {
                self.relate(s, &a, &b, CO, tk, Why::Argument);
            }
        }
        let mut ret = self.asked(s, &sig.ret, fun.ret, &own, &parts, &args);
        self.given = around;
        if let (Some(a), true) = (&mut ret, sig.hides.is_some() || sig.out.is_some()) {
            self.captured_by(s, &sig, (fun.ret, &args), &own, a, tk);
        }
        if let (Some(a), Some(b), false) = (ret, self.held(s, c.to), s.dead || c.named) {
            self.relate(s, &a, &b, CO, tk, Why::Boring);
        }
        let bounds = self.g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        // Is something given that can be called?
        let code = |t: &Ty| mods(*t) == 0 && matches!(self.g.itself(*t), Some(Tk::FnDef(..) | Tk::FnPtr(..)));
        let some = !s.clos.is_empty() || args.iter().any(code) || self.fx.takes_fn(f, c.gv);
        for b in bounds {
            if some && !self.called_as(s, b, bounds, &sig, &own, &parts, &args, tk) {
                self.called_back(s, b, None, &own, &parts, &args, tk);
                self.called_above(s, b, &sig, &own, &parts, &args, tk);
            }
            self.bound_asks(s, here, b, &sig, &own, &parts, &args, tk);
        }
        self.general(s, here, f, &sig, &own, &parts, &args, tk);
        self.for_any_life(s, here, c, &sig, &args, tk);
    }
    /// The fn asks for `for<'a> T: Foo<'a>`, and of the parameter that is given for `T` only `Foo<'x>` is known.
    fn for_any_life(&mut self, s: &mut Lives, here: &Sig, c: &Called, sig: &Sig, args: &[Ty], tk: u32) {
        // Also those within the types that the trait is given, as in `for<'a> T: TryFrom<&'a u8>`.
        let lives = |a: &Ask| -> Vec<u32> {
            let of = a
                .args
                .iter()
                .flat_map(|p| p.l.iter().filter(|x| matches!(slot(**x), Slot::Region(_))));
            a.lifes.iter().chain(of).copied().collect()
        };
        for ask in sig.asks.iter().filter(|a| lives(a).iter().any(|x| *x > BOUND && *x != UNKNOWN)) {
            let Some(mut who) = args.get(ask.who.param_number() as usize).copied() else {
                continue;
            };
            // A `&F` can be called as `F` can.
            while is_fn_trait(ask.tr) && mods(who) != 0 && self.g.deref(who).0 <= MUTREF {
                who = self.g.deref(who).1;
            }
            if mods(who) != 0
                || !matches!(self.g.itself(who), Some(Tk::Param(_)))
                || self.known_otherwise(who, ask.tr.into())
            {
                continue;
            }
            let mut l = here.asks.iter().filter(|a| a.who == who && a.tr == ask.tr).peekable();
            let one = |a: &Ask| {
                given_these(self.g, a, &ask.types)
                    && lives(a)
                        .iter()
                        .zip(lives(ask))
                        .any(|(x, y)| y > BOUND && y != UNKNOWN && *x < BOUND)
            };
            if l.peek().is_none() || !l.all(one) {
                continue;
            }
            // It is said of the argument that has the type.
            let types = self.g.list(self.g.fns[c.f.unwrap()].params);
            let at = types.iter().position(|t| {
                let mut has = false;
                self.all_params(*t, &mut |i| has |= Ty::param(i) == ask.who);
                has
            });
            let at = at
                .and_then(|i| self.fx.tl.args_of(c).get(i).map(|n| self.nodes[*n as usize].root))
                .and_then(|n| self.fx.tl.l.iter().rev().find(|e| e.k == K::Give && e.node == n))
                .map_or(tk, |e| e.tk);
            s.unmet.push((who, ask.tr, at));
        }
    }
    /// Those of the bounds that are on `tr` or a trait below it: others may have an associated type of the same name,
    /// as `F: Fn(A) -> B` with a `trait Parser { type Output; }` that such an `F` has.
    fn below<'a>(&self, asks: &'a [Ask], tr: TraitId) -> impl Iterator<Item = &'a Ask> + 'a {
        let is = |x: TraitId| x == tr || is_fn_trait(x) && tr == FNONCE || self.asks_for(x, tr, 0);
        asks.iter().filter(|a| is(a.tr)).collect::<Vec<_>>().into_iter()
    }
    /// Is `tr` a supertrait of `of`, also by way of others?
    fn asks_for(&self, of: TraitId, tr: TraitId, depth: u32) -> bool {
        let x = &self.g.traits[of];
        depth > 20
            || self
                .g
                .bounds
                .slice(x.b0 as usize, x.ns as usize)
                .iter()
                .filter_map(|b| b.tr.as_trait())
                .any(|up| up == tr || self.asks_for(up, tr, depth + 1))
    }
    /// May the parameter `who` have the trait by something else than the bounds on it: an impl for all types, or a
    /// trait that asks for it?
    pub(super) fn known_otherwise(&mut self, who: Ty, tr: TraitId) -> bool {
        let g = self.g;
        for i in 0..self.fx.env.len() {
            let b = self.fx.env[i];
            if b.tr.as_trait().is_none_or(|of| of == tr || !self.asks_for(of, tr, 0)) {
                continue;
            }
            let of = self.full(b.args);
            if of == Ty::NONE || g.trargs(b.tr.expect_trait(), &of)[0] == who {
                return true;
            }
        }
        // `impl<F: Fn> Fn for &F` is only for references.
        let all = |t: Ty| mods(t) == 0 && matches!(g.itself(t), Some(Tk::Param(_)));
        g.impls_of(tr)
            .into_iter()
            .map(|i| &g.timpls[i])
            .any(|x| !x.neg && all(g.trargs(tr, &x.args)[0]))
    }
    /// What the `::<..>` of a call says of its lifetimes and types.
    fn said_args(
        &mut self,
        s: &mut Lives,
        here: &Sig,
        c: &Called,
        sig: &Sig,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        let g = self.g;
        let fun = &g.fns[c.f.unwrap()];
        let list = if fun.gt & !GC != 0 {
            fun.gt & !GC
        } else {
            own_list(g, fun.sig)
        };
        let names = if list == 0 { vec![] } else { own_lifes(g, list) };
        let (mut q, mut lifes, mut i) = (c.said + 1, names.into_iter(), fun.nig as usize);
        let some_late = sig.late.iter().any(|x| *x);
        let of = |sig: &Sig, name: u32| {
            if name == s::STATIC {
                Some(STATIC)
            } else {
                sig.names.iter().find(|n| n.0 == name).map(|n| n.1)
            }
        };
        while !matches!(g.tok(q), k::GT | k::SHR) {
            if g.tok(q).kind() == k::LIFE {
                let name = g.tok(q).payload();
                // Where a caller cannot name one of the fn's lifetimes those that are given say nothing: rustc warns.
                let Some(b) = lifes.next().filter(|_| !some_late).map(|n| of(sig, n)) else {
                    q += 1;
                    if g.tok(q) != k::COMMA {
                        return;
                    }
                    q += 1;
                    continue;
                };
                let Some(b) = b else {
                    return s.lose([Ty::NONE; 2]);
                };
                // `'_` says nothing.
                let a = if name == s::UNDERSCORE {
                    b
                } else {
                    let Some(a) = of(here, name) else {
                        return s.lose([Ty::NONE; 2]);
                    };
                    a
                };
                if name != s::UNDERSCORE && b != STATIC {
                    let b = own[b as usize - 1];
                    s.edge(a, b, tk, Why::Told);
                    s.edge(b, a, tk, Why::Told);
                }
                q += 1;
            } else {
                let Some(l) = parts.get(i) else {
                    return s.lose([Ty::NONE; 2]);
                };
                // `_` says nothing.
                if g.tok(q) != kw(s::UNDERSCORE) {
                    let is = Full { ty: args[i], l: (*l).into() };
                    let from = if q == c.said + 1 { c.said } else { q };
                    let Some(a) = self.fx.known_in_list(from, here).and_then(|p| self.said_beside(&p, &is)) else {
                        return s.lose([args[i], Ty::NONE]);
                    };
                    let a = s.written(a);
                    self.relate(s, &a, &is, INV, tk, Why::Told);
                }
                q = if q == c.said + 1 {
                    skip_first(g, c.said)
                } else {
                    g.skip_ty(q)
                };
                i += 1;
            }
            if g.tok(q) != k::COMMA {
                return;
            }
            q += 1;
        }
    }
    /// What a bound of a fn that is called asks for: which lifetimes are the same. What the bounds of the impl ask for
    /// with types that are compared, as `V: FromIterator<A>` for `Result<V, E>: FromIterator<Result<A, E>>`.
    fn impl_bounds(&mut self, s: &mut Lives, im: TImplId, params: &[Ty], own: &[u32], parts: &[Vec<u32>], tk: u32) {
        let g = self.g;
        let x = &g.timpls[im];
        let Some(needs) = self.fx.known_needs(im) else {
            return s.lose([x.args, Ty::NONE]);
        };
        let parts: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
        let at = |x: u32| {
            if x == STATIC || x >= BOUND {
                x
            } else {
                own.get(x as usize - 1).copied().unwrap_or(UNKNOWN)
            }
        };
        for (a, b) in needs.outlives.iter().filter(|x| x.1 & PERHAPS == 0) {
            // Where it is any, `general` asks.
            if at(*a) < BOUND && at(*b) < BOUND {
                s.edge(at(*a), at(*b), tk, Why::Predicate);
            }
        }
        for (t, b) in needs.types.iter().filter(|x| x.1 & PERHAPS == 0 && x.0 != Ty::NONE) {
            let Some(i) = t.param_row().map(|i| i as usize) else {
                continue;
            };
            if at(*b) < BOUND && i < params.len() {
                self.all_outlive(s, params[i], parts[i], at(*b), tk, Why::Predicate);
            }
        }
        let sig: Rc<Sig> = Sig {
            n: needs.head.n,
            asks: needs.asks.clone(),
            whole: needs.whole.clone(),
            ..Default::default()
        }
        .into();
        self.items_live(s, &sig, &needs.types, own, &parts, params, tk);
        let here = s.sig.clone().unwrap_or_default();
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            if is_fn_trait(b.tr) {
                self.impl_calls(s, im, b, params, own, &parts, tk);
            } else {
                self.bound_asks(s, &here, b, &sig, own, &parts, params, tk);
            }
        }
    }
    /// `F: Fn(I) -> O` of an impl: what stands for `F` is called with an `I`.
    fn impl_calls(
        &mut self,
        s: &mut Lives,
        im: TImplId,
        b: &Bound,
        params: &[Ty],
        own: &[u32],
        parts: &[&[u32]],
        tk: u32,
    ) {
        let g = self.g;
        let (who, takes) = {
            let l = g.trargs(b.tr.expect_trait(), &b.args);
            (l[0], l[1])
        };
        if mods(takes) != 0 || !matches!(g.kind(takes), Tk::Tuple(..)) {
            return;
        }
        let part = |me: &mut Self, s: &mut Lives, t: Ty, said: Option<&Pat>| {
            let mut p = Pat::default();
            match said {
                Some(said) => p = said.clone(),
                None => me.fx.unknown(t, &mut p.l, &mut p.tys),
            }
            me.asked(s, &p, t, own, parts, params)
        };
        // Only the text knows the `'f` of `for<'f> Fn(T::Of<'f>)`.
        let needs = self.fx.known_needs(im);
        // `F: Fn(P) + Fn(P::Of<'_>)`: the one for these types; behind them is the result.
        let same = |a: &&Ask| a.who == who && b.tr == a.tr && a.sugar.starts_with(g.tuple_of(takes));
        let ask = needs.iter().flat_map(|n| n.asks.iter().chain(&n.whole)).find(same);
        let Some(f) = part(self, s, who, None) else { return };
        if s.clos.contains_key(&f.ty) {
            return self.called_back(s, b, ask, own, parts, params, tk);
        }
        let given: Vec<Option<Full>> = g
            .tuple_of(takes)
            .iter()
            .enumerate()
            .map(|(i, t)| part(self, s, *t, ask.and_then(|a| a.args.get(i))))
            .collect();
        let Some((takes, _)) = self.fn_type(&f).or_else(|| self.opaque_fn(s, &f)) else {
            return;
        };
        let known = |f: &Full| f.l.iter().all(|x| *x < BOUND);
        for (from, to) in given.into_iter().flatten().zip(takes.into_iter().flatten()) {
            if known(&from) && known(&to) {
                self.relate(s, &from, &to, CO, tk, Why::Predicate);
            }
        }
    }
    /// The bounds on `who` that say nothing of lifetimes, as `T: Sub`: they are not in `Sig::asks`, but `trait Sub:
    /// Tr<'static>` may say something.
    fn plain_asks(&mut self, who: Ty) -> Vec<Ask> {
        let g = self.g;
        let plain = |b: &Bound| {
            b.tr.is_trait()
                && g.traits[b.tr.expect_trait()].np == 1
                && g.lifes_of(g.traits[b.tr.expect_trait()].lt).is_empty()
        };
        let l: Vec<Bound> = self.fx.env.iter().filter(|b| plain(b)).copied().collect();
        let l = l.into_iter().filter(|b| self.full(b.args) == who);
        l.map(|b| Ask::plain(who, b.tr.expect_trait())).collect()
    }
    /// What holds as a bound says so has the lifetimes and types of that bound, if there is just one: `of[0]: tr<lifes,
    /// of[1..]>`.
    pub(super) fn by_ask(
        &mut self,
        s: &mut Lives,
        here: &Sig,
        tr: TraitId,
        lifes: &[u32],
        of: &[Full],
        tk: u32,
    ) -> bool {
        let g = self.g;
        let types: Vec<Ty> = of[1..].iter().map(|x| x.ty).collect();
        let same = |a: &&Ask| given_these(g, a, &types);
        // `where &'a T: Tr`: it has the trait with this lifetime, if nothing else says so.
        let own = |a: &&Ask| !a.names_nothing(g) && a.who == of[0].ty && a.tr == tr && a.own.len() == of[0].l.len();
        let mut whole = here.whole.iter().filter(own).filter(same);
        let whole = whole.next().filter(|_| whole.next().is_none());
        if let Some(a) = whole {
            if a.own.iter().all(|x| *x < BOUND) {
                for (x, y) in a.own.iter().zip(of[0].l.iter()).filter(|(x, y)| x != y) {
                    s.edge(*x, *y, tk, Why::Predicate);
                    s.edge(*y, *x, tk, Why::Predicate);
                }
            }
        }
        let mut asks = here.asks.iter().filter(|a| a.who == of[0].ty && a.tr == tr).filter(same);
        let above;
        // An object and an `impl Tr<&'a u8>` say it themselves.
        let own = self.object_ask(&of[0]).or_else(|| self.hidden_ask(s, &of[0], tr));
        let own = own.or_else(|| self.declared_ask(s, &of[0], tr));
        let own = own.and_then(|a| {
            if a.tr == tr {
                return Some(a).filter(|a| given_these(g, a, &types));
            }
            self.fx.above_with(&a, tr, Some(&types), 0)
        });
        let ask = match (asks.next(), asks.next()) {
            _ if own.is_some() => own.as_ref().unwrap(),
            (Some(ask), None) => ask,
            // `T: Tr<'a> + Tr<'b>` decides nothing.
            (Some(_), Some(_)) => return false,
            _ if whole.is_some() => whole.unwrap(),
            // `T: Sub<'a>` with `trait Sub<'a>: Tr<'a>`.
            (None, _) if lifes.len() + of.len() > 1 => {
                let mut asks: Vec<Ask> = here.asks.iter().filter(|a| a.who == of[0].ty).cloned().collect();
                asks.extend(self.plain_asks(of[0].ty));
                // Or its own trait declares it: `type Any: Bo<'p, Pa>`.
                let declared = self.fx.declared_among(&here.asks, of[0].ty);
                let itself = declared.iter().find(|a| a.tr == tr && given_these(g, a, &types)).cloned();
                asks.extend(declared);
                let mut find = |types: Option<&[Ty]>| {
                    let mut up = || asks.iter().find_map(|a| self.fx.above_with(a, tr, types, 0));
                    itself.clone().or_else(&mut up)
                };
                let exact = find(Some(&types[..]));
                let is_exact = exact.is_some();
                let Some(a) = exact.or_else(|| find(None)) else {
                    return false;
                };
                // With other types it is another bound, as `Num: TryFrom<u8>` for a `T: Num + TryFrom<&'a Big>`.
                let other = |me: &mut Self| {
                    a.args.len() != types.len() || a.args.iter().zip(&types).any(|(p, t)| me.said(p, *t).is_none())
                };
                if !is_exact && other(self) {
                    return false;
                }
                above = a;
                &above
            }
            (None, _) => return false,
        };
        // Those of a `for<'a>` are others at each use, but the same in all of the bound.
        let mut own: HashMap<u32, u32> = HashMap::default();
        for (a, b) in ask.lifes.iter().zip(lifes) {
            if *b == UNKNOWN || *a == BOUND || *a == UNKNOWN {
                continue;
            }
            let a = if *a < BOUND {
                *a
            } else {
                *own.entry(*a).or_insert_with(|| s.fresh())
            };
            s.edge(a, *b, tk, Why::Predicate);
            s.edge(*b, a, tk, Why::Predicate);
        }
        for (p, b) in ask.args.iter().zip(&of[1..]) {
            let Some(mut a) = self.said(p, b.ty) else {
                s.lose([b.ty, Ty::NONE]);
                continue;
            };
            // `T: for<'a> Tr<&'a u8>` is asked for: that is left to `general`.
            if a.l.contains(&BOUND) || b.l.iter().any(|x| *x > BOUND && *x != UNKNOWN) {
                continue;
            }
            // `T::V<'a>: Add` is `Add<Self>`.
            if a.l.contains(&UNKNOWN) && b.ty == of[0].ty {
                a.l = of[0].l.clone();
            }
            a.l =
                a.l.iter()
                    .map(|x| {
                        if *x < BOUND || *x == UNKNOWN {
                            *x
                        } else {
                            *own.entry(*x).or_insert_with(|| s.fresh())
                        }
                    })
                    .collect();
            self.relate(s, &a, b, INV, tk, Why::Predicate);
        }
        true
    }
    /// The type that is bound, where the text says something of its lifetimes.
    pub(super) fn bound_whole(&mut self, a: &Ask) -> Option<Pat> {
        if a.said.is_some() || a.own.is_empty() {
            return a.said.clone();
        }
        let mut p = Pat::default();
        self.fx.unknown(a.who, &mut p.l, &mut p.tys);
        if p.l.iter().filter(|x| **x == UNKNOWN).count() != a.own.len() {
            return None;
        }
        let mut own = a.own.iter();
        for x in p.l.iter_mut().filter(|x| **x == UNKNOWN) {
            *x = *own.next()?;
        }
        Some(p)
    }
    fn bound_asks(
        &mut self,
        s: &mut Lives,
        here: &Sig,
        b: &Bound,
        sig: &Rc<Sig>,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        let g = self.g;
        let whole = |me: &mut Self, s: &mut Lives, t: Ty| {
            let mut p = Pat::default();
            me.fx.unknown(t, &mut p.l, &mut p.tys);
            // `where Rest<'a, T>: Tr` says which lifetimes it has.
            let open = p.l.iter().filter(|x| **x == UNKNOWN).count();
            if let Some(a) = sig.whole.iter().find(|a| a.who == t && a.own.len() == open) {
                p.l.iter_mut().filter(|x| **x == UNKNOWN).zip(&a.own).for_each(|(x, y)| *x = *y);
            }
            me.asked(s, &p, t, own, parts, args)
        };
        if b.tr.is_trait() {
            let x = &g.traits[b.tr.expect_trait()];
            if is_fn_trait(b.tr) {
                return;
            }
            let l = g.trargs(b.tr.expect_trait(), &b.args).to_vec();
            if x.np < 2 && x.lt == 0 {
                let around = self.given.replace(sig.clone());
                // `where Access<'a>: Any` says which lifetimes it means.
                let said = sig.whole.iter().find(|a| a.who == l[0] && b.tr == a.tr);
                let who = match said.and_then(|a| self.bound_whole(a)) {
                    Some(p) => self.asked(s, &p, l[0], own, parts, args),
                    None => whole(self, s, l[0]),
                };
                self.given = around;
                let Some(who) = who else { return };
                let who = [who];
                return self.has_trait(s, here, b.tr.expect_trait(), &[], &who, tk);
            }
            // `I: Compare<char> + Compare<&'a str>`: the one for these types.
            let ask = sig
                .asks
                .iter()
                .chain(&sig.whole)
                .find(|a| a.who == l[0] && b.tr == a.tr && given_these(g, a, &l[1..]));
            // `T: Up<'a>`; with a `for<'a>` nothing is asked of the lifetimes here.
            if x.np < 2 && !ask.is_some_and(|a| a.lifes.iter().any(|x| *x < BOUND)) {
                return;
            }
            // `for<'a> T::Of<'a>: Tr<u8>` is left to `general`.
            let who = ask.and_then(|a| self.bound_whole(a));
            if who.as_ref().is_some_and(|p| {
                p.l.iter()
                    .any(|x| matches!(slot(*x), Slot::Region(x) if x > BOUND && x != UNKNOWN))
            }) {
                return;
            }
            // `S: Into<Doc<Self::Item>>` in a trait: the lifetimes of that are those of the trait here.
            let around = self.given.replace(sig.clone());
            let l: Option<Vec<Full>> = l
                .into_iter()
                .enumerate()
                .map(|(i, t)| match ask.and_then(|a| if i == 0 { who.as_ref() } else { a.args.get(i - 1) }) {
                    Some(p) => self.asked(s, p, t, own, parts, args),
                    None => whole(self, s, t),
                })
                .collect();
            self.given = around;
            let Some(l) = l else { return s.lose([b.args, Ty::NONE]) };
            // One of a `for<'a>` is left to `general`.
            let life = |x: &u32| {
                if *x == STATIC {
                    STATIC
                } else {
                    own.get((*x as usize).wrapping_sub(1)).copied().unwrap_or(UNKNOWN)
                }
            };
            let lifes: Vec<u32> = ask.map_or(vec![], |a| a.lifes.iter().map(life).collect());
            return self.has_trait(s, here, b.tr.expect_trait(), &lifes, &l, tk);
        }
        // `I: Iterator<Item = T>`.
        let it = b.tr.expect_item();
        if b.tr.as_operator().is_some() || g.atys[it].np != 0 || it == g.traits[FNONCE].t0 {
            return;
        }
        let l = g.tuple_of(b.args);
        let (of, is) = (l[0], l[1]);
        let types = g.trargs(g.trait_of(it), &of);
        let said = self
            .item_said(&sig.asks, it, types)
            .or_else(|| self.item_said(&sig.whole, it, types));
        // `V: Tr<'a>, V::P: Tr<'a, P = V::P>`: the lifetimes of `V::P` are those of the bound on `V`.
        let around = self.given.replace(sig.clone());
        let is = match said {
            Some((_, x)) => self.asked(s, &x.1, is, own, parts, args),
            None => whole(self, s, is),
        };
        self.given = around;
        let Some(mut is) = is else {
            return s.lose([b.args, Ty::NONE]);
        };
        if is.l.is_empty() {
            return;
        }
        let around = self.given.replace(sig.clone());
        let of: Option<Vec<Full>> = g
            .trargs(g.trait_of(it), &of)
            .to_vec()
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                // `Q: Div<Ratio, Output = P>`: the text knows what `Ratio` is.
                let ask = said.filter(|(a, _)| g.atys[it].of.peek().is_trait(a.tr));
                match ask.and_then(|(a, _)| a.args.get(i.wrapping_sub(1))) {
                    Some(p) if !regions_of(p).iter().any(|x| matches!(*x, BOUND | UNKNOWN)) => {
                        self.asked(s, p, t, own, parts, args)
                    }
                    // `T::Item<'static>: Tr<Item<'a> = T>`
                    _ => match ask.filter(|_| i == 0).and_then(|(a, _)| self.bound_whole(a)) {
                        Some(p) => self.asked(s, &p, t, own, parts, args),
                        None => whole(self, s, t),
                    },
                }
            })
            .collect();
        self.given = around;
        // `called_as` knows more of the closures given for an `AsyncFn`.
        if self.fx.async_fns(g.trait_of(it)) && of.as_ref().is_some_and(|of| s.clos.contains_key(&of[0].ty)) {
            return;
        }
        // Those of `I: for<'a> Tr<'a, Item = &'a u8>` are others here, and then again what they were.
        let mut any = vec![];
        // Also the one of `for<'a> &'a T: Tr<Item = &'a u8>`.
        let of = of.map(|mut of| {
            for x in &mut of {
                let mut one = |y: &u32| {
                    if *y <= BOUND || *y == UNKNOWN {
                        return *y;
                    }
                    let known = any.iter().find(|a: &&(u32, u32)| a.0 == *y).map(|a| a.1);
                    known.unwrap_or_else(|| {
                        any.push((*y, s.fresh()));
                        any.last().unwrap().1
                    })
                };
                x.l = x.l.iter().map(&mut one).collect();
            }
            of
        });
        let lifes = said
            .filter(|(a, _)| g.atys[it].of.peek().is_trait(a.tr))
            .map_or(vec![], |(a, _)| a.lifes.clone());
        let lifes: Vec<u32> = lifes
            .into_iter()
            .map(|x| match x {
                STATIC | BOUND | UNKNOWN => x,
                x if x < BOUND => own.get(x as usize - 1).copied().unwrap_or(UNKNOWN),
                x => {
                    let known = any.iter().find(|y: &&(u32, u32)| y.0 == x).map(|y| y.1);
                    known.unwrap_or_else(|| {
                        any.push((x, s.fresh()));
                        any.last().unwrap().1
                    })
                }
            })
            .collect();
        // So is `'a` in `I: for<'a> Tr<Item<'a> = &'a u8>`, which `is` counts as one of the item's own.
        let mut gat: Vec<u32> = (0..g.own_life_count(it)).map(|_| s.fresh()).collect();
        if !gat.is_empty() {
            let named = said.and_then(|(a, _)| a.of_items.iter().find(|x| x.0 == g.atys[it].name));
            for (x, y) in gat.iter_mut().zip(named.map_or(&[][..], |x| &x.1)).filter(|(_, y)| **y < BOUND) {
                *x = match *y {
                    STATIC => STATIC,
                    y => own.get(y as usize - 1).copied().unwrap_or(UNKNOWN),
                };
            }
            let named = |i: usize| named.is_some_and(|x| x.1.get(i).is_some_and(|y| *y < BOUND));
            let fresh = gat.iter().enumerate().filter(|x| !named(x.0));
            any = fresh.map(|(i, x)| (BOUND + 1 + i as u32, *x)).collect();
        }
        // `F: Files<'f, Id = I>` where `I` stands for `<F as Files<'f>>::Id` itself, which no impl tells: its slots are
        // these.
        let still = matches!(g.kind(is.ty), Tk::Proj(x, _) if mods(is.ty) == 0 && x == it);
        let held = |of: &[Full]| {
            [&gat[..], &lifes]
                .into_iter()
                .chain(of.iter().map(|x| &x.l[..]))
                .flatten()
                .copied()
                .collect()
        };
        let Some(mut l) = of
            .and_then(|of| self.project(s, it, &lifes, &gat, &of).or_else(|| still.then(|| held(&of))))
            .map(|mut l: Vec<u32>| {
                // What the types of the trait hold counts only if the slots do.
                if still {
                    l.truncate(is.l.len());
                }
                l
            })
            .filter(|l| l.len() == is.l.len())
        else {
            return s.lose([b.args, is.ty]);
        };
        let mut to = is.l.to_vec();
        for (x, y) in l.iter_mut().zip(&mut to) {
            let for_any = any.iter().find(|a| a.1 == *x).map(|a| a.0);
            if for_any == Some(*y) {
                (*x, *y) = (STATIC, STATIC);
            } else if *x == UNKNOWN || *y == BOUND {
                if x != y {
                    s.lose([b.args, is.ty]);
                }
            } else if for_any.is_some() || *y > BOUND && *y != UNKNOWN && x != y {
                // No single lifetime is as long as any.
                s.narrow.push((None, tk));
                (*x, *y) = (STATIC, STATIC);
            }
        }
        is.l = to.into();
        let a = Full { ty: is.ty, l: l.into() };
        self.relate(s, &a, &is, INV, tk, Why::Predicate);
    }
    /// The bound among `asks` that says what the associated type `it` is for these types, and what it says. With `Q:
    /// Add<Output = Q> + Div<R, Output = P>` two have the same name.
    fn item_said<'a>(&self, asks: &'a [Ask], it: ATyId, types: &[Ty]) -> Option<(&'a Ask, &'a (u32, Pat))> {
        let g = self.g;
        let (tr, name) = (g.trait_of(it), g.atys[it].name);
        let has_own = |tr: TraitId| {
            let x = &g.traits[tr];
            x.t0.run(x.nt).any(|i| g.atys[i].name == name)
        };
        let says = |a: &'a Ask| Some((a, a.items.iter().find(|x| x.0 == name)?));
        let all = || asks.iter().filter(|a| a.who == types[0]);
        let exact = all().filter(|a| a.tr == tr && given_these(g, a, &types[1..])).find_map(says);
        // `T: Sub<Item = X>` with `trait Sub: Iterator`.
        exact.or_else(|| all().filter(|a| a.tr != tr && !has_own(a.tr)).find_map(says))
    }
    /// What the bound `F: Fn(T) -> U` of a fn that is called says of the closure that is given for `F`.
    fn called_back(
        &mut self,
        s: &mut Lives,
        b: &Bound,
        said: Option<&Ask>,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        let g = self.g;
        let out = b.tr == Asks::item(g.traits[FNONCE].t0);
        if !out && !is_fn_trait(b.tr) {
            return;
        }
        let list = |t: Ty| match g.kind(t) {
            Tk::Tuple(..) if mods(t) == 0 => g.tuple_of(t).to_vec(),
            _ => vec![],
        };
        let l = list(b.args);
        let (who, what) = if out { (list(l[0])[0], l[1]) } else { (l[0], l[1]) };
        let Some(Tk::Param(i)) = g.itself(who) else {
            return;
        };
        let Some(&is) = args.get(i as usize) else { return };
        let part = |me: &mut Self, s: &mut Lives, t: Ty| {
            let mut p = Pat::default();
            me.fx.unknown(t, &mut p.l, &mut p.tys);
            me.asked(s, &p, t, own, parts, args)
        };
        let Some(c) = s.clos.get(&is).cloned() else {
            if !out || mods(is) != 0 || !matches!(g.itself(is), Some(Tk::FnDef(..))) {
                return;
            }
            let given: Vec<_> = list(list(l[0])[1]).into_iter().map(|t| part(self, s, t)).collect();
            if let Some(a) = self.item_gives(s, is, &given) {
                if let Some(b) = part(self, s, what) {
                    self.relate(s, &a, &b, CO, tk, Why::Boring);
                }
            }
            return;
        };
        if out {
            let a = self.held(s, c.ret);
            if let (Some(b), Some(a)) = (part(self, s, what), s.one_call(c.own, vec![], a).1) {
                self.relate(s, &a, &b, CO, tk, Why::Boring);
            }
            return;
        }
        let to: Vec<u32> = self.fx.tl.asked_of(c.own).iter().map(|x| x.1).collect();
        let to = to.into_iter().map(|n| self.held(s, n)).collect();
        let to = s.one_call(c.own, to, None).0;
        for (i, (t, b)) in list(what).iter().zip(to).enumerate() {
            let a = match said.and_then(|a| a.args.get(i)) {
                // What it is given with any lifetime the closure takes with any.
                Some(p) => self.asked(s, p, *t, own, parts, args).map(|mut a| {
                    a.l = a.l.iter().map(|x| if *x <= BOUND { *x } else { s.fresh() }).collect();
                    a
                }),
                None => part(self, s, *t),
            };
            if let (Some(a), Some(b)) = (a, b) {
                self.relate(s, &a, &b, CO, tk, Why::Boring);
            }
        }
    }
    /// The `async` block that closure `c` returns.
    fn future_of(&self, s: &Lives, c: &Inner) -> Option<Rc<Inner>> {
        s.clos.get(&self.ty(c.ret)).cloned()
    }
    /// The closure `c` returns the future of a fn, as `|| self.reader.open()` for an `AsyncFn() -> to`.
    fn future_gives(&mut self, s: &mut Lives, c: &Inner, to: Option<Full>, tk: u32) {
        let Some(to) = to.filter(|x| !x.l.is_empty()) else {
            return;
        };
        let output = self.g.traits[self.fx.lang_tr(La::FUTURE)].t0;
        let from = self.held(s, c.ret).and_then(|x| self.project(s, output, &[], &[], &[x]));
        match from.filter(|l| l.len() == to.l.len() && to.l.iter().all(|x| *x < BOUND)) {
            Some(l) => self.relate(s, &Full { ty: to.ty, l: l.into() }, &to, CO, tk, Why::Boring),
            None => s.lose([c.ty, Ty::NONE]),
        }
    }
    /// The associated type `Output` of `Fn` and its like.
    fn output_of(&self, tr: TraitId) -> Option<ATyId> {
        let x = &self.g.traits[tr];
        x.t0.run(x.nt).find(|i| self.g.atys[*i].name == s::OUTPUT)
    }
    /// The same by what the text says of its lifetimes. False if there is none.
    fn called_as(
        &mut self,
        s: &mut Lives,
        b: &Bound,
        bounds: &[Bound],
        sig: &Rc<Sig>,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) -> bool {
        let g = self.g;
        // `Fn(T) -> U` and its like, or `AsyncFn(T) -> U`.
        let of = match b.tr.get() {
            Asked::Trait(tr) => tr,
            Asked::Item(it) => g.trait_of(it),
            Asked::Operator(_) => return false,
        };
        let asy = self.fx.async_fns(of);
        let first = if asy { self.fx.lang_tr(La::ASYNC_ONCE) } else { FNONCE };
        if !asy && !is_fn_trait(of) {
            return false;
        }
        let once = self.output_of(first);
        if !b.tr.is_trait() && Some(b.tr) != once.map(Asks::item) {
            return false;
        }
        let whole = if b.tr.is_trait() { b.args } else { g.tuple_of(b.args)[0] };
        let l = g.trargs(first, &whole);
        let Some(ask) = sig.asks.iter().find(|a| {
            a.who == l[0]
                && if asy {
                    self.fx.async_fns(a.tr)
                } else {
                    is_fn_trait(a.tr)
                }
        }) else {
            return false;
        };
        // The trait and its `Output` come one after the other: both are done with the trait.
        if !b.tr.is_trait() {
            return true;
        }
        let Some(&is) = args.get(ask.who.param_number() as usize) else {
            return true;
        };
        let of = parts.get(ask.who.param_number() as usize).map_or(vec![], |l| l.to_vec());
        let Some(to) = self.callee(s, is, of) else {
            return true;
        };
        if l[1] != t::UNIT && (mods(l[1]) != 0 || !matches!(g.itself(l[1]), Some(Tk::Tuple(..)))) {
            return true;
        }
        // `F: Fn(&mut A::Item)` with `A: Tr<'a>`: the lifetimes of the item are those of that bound.
        let around = self.given.replace(sig.clone());
        let params: Vec<_> = g
            .tuple_of(l[1])
            .to_vec()
            .into_iter()
            .zip(&ask.args)
            .map(|(t, p)| self.asked(s, p, t, own, parts, args))
            .collect();
        let out = bounds
            .iter()
            .filter(|b| Some(b.tr) == once.map(Asks::item))
            .map(|b| g.tuple_of(b.args))
            .find(|x| g.trargs(first, &x[0])[0] == l[0])
            .map(|x| x[1]);
        let ret = if let (Some((_, p)), Some(t)) = (ask.items.first(), out) {
            self.asked(s, p, t, own, parts, args)
        } else {
            None
        };
        self.given = around;
        self.takes_these(s, &to, params, ret, asy, tk);
        true
    }
    /// `F: Handler` with `trait Handler: Fn(&u8)`: what is given for `F` is asked for by that trait.
    fn called_above(
        &mut self,
        s: &mut Lives,
        b: &Bound,
        sig: &Rc<Sig>,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        if is_fn_trait(b.tr) {
            return;
        }
        if !b
            .tr
            .as_trait()
            .is_some_and(|of| FN_TRAITS.into_iter().any(|tr| self.asks_for(of, tr, 0)))
        {
            return;
        }
        let who = self.g.trargs(b.tr.expect_trait(), &b.args)[0];
        let Some(i) = who.param_row().filter(|i| (*i as usize) < args.len()) else {
            return;
        };
        let of = parts.get(i as usize).map_or(vec![], |l| l.to_vec());
        let Some(to) = self.callee(s, args[i as usize], of) else {
            return;
        };
        // One that has no lifetimes itself is not kept.
        let said = sig.asks.iter().find(|a| b.tr == a.tr && a.who == who).cloned();
        let said = said.unwrap_or_else(|| Ask::plain(who, b.tr.expect_trait()));
        let up = FN_TRAITS.into_iter().rev().find_map(|tr| self.fx.above(&said, tr, 0));
        let Some(up) = up.filter(|up| up.sugar.len() >= up.args.len()) else {
            return s.lose([to.ty, Ty::NONE]);
        };
        let around = self.given.replace(sig.clone());
        let mut part = |me: &mut Self, p: &Pat, i: usize| {
            let t = *up.sugar.get(i)?;
            let t = me.fx.nz_or(t);
            me.asked(s, p, t, own, parts, args)
        };
        let params: Vec<_> = up.args.iter().enumerate().map(|(i, p)| part(self, p, i)).collect();
        let ret = up.items.first().and_then(|x| part(self, &x.1, up.args.len()));
        self.given = around;
        self.takes_these(s, &to, params, ret, false, tk);
    }
    /// Is there something in the type that can be called and says which lifetimes it takes?
    pub(super) fn holds_code(&self, s: &Lives, t: Ty) -> bool {
        mods(t) == 0 && (matches!(self.g.kind(t), Tk::FnDef(..) | Tk::FnPtr(..)) || s.clos.contains_key(&t))
            || self.g.opened(t).parts.into_iter().any(|t| self.holds_code(s, t))
    }
    /// What is called if one calls a value of the type `ty` with the lifetimes `l`, behind references and a `Box`: a
    /// closure, a fn or a pointer to one.
    pub(super) fn callee(&self, s: &Lives, ty: Ty, l: Vec<u32>) -> Option<Full> {
        let l: Vec<u32> = l.iter().map(|x| s.stands_for.get(x).copied().unwrap_or(*x)).collect();
        let mut to = Full { ty, l: l.into() };
        while mods(to.ty) != 0 && self.g.deref(to.ty).0 <= MUTREF || mods(to.ty) == 0 && self.g.is_box(to.ty) {
            let l = self.segments(&to).1[0].into();
            let ty = if mods(to.ty) != 0 {
                self.g.deref(to.ty).1
            } else {
                self.g.boxed(to.ty)
            };
            to = Full { ty, l };
        }
        let item = mods(to.ty) == 0 && matches!(self.g.kind(to.ty), Tk::FnDef(..));
        (item || s.clos.contains_key(&to.ty) || self.fn_type(&to).is_some()).then_some(to)
    }
    /// `to` is called with values of the types `params`, and what it gives is taken for a `ret`.
    pub(super) fn takes_these(
        &mut self,
        s: &mut Lives,
        to: &Full,
        params: Vec<Option<Full>>,
        ret: Option<Full>,
        asy: bool,
        tk: u32,
    ) {
        match s.clos.get(&to.ty).cloned() {
            // An `async` closure returns a future, which is what gives the result.
            Some(c) if asy => match self.future_of(s, &c) {
                Some(f) => self.closure_as(
                    s,
                    &Inner { own: if f.asy { f.own } else { c.own }, ret: f.ret, ..(*c).clone() },
                    (params, ret),
                    tk,
                ),
                None => {
                    self.closure_as(s, &c, (params, None), tk);
                    self.future_gives(s, &c, ret, tk);
                }
            },
            Some(c) => self.closure_as(s, &c, (params, ret), tk),
            None if self.fn_type(to).is_some() => self.pointer_as(s, to, params, ret, Some(FN), tk),
            None => {
                if let Some(b) = &ret {
                    if let Some(a) = self.item_gives(s, to.ty, &params) {
                        self.relate(s, &a, b, CO, tk, Why::Boring);
                    }
                }
                self.item_as(s, to.ty, params, ret, tk);
            }
        }
    }
    /// The same for a fn item, whose type is `t`.
    fn item_as(&mut self, s: &mut Lives, t: Ty, params: Vec<Option<Full>>, ret: Option<Full>, tk: u32) {
        let Some(Tk::FnDef(i, a)) = self.g.itself(t) else {
            return;
        };
        let fun = &self.g.fns[i];
        // Which impl it is of, and what an `async fn` gives, is not said by its own text.
        if fun.of_trait().is_some() {
            return;
        }
        let Some(sig) = self.fx.known_sig(i) else { return };
        if sig.hides.is_some() || sig.out.is_some() || sig.params.len() != params.len() {
            return;
        }
        let start = s.edges.len();
        let own: Vec<u32> = (1..sig.n).map(|_| s.fresh()).collect();
        // The type does not say which lifetimes its arguments have.
        let args: Vec<Ty> = if a == t::UNIT {
            vec![]
        } else {
            self.g.tuple_of(a).to_vec()
        };
        let parts: Vec<Full> = args.iter().map(|t| self.new_lives(s, *t)).collect();
        let parts: Vec<&[u32]> = parts.iter().map(|x| &*x.l).collect();
        let around = self.given.replace(sig.clone());
        let types = self.g.list(fun.params);
        let own_types = types.iter().copied().zip(&sig.params);
        // Without a word on the result it may be anything.
        let none = Pat::default();
        let own_types = own_types.chain([ret.as_ref().map_or((t::UNIT, &none), |_| (fun.ret, &sig.ret))]);
        let given: Option<Vec<Full>> = own_types.map(|(t, p)| self.asked(s, p, t, &own, &parts, &args)).collect();
        self.given = around;
        let unit = || Full { ty: t::UNIT, l: [].into() };
        let of: Option<Vec<Full>> = params.into_iter().chain([Some(ret.unwrap_or_else(unit))]).collect();
        if let (Some(given), Some(of)) = (given, of) {
            let late: Vec<u32> = own.iter().zip(&sig.late[1..]).filter(|x| *x.1).map(|x| *x.0).collect();
            self.for_any_call(s, of, given, (Some(FN), start), &late, tk);
        }
    }
    /// The same for the pointer `f`.
    fn pointer_as(
        &mut self,
        s: &mut Lives,
        f: &Full,
        params: Vec<Option<Full>>,
        ret: Option<Full>,
        tr: Option<TraitId>,
        tk: u32,
    ) {
        let Some((takes, gives)) = self.fn_type(f) else { return };
        if takes.len() != params.len() {
            return;
        }
        let start = s.edges.len();
        let (mut of, mut given, mut own) = (vec![], vec![], HashMap::<u32, u32>::default());
        let unit = || Some(Full { ty: t::UNIT, l: [].into() });
        let last = if ret.is_some() { (ret, gives) } else { (unit(), unit()) };
        for (x, y) in params.into_iter().zip(takes).chain([last]) {
            let (Some(x), Some(mut y)) = (x, y) else {
                return s.lose([f.ty, Ty::NONE]);
            };
            let now = |x: &u32| {
                if *x > BOUND && *x != UNKNOWN {
                    *own.entry(*x).or_insert_with(|| s.fresh())
                } else {
                    *x
                }
            };
            y.l = y.l.iter().map(now).collect();
            of.push(x);
            given.push(y);
        }
        if of.len() == given.len() && !of.is_empty() {
            let late: Vec<u32> = own.into_values().collect();
            self.for_any_call(s, of, given, (tr, start), &late, tk);
        }
    }
    /// Closure `c` is given for a fn with these parameters and this result, in which each lifetime above `BOUND` is
    /// any.
    fn closure_as(&mut self, s: &mut Lives, c: &Inner, (params, ret): (Vec<Option<Full>>, Option<Full>), tk: u32) {
        let mut any = s.asked.remove(&c.own).unwrap_or_default();
        let to: Vec<(u32, u32)> = self.fx.tl.asked_of(c.own).iter().map(|x| (x.1, x.2)).collect();
        // Its own text says what it takes: for any lifetime, of which one from outside is one.
        let free = to.iter().any(|x| x.1 > ALONE);
        if to.iter().any(|x| x.1 == ALONE) {
            if let Some(l) = params.iter().cloned().collect::<Option<Vec<Full>>>() {
                self.takes_any(s, c.ty, &l, tk);
            }
        }
        let has: Vec<Option<Full>> = to.iter().map(|x| self.held(s, x.0)).collect();
        if free && several_for_one(&params, &has) {
            // `|x: &W| ..` takes a `&'x W<'y>` for any two, so also where one is both: called with these.
            let gives = ret.as_ref().and_then(|_| self.held(s, c.ret));
            let first = s.n as usize;
            let (has, gives) = s.one_call(c.own, has, gives);
            // They are the closure's, not from outside of it.
            s.own[first..].fill(c.own);
            for (a, b) in params.into_iter().zip(has) {
                if let (Some(a), Some(b)) = (a, b) {
                    let a = self.for_any(s, a, c.own, &mut any);
                    self.relate(s, &a, &b, CO, tk, Why::Boring);
                    self.given_by(s, &a);
                }
            }
            if let (Some(a), Some(b)) = (gives, ret) {
                let b = self.for_any(s, b, c.own, &mut any);
                self.relate(s, &a, &b, CO, tk, Why::Boring);
                self.given_by(s, &b);
            }
            s.asked.insert(c.own, any);
            return;
        }
        let mut one: HashMap<u32, u32> = HashMap::default();
        for (a, (n, _)) in params.into_iter().zip(to) {
            let (Some(a), Some(mut b)) = (a, self.held(s, n)) else {
                continue;
            };
            if free {
                self.for_one(s, &mut b, Some(&a), c.own, &mut one);
            }
            if a.l.len() == b.l.len() {
                for (x, y) in a.l.iter().zip(b.l.iter()) {
                    if *x > BOUND && s.is_any(*y, c.own) {
                        any.entry(*x).or_insert(*y);
                    }
                }
            }
            let a = self.for_any(s, a, c.own, &mut any);
            self.relate(s, &a, &b, CO, tk, Why::Boring);
            self.given_by(s, &a);
        }
        let (Some(b), Some(mut a)) = (ret, self.held(s, c.ret)) else {
            s.asked.insert(c.own, any);
            return;
        };
        if free {
            self.for_one(s, &mut a, None, c.own, &mut one);
        }
        // What it returns may have a lifetime of its parameters then.
        if a.l.len() == b.l.len() {
            for (x, y) in a.l.iter().zip(b.l.iter()) {
                if *y > BOUND && *x < BOUND {
                    s.own[*x as usize] = c.own;
                }
            }
        }
        let b = self.for_any(s, b, c.own, &mut any);
        s.asked.insert(c.own, any);
        self.relate(s, &a, &b, CO, tk, Why::Boring);
        self.given_by(s, &b);
    }
    /// The type `a`, which a closure is asked to take or to give, is one that there can be: who calls it has to see to
    /// that.
    fn given_by(&mut self, s: &mut Lives, a: &Full) {
        if a.ty.is_local() {
            return;
        }
        let p = self.pattern_of(a);
        let mut more = Implied::default();
        self.fx.implied(a.ty, &p.l, &p.tys, &mut more);
        // Between two lifetimes of the fn it says nothing in the body: who makes the closure has to know that.
        let of_fn = s.sig.as_ref().map_or(0, |x| x.n);
        let own = |x: &(u32, u32)| x.0 >= of_fn || x.1 >= of_fn;
        s.given
            .extend(more.outlives.into_iter().filter(|x| x.1 & PERHAPS == 0 && own(x)));
        s.given_types.extend(more.types);
    }
    /// In the type `b` of closure `own`: a new lifetime for each that is any and is asked for as one from outside, by
    /// `a` or, for what it returns, by its parameters.
    fn for_one(&mut self, s: &mut Lives, b: &mut Full, a: Option<&Full>, own: u32, one: &mut HashMap<u32, u32>) {
        let mut l = b.l.to_vec();
        for (i, y) in l.iter_mut().enumerate() {
            let outside = a.is_some_and(|a| a.l.len() == b.l.len() && a.l[i] < BOUND);
            if outside && s.is_any(*y, own) {
                *y = *one.entry(*y).or_insert_with(|| s.fresh());
            } else if let Some(x) = one.get(y) {
                *y = *x;
            }
        }
        b.l = l.into();
    }
    /// The lifetimes of a bound that are any at each use, as closure `c` has to take them.
    fn for_any(&mut self, s: &mut Lives, mut a: Full, c: u32, any: &mut HashMap<u32, u32>) -> Full {
        let was = std::mem::replace(&mut s.cur, c);
        a.l =
            a.l.iter()
                .map(|x| {
                    if *x <= BOUND || *x == UNKNOWN {
                        *x
                    } else {
                        *any.entry(*x).or_insert_with(|| {
                            let r = s.fresh();
                            s.make_any(r, c);
                            r
                        })
                    }
                })
                .collect();
        s.cur = was;
        a
    }
    /// The same type, where each lifetime that it binds itself has a number above `BOUND`.
    fn numbered(&self, x: &Full) -> Full {
        let mut bound = vec![];
        self.g.bound_slots(x.ty, &mut 0, &mut bound);
        let mut l = x.l.to_vec();
        for (i, _, n) in bound.into_iter().filter(|b| b.1 == 0) {
            if let Some(y) = l.get_mut(i as usize) {
                *y = BOUND + 1 + n;
            }
        }
        Full { ty: x.ty, l: l.into() }
    }
    /// The parameters and the result of a pointer to a fn or an object of `Fn(..)`, where each lifetime that is any at
    /// each call has a number above `BOUND`.
    fn fn_type(&self, f: &Full) -> Option<(Vec<Option<Full>>, Option<Full>)> {
        if mods(f.ty) != 0 {
            return None;
        }
        let l = match self.g.tys[f.ty] {
            Tk::FnPtr(e, _) => {
                let n = marks(self.g.tuple_of(e)).0;
                self.g.tuple_of(e)[..=n].to_vec()
            }
            Tk::Dyn(d, e, _) if self.g.shape(d).0.is_some_and(is_fn_trait) => {
                let l = self.g.tuple_of(e);
                if l.len() != 2 {
                    return None;
                }
                self.g.tuple_of(l[0]).iter().copied().chain([l[1]]).collect()
            }
            _ => return None,
        };
        let mut bound = vec![];
        self.g.bound_slots(f.ty, &mut 0, &mut bound);
        let mut x = f.l.to_vec();
        // `for<'a> fn(&'a u8) -> <Y as Tr<'a>>::Out`: the type does not say where `'a` is in what that is, but if there
        // is just one it can be no other.
        let one = bound.iter().find(|b| b.1 == 0).map(|b| b.2);
        if let Some(n) = one.filter(|n| bound.iter().all(|b| b.1 != 0 || b.2 == *n)) {
            for (i, y) in x.iter_mut().enumerate() {
                if *y == BOUND && !bound.iter().any(|b| b.0 as usize == i) {
                    *y = BOUND + 1 + n;
                }
            }
        }
        // Nor may there be a mark at all, as in `fn(<Y as Tr<'a>>::Out)`: just one is one.
        let left = |x: &[u32]| {
            (0..x.len())
                .filter(|i| x[*i] == BOUND && !bound.iter().any(|b| b.0 as usize == *i))
                .count()
        };
        if one.is_none() && left(&x) == 1 {
            for (i, y) in x.iter_mut().enumerate() {
                if *y == BOUND && !bound.iter().any(|b| b.0 as usize == i) {
                    *y = BOUND + 1;
                }
            }
        }
        for (i, of, n) in bound {
            if let Some(y) = x.get_mut(i as usize) {
                if of == 0 {
                    *y = BOUND + 1 + n;
                }
            }
        }
        let mut at = x.len() - l.iter().map(|t| self.slots(*t) as usize).sum::<usize>().min(x.len());
        let mut r: Vec<Option<Full>> = l
            .iter()
            .map(|t| {
                let n = self.slots(*t) as usize;
                at += n;
                x.get(at - n..at).map(|l| Full { ty: *t, l: l.into() })
            })
            .collect();
        let ret = r.pop()?;
        Some((r, ret))
    }
    /// The same of an `impl Fn(..)` in the result of a fn, by the text of that.
    fn opaque_fn(&mut self, s: &mut Lives, f: &Full) -> Option<(Vec<Option<Full>>, Option<Full>)> {
        let g = self.g;
        let Some(Tk::Proj(it, args)) = g.itself(f.ty) else {
            return None;
        };
        let x = &g.atys[it];
        let (by, args) = (g.fn_that_hides(it)?, g.hidden_args(it, args));
        let sig = self.fx.known_sig(by)?;
        let asks = self.fx.asks_at(it, by, &sig);
        let (ask, takes, gives) = match asks.iter().find(|a| is_fn_trait(a.tr)) {
            Some(ask) => {
                let bounds = g.bounds.slice(x.b0 as usize, x.nb as usize);
                let b = bounds.iter().find(|b| b.tr == ask.tr)?;
                let gives = bounds.iter().find(|b| b.tr == Asks::item(g.traits[FNONCE].t0));
                let takes = g.trargs(b.tr.expect_trait(), &b.args)[1];
                let takes = if takes == t::UNIT {
                    vec![]
                } else {
                    g.tuple_of(takes).to_vec()
                };
                (ask.clone(), takes, gives.map(|b| g.tuple_of(b.args)[1]))
            }
            // `impl Parser<'a>` with `trait Parser<'a>: Fn(&'a str) -> bool`.
            None => {
                let ask = asks
                    .iter()
                    .find_map(|a| FN_TRAITS.into_iter().find_map(|tr| self.fx.above(a, tr, 0)))?;
                let (takes, gives) = ask.sugar.split_at(ask.args.len());
                let (takes, gives) = (takes.to_vec(), gives.first().copied());
                (ask, takes, gives)
            }
        };
        // Its own lifetimes are those that it captures, which are one here: see `captured_by`. The slots behind it are
        // those of the result, if the bound names that itself.
        let (own, parts) = self.segments(f);
        let named = g.item_types(it).next().is_some();
        let one = [own.get(named as usize).copied().unwrap_or(UNKNOWN)];
        let mut part = |me: &mut Self, p: &Pat, t: Ty| {
            let p = Pat {
                l: p.l
                    .iter()
                    .map(|x| {
                        if matches!(slot(*x), Slot::Region(x) if x != STATIC && x < BOUND) {
                            1
                        } else {
                            *x
                        }
                    })
                    .collect(),
                tys: p.tys.clone(),
            };
            if one[0] == UNKNOWN && p.l.contains(&1) {
                s.lose([f.ty, t]);
            }
            me.asked(s, &p, t, &one, &parts, &args)
        };
        let l = takes.into_iter().zip(&ask.args).map(|(t, p)| part(self, p, t)).collect();
        let mut ret = gives.zip(ask.items.first()).and_then(|(t, p)| part(self, &p.1, t));
        // Of its own lifetimes each one is known, but for those that are any at each call.
        if let (Some(r), Some(l)) = (&mut ret, self.hidden_item(s, g.traits[FNONCE].t0, f)) {
            if l.len() == r.l.len() {
                r.l =
                    r.l.iter()
                        .zip(l)
                        .map(|(x, y)| if *x >= BOUND && *x != UNKNOWN { *x } else { y })
                        .collect();
            }
        }
        Some((l, ret))
    }
    /// A closure becomes a pointer or an object of `Fn(..)`.
    fn closure_to(&mut self, s: &mut Lives, a: Ty, b: &Full, tk: u32) {
        let c = s.clos.get(&a).cloned();
        let item = mods(a) == 0 && matches!(self.g.kind(a), Tk::FnDef(..));
        match (self.fn_type(b), c) {
            (Some((l, ret)), Some(c)) => self.closure_as(s, &c, (l, ret), tk),
            (Some((l, ret)), None) if item => self.item_as(s, a, l, ret, tk),
            _ => {}
        }
    }
    /// Is it `impl AsyncFn()` in a result?
    fn is_async_fn(&self, t: Ty) -> bool {
        let Tk::Proj(it, _) = self.g.kind(t) else {
            return false;
        };
        let x = &self.g.atys[it];
        self.g.is_hidden(it)
            && self
                .g
                .bounds
                .slice(x.b0 as usize, x.nb as usize)
                .iter()
                .any(|b| b.tr.is_trait() && self.fx.async_fns(b.tr))
    }
    /// The future `to` that a call of the `AsyncFn` `f` gives may hold all that this has, and what it was given.
    fn future_from(&mut self, s: &mut Lives, f: &Full, given: &[u32], to: u32, tk: u32) {
        let Some(to) = self.held(s, to) else { return };
        let mut from = f.l.to_vec();
        for n in &given[1..] {
            from.extend(self.held(s, *n).iter().flat_map(|a| a.l.iter().copied()));
        }
        for x in from.iter().filter(|x| **x < BOUND) {
            for y in to.l.iter() {
                s.edge(*x, *y, tk, Why::Boring);
            }
        }
    }
    /// The bound by which the parameter or object `f` can be called: also one above its trait, as in
    /// `trait Handler: Fn(&str) -> &str`.
    fn call_ask(&mut self, sig: &Sig, f: &Full) -> Option<Ask> {
        let calls = |me: &Self, a: &Ask| a.who == f.ty && (is_fn_trait(a.tr) || me.fx.async_fns(a.tr));
        if let Some(a) = sig.asks.iter().find(|a| calls(self, a)) {
            return Some(a.clone());
        }
        if !matches!(self.g.kind(f.ty), Tk::Param(_) | Tk::Proj(..) | Tk::Dyn(..)) {
            return None;
        }
        let mut below: Vec<Ask> = sig.asks.iter().filter(|a| a.who == f.ty).cloned().collect();
        below.extend(self.plain_asks(f.ty));
        // An object that can be called itself has what it says in its type: see `fn_type`.
        below.extend(self.object_ask(f).filter(|a| !is_fn_trait(a.tr)));
        let declared = self.declared_asks(sig, f.ty);
        if let Some(a) = declared.iter().find(|a| calls(self, a)) {
            return Some(a.clone());
        }
        below.extend(declared);
        below
            .iter()
            .find_map(|a| FN_TRAITS.into_iter().find_map(|tr| self.fx.above(a, tr, 0)))
    }
    /// The associated type `it` of `of`, if a bound on this type with its lifetimes says it: `for<'a> &'a F: Tr<Of =
    /// &'a u8>`.
    fn item_of_whole(&mut self, s: &mut Lives, it: ATyId, of: &Full) -> Option<Vec<u32>> {
        let sig = s.sig.clone()?;
        let name = self.g.atys[it].name;
        for a in sig.whole.iter().filter(|a| a.who == of.ty && a.own.len() == of.l.len()) {
            let Some(p) = self.fx.item_above(a, name, 0) else {
                continue;
            };
            // One that is an associated type itself, as in `I: Iterator<Item = <u8 as Tr<'a>>::Of>`, says less than the
            // impl does.
            if p.l.iter().any(|x| *x == UNKNOWN || matches!(slot(*x), Slot::Proj(_))) {
                continue;
            }
            // What the bound says of one lifetime holds only for that.
            for (x, y) in a.own.iter().zip(of.l.iter()).filter(|(x, _)| **x < BOUND) {
                s.edge(*x, *y, s.here, Why::Predicate);
                s.edge(*y, *x, s.here, Why::Predicate);
            }
            let now = |x: u32| {
                let i = a.own.iter().position(|y| *y == x && x >= BOUND);
                i.map_or(x, |i| of.l[i])
            };
            return Some(regions_of(&p).into_iter().map(now).collect());
        }
        None
    }
    /// What a trait asks of its associated type `t`, as `type Make: Fn(&u8) -> &'a u8`, in the terms of the bound by
    /// which the type has the trait.
    fn declared_asks(&mut self, sig: &Sig, t: Ty) -> Vec<Ask> {
        let (0, Tk::Proj(it, args)) = (mods(t), self.g.kind(t)) else {
            return vec![];
        };
        if self.g.atys[it].np != 0 || self.g.is_hidden(it) {
            return vec![];
        }
        let tr = self.g.trait_of(it);
        let who = self.g.trargs(tr, &args)[0];
        let mut of: Vec<Ask> = sig.asks.iter().filter(|a| a.who == who).cloned().collect();
        of.extend(self.plain_asks(who));
        let has = of.iter().find_map(|a| {
            if a.tr == tr {
                Some(a.clone())
            } else {
                self.fx.above(a, tr, 0)
            }
        });
        let (Some(has), Some(said)) = (has, self.fx.known_item(it)) else {
            return vec![];
        };
        said.iter().filter_map(|a| self.fx.ask_of(a, &has)).collect()
    }
    /// What the bound `Fn(..)` of the parameter `t` takes.
    fn asks_of(&mut self, t: Ty) -> Vec<Ty> {
        let g = self.g;
        for i in 0..self.fx.env.len() {
            let b = self.fx.env[i];
            if !is_fn_trait(b.tr) && !self.fx.async_fns(b.tr) {
                continue;
            }
            let of = self.full(b.args);
            if of == Ty::NONE {
                continue;
            }
            let l = g.trargs(FNONCE, &of);
            if l[0] == t && mods(l[1]) == 0 && matches!(g.itself(l[1]), Some(Tk::Tuple(..))) {
                return g.tuple_of(l[1]).iter().map(|t| self.fx.nz_or(*t)).collect();
            }
        }
        vec![]
    }
    /// A call of a closure, of a pointer to a fn, or of an object.
    /// A fn that `derive` makes has no text. It is that of the trait, whose types are then these.
    fn of_derived(&mut self, fun: &Func, args: &[Ty]) -> Option<(FnId, Vec<Ty>)> {
        if fun.code.get() != FnCode::Derived || args.contains(&Ty::NONE) {
            return None;
        }
        let im = &self.g.timpls[fun.home.expect_impl()];
        let tr = &self.g.traits[im.tr];
        let f = (tr.f0.run(tr.nf)).find(|f| self.g.fns[*f].name == fun.name)?;
        let of: Option<Vec<Ty>> = self
            .g
            .trargs(im.tr, &im.args)
            .to_vec()
            .iter()
            .map(|t| self.known_as(*t, args))
            .collect();
        Some((f, of?))
    }
    /// The value that is called is the fn `f` itself: as if by its name.
    fn called_item(&mut self, s: &mut Lives, sig: &Sig, c: &Called, (f, args): (FnId, Ty), tk: u32) {
        let gv = self.fx.ltl.len() as u32;
        if self.g.fns[f].np != 0 {
            self.fx.ltl.extend(self.g.tuple_of(args));
        }
        self.called_fn(
            s,
            sig,
            &Called { f: Some(f), gv, args: (c.args.0 + 1, c.args.1), to: c.to, said: 0, named: false },
            tk,
        );
        self.fx.ltl.truncate(gv as usize);
    }
    /// A call of a value whose type has an impl of `FnOnce`.
    fn called_by_impl(&mut self, s: &mut Lives, f: &Full, given: &[u32], to: u32, tk: u32) -> bool {
        // Nothing in what it takes and gives lives only for a time.
        if !given[1..].iter().chain([&to]).any(|n| self.lives_in(*n)) {
            return true;
        }
        let args: Option<Vec<Full>> = given[1..].iter().map(|n| self.held(s, *n)).collect();
        let Some(args) = args else { return false };
        let types: Vec<Ty> = args.iter().map(|a| a.ty).collect();
        let l: Vec<u32> = args.iter().flat_map(|a| a.l.iter().copied()).collect();
        let args = Full { ty: self.g.intern_tuple(&types), l: l.into() };
        let of = self.g.intern_tuple(&[f.ty, args.ty]);
        if self.fx.chosen(FNONCE, of).is_none() {
            return false;
        }
        let of = [f.clone(), args];
        self.impl_asks(s, FNONCE, &[], &of, tk);
        let Some(b) = self.held(s, to) else { return true };
        match self.first_type(s, La::TFNONCE, &of, b.ty) {
            Some(a) => self.relate(s, &a, &b, CO, tk, Why::Boring),
            None => s.lose([f.ty, b.ty]),
        }
        true
    }
    fn called_value(&mut self, s: &mut Lives, sig: &Sig, c: &Called, tk: u32) {
        let given = self.fx.tl.args_of(c);
        let Some(mut f) = self.held(s, given[0]) else { return };
        for _ in 0..12 {
            if mods(f.ty) != 0 {
                let l = self.segments(&f).1[0].into();
                f = Full { ty: self.g.deref(f.ty).1, l };
                continue;
            }
            if self.kind_of(f.ty).is_none() {
                break;
            }
            let to = self.deref_to(f.ty);
            if to.is_none() && self.called_by_impl(s, &f, &given, c.to, tk) {
                return;
            }
            let Some(x) = to.and_then(|t| self.first_type(s, La::DEREF, &[f], t)) else {
                return s.lose([Ty::NONE; 2]);
            };
            f = x;
        }
        if let (0, Tk::FnDef(f, args)) = (mods(f.ty), self.g.kind(f.ty)) {
            return self.called_item(s, sig, c, (f, args), tk);
        }
        let (tuple, ret) = if let Some(x) = s.clos.get(&f.ty).cloned() {
            // The parameters of an `async` closure belong to its body, the future.
            let own = self.future_of(s, &x).filter(|f| f.asy).map_or(x.own, |f| f.own);
            let to: Vec<u32> = self.fx.tl.asked_of(own).iter().map(|x| x.1).collect();
            let l: Vec<_> = to.into_iter().map(|n| self.held(s, n)).collect();
            let ret = self.held(s, x.ret);
            let now = s.one_call(x.own, l, ret);
            // Who calls it sees to it that there can be the types that it takes and gives.
            s.entered
                .extend(now.0.iter().chain([&now.1]).flatten().map(|a| (a.clone(), tk)));
            now
        } else if let Some(ask) = self.call_ask(sig, &f) {
            // A parameter: what its bound says, with new lifetimes for those that are any. The types are those of the
            // bound too: an argument may still have to become one of them, as `&mut W<'_>` a `&mut dyn Write`, with as
            // many lifetimes.
            let mut types = self.asks_of(f.ty);
            if types.is_empty() {
                types = ask.sugar.iter().map(|t| self.fx.nz_or(*t)).collect();
            }
            let mut own: HashMap<u32, u32> = HashMap::default();
            let mut now = |me: &mut Self, s: &mut Lives, p: &Pat, ty: Ty| {
                if ty == Ty::NONE {
                    return None;
                }
                let mut a = me.said(p, ty)?;
                a.l =
                    a.l.iter()
                        .map(|x| {
                            if *x <= BOUND || *x == UNKNOWN {
                                *x
                            } else {
                                *own.entry(*x).or_insert_with(|| s.fresh())
                            }
                        })
                        .collect();
                Some(a)
            };
            let l: Vec<_> = ask
                .args
                .iter()
                .enumerate()
                .map(|(i, p)| now(self, s, p, types.get(i).copied().unwrap_or(Ty::NONE)))
                .collect();
            // An `AsyncFn` gives a future, of which it says only what that gives.
            if self.fx.async_fns(ask.tr) {
                self.future_from(s, &f, &given, c.to, tk);
            }
            let ret = ask
                .items
                .first()
                .filter(|_| !self.fx.async_fns(ask.tr))
                .and_then(|x| now(self, s, &x.1, if c.to == NONE { Ty::NONE } else { self.ty(c.to) }));
            (l, ret)
        } else if self.is_async_fn(f.ty) {
            return self.future_from(s, &f, &given, c.to, tk);
        } else {
            let Some((l, ret)) = self.fn_type(&f).or_else(|| self.opaque_fn(s, &f)) else {
                // Nothing in it lives only for a time.
                if given[1..].iter().chain([&c.to]).any(|n| self.lives_in(*n)) {
                    s.lose([f.ty, Ty::NONE]);
                }
                return;
            };
            let mut own: HashMap<u32, u32> = HashMap::default();
            let mut now = |mut a: Full| {
                a.l =
                    a.l.iter()
                        .map(|x| {
                            if *x <= BOUND || *x == UNKNOWN {
                                *x
                            } else {
                                *own.entry(*x).or_insert_with(|| s.fresh())
                            }
                        })
                        .collect();
                a
            };
            let (r, ret): (Vec<_>, _) = (l.into_iter().map(|a| a.map(&mut now)).collect(), ret.map(&mut now));
            (r, ret)
        };
        for (n, b) in given[1..].iter().zip(tuple) {
            if let (Some(a), Some(b)) = (self.held(s, *n), b) {
                self.relate(s, &a, &b, CO, tk, Why::Argument);
            }
        }
        if let (Some(a), Some(b)) = (ret, self.held(s, c.to)) {
            self.relate(s, &a, &b, CO, tk, Why::Boring);
        }
    }

    // ------------------------------------------------------------ closures
    fn closure(&mut self, s: &mut Lives, sig: &Sig, e: &Ev) {
        let all = s.fresh();
        s.open.push(Inner {
            own: e.node,
            ty: Ty::NONE,
            by_move: e.x == 1,
            asy: e.x == OF_ASYNC,
            all,
            types: vec![],
            ret: e.ty,
            tk: e.tk,
            lent: vec![],
            changed: vec![],
        });
        s.cur = e.node;
        // What the types of its parameters say of themselves is given to its body: who calls it sees to that.
        s.assumed.extend(self.fx.tl.asked_of(e.node).iter().map(|a| a.1));
        let l: Vec<(u32, u32, u32)> = self.fx.tl.asked_of(e.node).iter().filter(|a| a.2 > ALONE).copied().collect();
        for (_, n, q) in l {
            let ty = self.ty(n);
            if self.g.tok(q) == k::AND && self.g.tok(q + 1) == kw(s::UNDERSCORE) && ty != Ty::NONE {
                // `|a: &_|`: for any lifetime; what is behind that the body says.
                let a = self.new_lives(s, ty);
                s.make_any(a.l[0], e.node);
                self.given_by(s, &a);
                s.of[n as usize] = Some(Some(a));
                continue;
            }
            // `|x: _|` says nothing.
            if self.g.tok(q) == kw(s::UNDERSCORE) {
                continue;
            }
            let Some(p) = self.fx.known_at(q, sig, true) else {
                s.lose([ty, Ty::NONE]);
                continue;
            };
            let there = self.new_lives(s, ty);
            let Some(mut a) = self.said_beside(&p, &there) else {
                s.lose([Ty::NONE; 2]);
                continue;
            };
            let mut own: HashMap<u32, u32> = HashMap::default();
            let l: Rc<[u32]> =
                a.l.iter()
                    .map(|x| {
                        // What `_` stands for the body says.
                        if *x < sig.n || *x >= BOUND || p.l.contains(&HOLE) && there.l.contains(x) {
                            *x
                        } else {
                            *own.entry(*x).or_insert_with(|| s.fresh())
                        }
                    })
                    .collect();
            for r in own.values() {
                s.make_any(*r, e.node);
            }
            a.l = l;
            // That of an `&Arc<dyn Tr>` is one to be found.
            let a = s.written(a);
            self.given_by(s, &a);
            s.of[n as usize] = Some(Some(a));
        }
    }
    fn closure_ends(&mut self, s: &mut Lives, e: &Ev) {
        let Some(mut c) = s.open.pop() else { return };
        s.cur = s.open.last().map_or(0, |c| c.own);
        c.types.sort();
        c.types.dedup();
        let ty = self.full(Ty::of_bits(e.ty));
        self.during_call(s, &c, ty);
        c.ty = ty;
        self.held(s, c.ret);
        // What it captures from outside of the one around it goes on from there.
        let own = |me: &Self, n: u32| me.nodes[me.nodes[n as usize].root as usize].own;
        let mut passed: Vec<(u32, u32, u32)> = vec![];
        for x in &c.lent {
            if !passed.iter().any(|y| y.0 == x.0) {
                passed.push((x.0, c.all, x.2));
            }
        }
        let around = s.open.len().saturating_sub(c.asy as usize);
        // What is outside of a `move` closure lends nothing to what is in it, which borrows of the copy.
        if !c.by_move {
            for o in s.open[..around].iter_mut().rev() {
                o.lent.extend(passed.iter().filter(|x| own(self, x.0) < o.own));
                if o.by_move {
                    break;
                }
            }
        }
        if ty != Ty::NONE {
            s.clos.insert(ty, Rc::new(c));
        }
    }
    /// What a closure has captured by value or to change it is there for the time of a call.
    fn during_call(&mut self, s: &mut Lives, c: &Inner, ty: Ty) {
        // One that is asked for as `FnOnce` gives away what it holds.
        // That of an `iter!` may lend its block what it holds.
        if c.lent.is_empty()
            || ty == Ty::NONE
            || self.fx.tl.once.contains(&c.own)
            || crate::fx::clo::of_iter(self.g, c.tk)
        {
            return;
        }
        let Some(Tk::Closure(id, _)) = self.g.itself(ty) else {
            return;
        };
        let kind = self.g.clos[id].kind.get();
        if !matches!(kind, CloKind::FnMut | CloKind::Fn) {
            return;
        }
        s.cur = c.own;
        let env = s.fresh();
        s.cur = s.open.last().map_or(0, |c| c.own);
        s.make_any(env, c.own);
        if kind == CloKind::FnMut {
            s.during.push(env);
        }
        for &(n, r, tk) in &c.lent {
            if c.by_move || c.changed.iter().any(|m| self.is_in(*m, n) || self.is_in(n, *m)) {
                s.edge(env, r, tk, Why::Boring);
            }
        }
    }
    /// Does the way to the place lead through a `&`? What is behind that does not depend on where the pointer is.
    fn shared(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            let el = self.nodes[n as usize].el;
            n = self.nodes[n as usize].par;
            if el == El::Deref && self.pointer(self.ty(n)) && self.g.deref(self.ty(n)).0 != MUTREF {
                return true;
            }
        }
        false
    }
    /// The event is in a closure. Is it about a place outside of that?
    fn crossed(&mut self, s: &mut Lives, e: &Ev) {
        let n = match e.k {
            K::Use | K::Look | K::Test | K::Ref | K::Mut | K::Set | K::Change => e.node,
            K::Bind | K::Lend => e.ty,
            _ => return,
        };
        let root = self.nodes[n as usize].root as usize;
        if !matches!(self.nodes[root].el, El::Var(_)) {
            return;
        }
        // `ref x` lends, too, also where that is not written.
        if e.k == K::Lend || e.k == K::Bind && e.x & !OF_PARAM != 0 {
            if !self.shared(n) {
                if let Some(r) = self.held(s, e.node).and_then(|p| p.l.first().copied()) {
                    for c in s.open.iter_mut().rev().filter(|c| self.nodes[root].own < c.own) {
                        c.lent.push((n, r, e.tk));
                        if c.by_move {
                            break;
                        }
                    }
                }
            }
            if e.k == K::Lend {
                return;
            }
        }
        if matches!(e.k, K::Mut | K::Set | K::Change) || e.k == K::Bind && (e.x & !OF_PARAM) as u32 == MUTREF {
            for c in s.open.iter_mut().rev().filter(|c| self.nodes[root].own < c.own) {
                c.changed.push(n);
                // Those around a `move` closure only give it a copy, or the value itself.
                if c.by_move {
                    break;
                }
            }
        }
        for i in 0..s.open.len() {
            let c = &s.open[i];
            if self.nodes[root].own >= c.own {
                continue;
            }
            let (all, by_move) =
                (c.all, c.by_move || c.asy && self.nodes[root].own == i.checked_sub(1).map_or(0, |i| s.open[i].own));
            // Before 2021 all of the variable.
            let whole = self.g.edition_of(c.tk) < "2021";
            let m = self.captured(n, by_move, whole);
            if let Some(a) = self.held(s, m) {
                for x in a.l.iter().filter(|x| !is_own(**x)) {
                    s.edge(*x, all, e.tk, Why::Boring);
                }
                let mut inner = vec![];
                self.closures_in(s, a.ty, &mut inner);
                for c in inner {
                    s.edge(c.all, all, e.tk, Why::Boring);
                    s.open[i].types.extend(&c.types);
                }
                let types = &mut s.open[i].types;
                self.all_open(a.ty, &mut |t| types.push(t));
            }
            self.lent_on(s, m, all, e.tk);
            // For those around it that is a loan, but a `&T` is copied out of them.
            let of_ref = self.pointer(self.ty(m)) && self.g.deref(self.ty(m)).0 == REF;
            if i > 0 && !by_move && !of_ref && !self.shared(m) {
                // An `async ||` may lend its own future what it holds.
                let around = i - s.open[i].asy as usize;
                for o in s.open[..around].iter_mut().rev().filter(|o| self.nodes[root].own < o.own) {
                    o.lent.push((m, all, e.tk));
                    if o.by_move {
                        break;
                    }
                }
            }
        }
    }
    /// A type of the signature of a fn that is called.
    pub(super) fn asked(
        &mut self,
        s: &mut Lives,
        p: &Pat,
        t: Ty,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
    ) -> Option<Full> {
        let ty = self.known_as(t, args);
        let l = self.put_in(s, p, own, parts, args);
        let (Some(ty), Some(l)) = (ty, l) else {
            s.lose([t, Ty::NONE]);
            return None;
        };
        if l.len() as u32 != self.slots(ty) {
            // A fn with `impl Trait` in its result, which it knows in its own body, calls itself: that has any of the
            // lifetimes that it was given.
            let mut hidden = vec![];
            self.opaques_in(t, &mut 0, &mut hidden);
            if !hidden.is_empty() {
                let from: Vec<u32> = own.iter().chain(parts.iter().copied().flatten()).copied().collect();
                let r = self.new_lives(s, ty);
                // Not those that the type binds itself.
                for to in r.l.iter().filter(|x| **x < BOUND) {
                    for x in from.iter().filter(|x| **x < BOUND) {
                        s.edge(*x, *to, s.here, Why::Boring);
                    }
                }
                return Some(r);
            }
            // `<T as Id>::This` is `T` by the impl for any `T`, but an `impl Id<This = &'a u8>` says itself what it is.
            if mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Proj(..))) {
                let l = self.projected(s, t, &[], own, parts, args)?;
                return Some(Full { ty, l: l.into() });
            }
            s.lose([t, ty]);
            return None;
        }
        Some(Full { ty, l: l.into() })
    }

    // ------------------------------------------------------------ errors
    fn unproven(&mut self, s: &Lives, sig: &Sig, params: &[(u32, u32)]) -> Vec<(u32, String)> {
        let known = outlived(sig);
        let mut l = vec![];
        for a in 1..sig.n {
            let by = s.reach(a);
            let bad = (0..sig.n).find(|b| *b != a && by[*b as usize] != NONE && !known[a as usize][*b as usize]);
            let Some(b) = bad else { continue };
            let e = s.blame(&by, a, b);
            l.push((e.tk, self.said_of(sig, params, a, b, e.why)));
        }
        for a in 1..sig.n {
            if s.any.is_empty() {
                break;
            }
            let by = s.reach(a);
            let Some(b) = s.any_not_given(&by, a, NONE, sig.n, |z| z == a || known[a as usize][z as usize]) else {
                continue;
            };
            l.push((s.blame(&by, a, b).tk, "lifetime may not live long enough".into()));
        }
        // `|a| &x` for a `Fn(&u8) -> &u8`: what is borrowed would have to outlive any lifetime of an argument.
        let mut lent: Vec<(u32, u32, u32, u32)> = if s.any.is_empty() {
            vec![]
        } else {
            s.clos
                .values()
                .flat_map(|c| c.lent.iter().map(|x| (x.2, x.0, x.1, c.own)))
                .collect()
        };
        lent.sort();
        for (tk, n, r, c) in lent {
            let by = s.reach(r);
            if s.any_not_given(&by, r, c, sig.n, |_| false).is_some() {
                l.push((tk, format!("`{}` does not live long enough", self.name_of(n))));
            }
        }
        let mut way = Reach::default();
        for &(a, c) in &s.any {
            s.reach_in(a, &mut way);
            let by = &way.by;
            let out = |b: u32| s.own[b as usize] < c || s.is_any(b, c);
            let given = s.given_to(a);
            if given.contains(&STATIC) {
                continue;
            }
            let bad = |b: &u32| out(*b) && !given.contains(b);
            if !way.to[1..].iter().any(bad) {
                continue;
            }
            // What the one that it is known to outlive has to outlive is asked of that: `&'o mut W<'q>` for any `'q`.
            let above: Vec<Vec<u32>> = given[1..].iter().map(|x| s.reach(*x)).collect();
            let far = |b: &u32| !above.iter().any(|by| by[*b as usize] != NONE);
            let Some(b) = way.to[1..].iter().copied().filter(|b| bad(b) && far(b)).min() else {
                continue;
            };
            let e = s.blame(by, a, b);
            let what = if e.why == Why::Return && s.during.contains(&a) {
                "captured variable cannot escape `FnMut` closure body"
            } else if matches!(e.why, Why::Argument | Why::Assign) && !s.is_any(b, c) {
                "borrowed data escapes outside of closure"
            } else {
                "lifetime may not live long enough"
            };
            l.push((e.tk, what.into()));
        }
        for &(t, tr, tk) in &s.unmet {
            l.push((
                tk,
                format!(
                    "the trait bound `for<'a> {}: {}<'a>` is not satisfied",
                    self.fx.tn(t),
                    self.g.name(self.g.traits[tr].name)
                ),
            ));
        }
        l.extend(self.too_narrow(s, sig.n));
        for &(t, r, tk) in &s.types {
            if r >= BOUND {
                continue;
            }
            s.reach_in(r, &mut way);
            let by = &way.by;
            let asked = |b: u32| b == r || by[b as usize] != NONE;
            // One that it is known to outlive may have to outlive the other here, which is an error of its own.
            let through = |me: &mut Self, b: u32| {
                (1..sig.n).any(|c| me.lives(sig, &known, t, c) && s.reach(c)[b as usize] != NONE)
            };
            let bad = (0..sig.n).any(|b| asked(b) && !self.lives(sig, &known, t, b) && !through(self, b));
            let kind = if matches!(self.g.kind(t), Tk::Param(_)) {
                "parameter"
            } else {
                "associated"
            };
            let bad = bad || self.too_short_for_any(s, sig, &known, t, by, r);
            if bad {
                l.push((tk, format!("the {kind} type `{}` may not live long enough", self.fx.tn(t))));
            }
        }
        if l.is_empty() {
            self.captures(s, sig, &known, &mut l);
        }
        l
    }
    /// Parameter `t` has to outlive `r`, and so all that `by` reaches. Is one of these a lifetime that a closure takes
    /// any of, though nothing says that `t` outlives that?
    fn too_short_for_any(&mut self, s: &Lives, sig: &Sig, known: &[Vec<bool>], t: Ty, by: &[u32], r: u32) -> bool {
        let asked: Vec<u32> = s
            .any
            .iter()
            .map(|x| x.0)
            .filter(|x| *x == r || by[*x as usize] != NONE)
            .collect();
        if asked.is_empty() || !matches!(self.g.kind(t), Tk::Param(_)) || self.lives(sig, known, t, STATIC) {
            return false;
        }
        // It outlives all that is only of this body, such as `'env` in `for<'s> FnOnce(&'s Scope<'s, 'env>)`, and what
        // that outlives.
        let by_body = |me: &mut Self, y: u32| {
            if y < sig.n {
                me.lives(sig, known, t, y)
            } else {
                s.any_in.get(y as usize).is_none_or(|c| *c == NONE)
            }
        };
        let mut from: Vec<u32> = s.given_types.iter().filter(|x| x.0 == t && x.1 < BOUND).map(|x| x.1).collect();
        for &(y, _) in &s.given {
            if y != STATIC && y < BOUND && !from.contains(&y) && by_body(self, y) {
                from.push(y);
            }
        }
        let given: Vec<u32> = from.into_iter().flat_map(|y| s.given_to(y)).collect();
        asked.iter().any(|x| !given.contains(x) && !given.contains(&STATIC))
    }
    /// Does a bound that holds here say how long the type lives? Nothing is asked of a constant.
    fn by_env(&mut self, t: Ty) -> bool {
        if self.fx.psc.iter().any(|x| x.1 == t && x.2 != cgen::NO_CONST) {
            return true;
        }
        for i in 0..self.fx.env.len() {
            let b = self.fx.env[i];
            if !b.tr.is_trait() {
                continue;
            }
            let of = self.full(b.args);
            if of == Ty::NONE
                || self.g.trargs(b.tr.expect_trait(), &of)[0] == t && self.fx.trait_lives(b.tr.expect_trait(), 0) != 0
            {
                return true;
            }
        }
        false
    }
    /// Is the parameter or associated type `t` known to live as long as `b`?
    pub(super) fn lives(&mut self, sig: &Sig, known: &[Vec<bool>], t: Ty, b: u32) -> bool {
        let said = |t: Ty| {
            sig.types
                .iter()
                .any(|(u, x)| *u == t && (*x == UNKNOWN || *x < sig.n && known[*x as usize][b as usize]))
        };
        // What the `where`s say of other types is not read.
        if said(t) || said(Ty::NONE) || self.by_env(t) {
            return true;
        }
        let Tk::Proj(it, a) = self.g.kind(t) else {
            return false;
        };
        // As long as all that it is made of. What the lifetimes in that are is not known.
        if self.g.is_hidden(it) || self.slots(a) != 0 || self.fx.item_lives(it) {
            return true;
        }
        let mut l = vec![];
        self.all_open(a, &mut |t| l.push(t));
        l.into_iter().all(|t| self.lives(sig, known, t, b))
    }
    /// What rustc says if `a` has to outlive `b`, as `report_region_error` does.
    fn said_of(&self, sig: &Sig, params: &[(u32, u32)], a: u32, b: u32, why: Why) -> String {
        let fun = &self.g.fns[self.fx.cur.unwrap()];
        let named = |x: u32| sig.names.iter().any(|n| n.1 == x);
        let of = |x: u32| sig.params.iter().position(|p| p.l.contains(&x));
        let anon = if named(b) && !named(a) {
            of(a)
        } else if named(a) && b != STATIC && !named(b) {
            of(b)
        } else {
            None
        };
        let in_impl = fun.home.is_impl();
        if let Some(i) = anon.filter(|i| !in_impl && !(*i == 0 && fun.has_self)) {
            let node = params.iter().find(|p| p.0 == i as u32).map(|p| self.nodes[p.1 as usize].el);
            return if let Some(El::Var(tk)) = node {
                format!("explicit lifetime required in the type of `{}`", self.g.tok_text(self.g.tok(tk)))
            } else {
                "explicit lifetime required in parameter type".into()
            };
        }
        if why == Why::Argument && sig.late[a as usize] && !sig.late[b as usize] && of(a).is_some() {
            let what = if fun.has_self {
                "method"
            } else if fun.self_ty != Ty::NONE {
                "associated function"
            } else {
                "function"
            };
            return format!("borrowed data escapes outside of {what}");
        }
        "lifetime may not live long enough".into()
    }
}
/// Does one lifetime that is any in `asked` stand where `has`, what a closure takes, has several?
fn several_for_one(asked: &[Option<Full>], has: &[Option<Full>]) -> bool {
    let mut one: HashMap<u32, u32> = HashMap::default();
    let both = asked.iter().flatten().zip(has.iter().flatten());
    let mut slots = both
        .filter(|(a, b)| a.l.len() == b.l.len())
        .flat_map(|(a, b)| a.l.iter().zip(b.l.iter()));
    slots.any(|(x, y)| general::bound(*x) && *one.entry(*x).or_insert(*y) != *y)
}
/// Is the trait of the bound given these types? `ask` has a `()` where the trait asks for a constant.
pub(super) fn given_these(g: &G, a: &Ask, types: &[Ty]) -> bool {
    let differs = |i: usize| a.types.get(i).zip(types.get(i)).is_some_and(|(x, y)| x != y);
    let mut left: Vec<usize> = (0..types.len()).filter(|i| differs(*i)).collect();
    if left.iter().all(|i| a.types[*i] == t::UNIT) && !left.is_empty() {
        let (gt, mut i) = (g.traits[a.tr].gt, 0);
        g.generics(gt, |_, q| {
            left.retain(|x| *x != i || g.tok(q - 1) != kw(s::CONST));
            i += 1;
        });
    }
    left.is_empty()
}

/// The slots that `p` has in the item whose parameters it names: those have none there.
pub(super) fn regions_of(p: &Pat) -> Vec<u32> {
    p.l.iter()
        .filter_map(|x| if let Slot::Region(x) = slot(*x) { Some(x) } else { None })
        .collect()
}

/// What the slots `l` of a type of the form `p` say of the parameters in it that are not known.
/// `Option<Self>` in a bound on `who`, an associated type with lifetimes of its own: these are known here.
fn with_own(mut p: Pat, who: &Full) -> Pat {
    let n = who.l.len();
    for i in 0..p.l.len() {
        let is_who = matches!(slot(p.l[i]), Slot::Proj(j) if p.tys[j as usize] == who.ty);
        if let Some(l) = p.l.get_mut(i + 1..i + 1 + n).filter(|_| is_who) {
            l.copy_from_slice(&who.l);
        }
    }
    p
}
/// The lifetime `x` in the text of an impl, whose lifetimes are `own`.
fn in_impl(x: u32, own: &[u32]) -> u32 {
    if x == STATIC || x >= BOUND {
        x
    } else {
        own.get(x as usize - 1).copied().unwrap_or(UNKNOWN)
    }
}
fn taken(p: &Pat, l: &[u32], own: &mut [u32], parts: &mut [Vec<u32>]) {
    let size = |x: &u32| match slot(*x) {
        Slot::Region(_) => Some(1),
        Slot::Param(i) => parts.get(i as usize).map(|p| p.len()),
        Slot::Proj(_) => None,
    };
    let sizes: Option<Vec<usize>> = p.l.iter().map(size).collect();
    let Some(sizes) = sizes.filter(|s| s.iter().sum::<usize>() == l.len()) else {
        return;
    };
    let mut at = 0;
    for (x, n) in p.l.iter().zip(sizes) {
        if let Slot::Param(i) = slot(*x) {
            for (q, x) in parts[i as usize].iter_mut().zip(&l[at..at + n]) {
                if *q == UNKNOWN {
                    *q = *x;
                }
            }
        }
        if let Slot::Region(i @ 1..BOUND) = slot(*x) {
            if let Some(q) = own.get_mut(i as usize - 1).filter(|q| **q == UNKNOWN) {
                *q = l[at];
            }
        }
        at += n;
    }
}
/// Per lifetime of the signature, which it is known to outlive.
pub(super) fn outlived(sig: &Sig) -> Vec<Vec<bool>> {
    let n = sig.n as usize;
    let mut r = vec![vec![false; n]; n];
    r[0].fill(true);
    for i in 0..n {
        r[i][i] = true;
    }
    for (a, b) in &sig.outlives {
        if *b == UNKNOWN && *a < sig.n {
            r[*a as usize].fill(true);
            continue;
        }
        let b = b & !PERHAPS;
        if (*a as usize) < n && (b as usize) < n {
            r[*a as usize][b as usize] = true;
        }
    }
    for k in 0..n {
        for i in 0..n {
            if r[i][k] {
                for j in 0..n {
                    if r[k][j] {
                        r[i][j] = true;
                    }
                }
            }
        }
    }
    r
}
/// The structs and enums in a type.
fn adts_in(g: &G, t: Ty, f: &mut impl FnMut(AdtId)) {
    if mods(t) == 0 {
        if let Some(Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a)) = g.itself(t) {
            f(a);
        }
    }
    for t in g.opened(t).parts {
        adts_in(g, t, f);
    }
}
/// Is `a` in `t`?
pub(super) fn has_adt(g: &G, t: Ty, a: AdtId) -> bool {
    let mut has = false;
    adts_in(g, t, &mut |b| has |= a == b);
    has
}
/// Is there an associated type with lifetimes in `t`?
fn lives_in_item(g: &G, t: Ty) -> bool {
    let o = g.opened(t);
    o.open && o.n != 0 || o.parts.into_iter().any(|t| lives_in_item(g, t))
}
/// Is the type `part` in `t`, or `t` itself?
fn type_in(g: &G, t: Ty, part: Ty) -> bool {
    t == part || g.opened(t).parts.into_iter().any(|t| type_in(g, t, part))
}
/// Does the bound name this lifetime?
fn names_life(a: &Ask, x: u32) -> bool {
    a.lifes.contains(&x)
        || a.own.contains(&x)
        || a.args.iter().chain(a.items.iter().map(|i| &i.1)).any(|p| p.l.contains(&x))
}
/// The arguments of each `impl Trait` in `t` that is number `it`.
fn types_of_opaque(g: &G, t: Ty, it: ATyId, out: &mut Vec<Ty>) {
    match g.kind(t) {
        Tk::Proj(x, a) if x == it && t.is_row() && mods(t) == 0 => out.push(a),
        _ => g.opened(t).parts.into_iter().for_each(|t| types_of_opaque(g, t, it, out)),
    }
}
/// `params`: what stands for a type counts too, as one slot; so it is in a `Pat`.
fn variances(g: &G, t: Ty, var: u8, params: bool, of: &mut dyn FnMut(AdtId) -> Rc<Vars>, out: &mut Vec<u8>) {
    let o = g.opened(t);
    if o.open {
        if params {
            out.push(var);
        }
        return out.extend((0..o.n).map(|_| within(var, INV)));
    }
    if mods(t) != 0 {
        let k = g.deref(t).0;
        if o.n != 0 {
            out.push(var);
        }
        return variances(
            g,
            o.parts[0],
            if k == MUTREF || k == MPTR {
                within(var, INV)
            } else {
                var
            },
            params,
            of,
            out,
        );
    }
    match g.tys[t] {
        Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a) => {
            if o.n == 0 && o.parts.is_empty() {
                return;
            }
            let v = of(a);
            for i in 0..o.n as usize {
                out.push(within(var, v.0.get(i).copied().unwrap_or(INV)));
            }
            for (i, t) in o.parts.iter().enumerate() {
                variances(g, *t, within(var, v.1.get(i).copied().unwrap_or(INV)), params, of, out);
            }
        }
        Tk::FnPtr(..) => {
            // A tuple: the types of the parameters, that of the result, and perhaps `unsafe`.
            let l = g.opened(o.parts[0]).parts;
            let result = marks(g.tuple_of(o.parts[0])).0;
            for (i, t) in l.iter().enumerate() {
                variances(g, *t, within(var, if i == result { CO } else { CONTRA }), params, of, out);
            }
        }
        Tk::Dyn(..) => {
            out.push(var);
            for _ in 1..o.n {
                out.push(within(var, INV));
            }
            variances(g, o.parts[0], within(var, INV), params, of, out);
        }
        // What `impl Trait` captures, which is not known to vary.
        _ => {
            out.extend((0..o.n).map(|_| within(var, INV)));
            let hidden = matches!(g.itself(t), Some(Tk::Proj(..)));
            for t in o.parts {
                variances(g, t, if hidden { within(var, INV) } else { var }, params, of, out);
            }
        }
    }
}
/// Is `who`, which the bounds of an `impl Trait` are about, that itself or an item of it?
fn of_itself(g: &G, mut who: Ty) -> bool {
    while let Tk::Proj(_, of) = g.kind(who) {
        who = of;
    }
    who == ITSELF
}

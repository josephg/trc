//! "Implementation of `Foo` is not general enough": a bound asks for something with any lifetime, `for<'a> T: Foo<'a>`,
//! and the impl gives it only with some. See docs/research/borrowck-lifetimes.md. Each lifetime that is bound there is
//! a *placeholder*, one that nothing is known of. The impl, and those that it needs in turn, say in relations what it
//! would have to be.
use super::{graph::*, lifetimes::*, regions::*, trail::*, *};
use crate::lex::Token;
use std::collections::HashMap;

/// The placeholder `p` of a bound with the trait `tr`. What was there before it cannot name it; `back`: those of them
/// that have to outlive it.
pub(super) struct Placed {
    p: u32,
    tr: Option<TraitId>,
    tk: u32,
    back: Vec<u32>,
}
/// What a bound asks: `of[0]: tr<lifes, of[1..]>`.
pub(super) struct Asked {
    pub(super) tr: Option<TraitId>,
    pub(super) lifes: Vec<u32>,
    pub(super) of: Vec<Full>,
}
/// So deep may an impl need others.
const DEEP: u32 = 6;

/// Does a bound bind it, `for<'x>`?
pub(super) fn bound(x: u32) -> bool {
    x > BOUND && x != UNKNOWN
}
/// Does the type bind the lifetime itself, as `fn(&u8)`? Then it is none that the type has to outlive anything with,
/// and which one it is the type says as well: with `BOUND` nobody asks.
pub(super) fn is_own(x: u32) -> bool {
    x >= BOUND && x != UNKNOWN
}

impl Fx<'_> {
    /// Does some bound of the fn `f` bind lifetimes, or does a trait in it?
    pub(super) fn asks_any(&mut self, f: FnId) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        if fun.nb == 0 {
            return false;
        }
        if let Some(r) = self.tl.known.ranks.get(&f) {
            return *r;
        }
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        let some = |b: &&Bound| b.tr.is_trait() && !is_fn_trait(b.tr);
        // Also `for<'a> &'a T: Tr`.
        let takes = |b: &Bound| {
            g.traits[b.tr.expect_trait()].np > 1 || g.traits[b.tr.expect_trait()].lt != 0 || g.life_slots(b.args) != 0
        };
        let r = bounds
            .iter()
            .filter(some)
            .any(|b| self.binds_lives(g.traits[b.tr.expect_trait()].tok))
            || bounds.iter().filter(some).any(takes)
                && [
                    fun.gt & !GC,
                    fun.sig,
                    if fun.imp != 0 {
                        g.impl_at(fun.imp as usize - 1).ty_tok
                    } else {
                        0
                    },
                ]
                .into_iter()
                .any(|q| q != 0 && self.binds_lives(q));
        self.tl.known.ranks.insert(f, r);
        r
    }
    /// Is there a `for<..>` from token `q` up to the body?
    fn binds_lives(&self, mut q: u32) -> bool {
        loop {
            match self.g.tok(q) {
                t if matches!(t.kind(), k::LC | k::SEMI | k::EOF) => return false,
                t if t == kw(s::FOR) && self.g.tok(q + 1) == k::LT => return true,
                _ => q += 1,
            }
        }
    }
}
impl Maker<'_, '_> {
    /// Fn `f` is called at `tk`, with `args` for its parameters: does what is there fulfil its bounds, whatever the
    /// lifetimes are that they bind?
    pub(super) fn general(
        &mut self,
        s: &mut Lives,
        here: &Sig,
        f: FnId,
        sig: &Sig,
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
    ) {
        let fun = &self.g.fns[f];
        let bounds = self.g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        let asks = all_asks(&sig.asks, &sig.whole);
        if self.asks_any(f) || !s.clos.is_empty() && s.alone {
            return self.fulfilled(s, here, bounds, &asks, own, parts, args, tk, 0);
        }
        // `F: Handler` with an `impl<F: Fn(&u8)> Handler for F` asks something of what can be called.
        for b in bounds.iter().filter(|b| b.tr.is_trait() && !is_fn_trait(b.tr)) {
            let who = self.g.trargs(b.tr.expect_trait(), &b.args)[0].wrapping_sub(t::PARAM0) as usize;
            if !self.g.is_auto(b.tr) && args.get(who).is_some_and(|t| self.holds_code(s, *t)) {
                self.fulfilled(s, here, std::slice::from_ref(b), &asks, own, parts, args, tk, 0);
            }
        }
    }
    pub(super) fn general_at(&mut self, s: &mut Lives, here: &Sig, mut a: Asked, tk: u32, depth: u32) {
        let (start, first) = (s.edges.len(), s.placed.len());
        place(s, &mut a, tk);
        // Those that come after them are judged by who makes them.
        let own = first..s.placed.len();
        self.by_impl(s, here, &a, tk, depth);
        for i in own {
            reach_back(s, i, start, &[]);
        }
    }
    /// The types `of` in a pointer to a fn, its parameters and its result, against those `given` of the fn that was
    /// called: for any lifetimes that the pointer binds. There were `start` edges before that call, and the lifetimes
    /// `late` are others at each call. The last of the types is that of the result. `tr`: a bound asks, not a pointer.
    pub(super) fn for_any_call(
        &mut self,
        s: &mut Lives,
        of: Vec<Full>,
        given: Vec<Full>,
        (tr, start): (Option<TraitId>, usize),
        late: &[u32],
        tk: u32,
    ) {
        let first = s.placed.len();
        let mut a = Asked { tr, lifes: vec![], of };
        place(s, &mut a, tk);
        let n = given.len() - 1;
        for (i, (x, y)) in a.of.iter().zip(&given).enumerate() {
            let (from, to) = if i == n { (y, x) } else { (x, y) };
            // `F: Fn(&u8) -> &u8` says what the result is, not that it does for that.
            let how = if i == n && tr.is_some() { INV } else { CO };
            self.relate(s, from, to, how, tk, Why::Boring);
        }
        for i in first..s.placed.len() {
            reach_back(s, i, start, late);
            // Nor may one from outside be what any lifetime outlives: the type of the pointer would not be the same.
            let p = s.placed[i].p;
            let met = s.reached([p].into_iter());
            let outer = |x: u32| met[x as usize] && x != STATIC && !late.contains(&x);
            if (0..p).any(|x| outer(x) && s.placed.iter().all(|y| y.p != x)) {
                s.narrow.push((None, tk));
            }
        }
    }
    /// What the impl for these types asks of their lifetimes, and what it needs itself.
    pub(super) fn by_impl(&mut self, s: &mut Lives, here: &Sig, a: &Asked, tk: u32, depth: u32) {
        let g = self.g;
        let Some(tr) = a.tr.filter(|tr| depth <= DEEP && !g.is_auto(*tr)) else {
            return;
        };
        let types: Vec<Ty> = a.of.iter().map(|x| x.ty).collect();
        let args = if types.len() == 1 {
            types[0]
        } else {
            g.intern_tuple(&types)
        };
        // `where &'a T: Tr` goes before an impl, also for lifetimes that this does not fit.
        let told = |x: &Ask| {
            !x.names_nothing(g)
                && x.who == types[0]
                && x.tr == tr
                && x.own.len() == a.of[0].l.len()
                && given_these(g, x, &types[1..])
        };
        if here.whole.iter().any(told) {
            self.by_ask(s, here, tr, &a.lifes, &a.of, tk);
            return;
        }
        let found = guard(|| g.select(tr, args, 0));
        // Where only the bounds here decide, more than one impl may do.
        let found = match found {
            Err(_) if g.hasp(args) => None,
            x => self.fx.heard(x).flatten(),
        }
        .map(|x| (x.im, x.iargs));
        let Some((im, iargs)) = found else {
            return if a.lifes.len() + a.of.len() > 1
                && (!here.asks.iter().any(|x| x.who == a.of[0].ty && x.tr == tr)
                    || !self.known_otherwise(a.of[0].ty, tr))
            {
                self.by_ask(s, here, tr, &a.lifes, &a.of, tk);
            };
        };
        let Some(head) = self.fx.known_needs(im) else {
            return s.lose([args, NONE]);
        };
        let params = g.tuple_of(iargs).to_vec();
        let mut same = vec![];
        let Some((mut own, mut parts)) = self.matched(&head.head, &params, &a.of, &mut same) else {
            return s.lose([args, NONE]);
        };
        for (x, y) in head.head.lifes.iter().zip(&a.lifes) {
            match own.get_mut((*x as usize).wrapping_sub(1)) {
                Some(o) if *o == UNKNOWN => *o = *y,
                Some(o) => same.push((*o, *y)),
                None if *x == STATIC => same.push((STATIC, *y)),
                None => {}
            }
        }
        for (x, y) in same {
            s.edge(x, y, tk, Why::Predicate);
            s.edge(y, x, tk, Why::Predicate);
        }
        for x in own.iter_mut().filter(|x| **x == UNKNOWN) {
            *x = s.fresh();
        }
        self.by_bounds(s, im, &params, &mut own, &mut parts);
        // Nobody says which these are: there is one.
        for x in parts.iter_mut().flatten().filter(|x| **x == UNKNOWN) {
            *x = s.fresh();
        }
        let at = |x: u32| {
            if x == STATIC || x >= BOUND {
                x
            } else {
                own.get(x as usize - 1).copied().unwrap_or(UNKNOWN)
            }
        };
        for (x, y) in head.outlives.iter().filter(|x| x.1 & PERHAPS == 0) {
            s.edge(at(*x), at(*y), tk, Why::Predicate);
        }
        for (t, y) in head.types.iter().filter(|x| x.1 & PERHAPS == 0) {
            if let Some((t, l)) = t
                .checked_sub(t::PARAM0)
                .and_then(|i| params.get(i as usize).zip(parts.get(i as usize)))
            {
                self.all_outlive(s, *t, l, at(*y), tk, Why::Predicate);
            }
        }
        let parts: Vec<&[u32]> = parts.iter().map(|x| &x[..]).collect();
        let bounds = g.bounds.slice(g.timpls[im].b0 as usize, g.timpls[im].nb as usize);
        self.fulfilled(s, here, bounds, &all_asks(&head.asks, &head.whole), &own, &parts, &params, tk, depth + 1);
    }
    /// The same for bounds of a fn or an impl, where `asks` is what the text says of the lifetimes in them. Those that
    /// say something of another type than a parameter or its `T::Of<'a>` are left out.
    fn fulfilled(
        &mut self,
        s: &mut Lives,
        here: &Sig,
        bounds: &[Bound],
        asks: &[Ask],
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
        tk: u32,
        depth: u32,
    ) {
        let g = self.g;
        for b in bounds.iter().filter(|b| b.tr.is_trait()) {
            let mut types = g.trargs(b.tr.expect_trait(), &b.args).to_vec();
            let me = types.remove(0);
            let who = me
                .checked_sub(t::PARAM0)
                .map(|i| i as usize)
                .and_then(|i| Some(Full { ty: *args.get(i)?, l: (*parts.get(i)?).into() }))
                .or_else(|| self.item_bound(s, b.tr.expect_trait(), me, asks, own, parts, args));
            let Some(who) = who else { continue };
            let calls = is_fn_trait(b.tr);
            if calls && types[0] == t::UNIT {
                continue;
            }
            if calls {
                if mods(types[0]) != 0 || !matches!(g.tys[types[0] as usize], Tk::Tuple(..)) {
                    continue;
                }
                types = g.tuple_of(types[0]).to_vec();
            }
            let (mut lifes, mut of) = (vec![], vec![who]);
            if !types.is_empty() || g.traits[b.tr.expect_trait()].lt != 0 {
                let Some(ask) = asks.iter().find(|a| {
                    a.who == me && b.tr == a.tr && a.args.len() == types.len() && (calls || given_these(g, a, &types))
                }) else {
                    continue;
                };
                lifes.extend(ask.lifes.iter().map(|x| {
                    if *x == STATIC || *x >= BOUND {
                        *x
                    } else {
                        own.get(*x as usize - 1).copied().unwrap_or(UNKNOWN)
                    }
                }));
                let l: Option<Vec<Full>> = types
                    .into_iter()
                    .zip(&ask.args)
                    .map(|(t, p)| self.asked(s, p, t, own, parts, args))
                    .collect();
                match l {
                    Some(l) => of.extend(l),
                    None => continue,
                }
            }
            if calls {
                self.takes_any(s, of[0].ty, &of[1..], tk);
                // What a fn asks for itself is seen to by `called_as`.
                if let Some(to) = (depth > 0).then(|| self.callee(s, of[0].ty, of[0].l.to_vec())).flatten() {
                    let ask = asks.iter().find(|a| a.who == me && b.tr == a.tr);
                    let ret = ask.and_then(|a| Some((&a.items.first()?.1, *a.sugar.last()?)));
                    let ret = ret.map(|(p, t)| (p, self.fx.nz_or(t)));
                    let ret = ret.and_then(|(p, t)| self.asked(s, p, t, own, parts, args));
                    self.takes_these(s, &to, of.split_off(1).into_iter().map(Some).collect(), ret, false, tk);
                }
                continue;
            }
            self.general_at(s, here, Asked { tr: b.tr.as_trait(), lifes, of }, tk, depth);
        }
    }
    /// `T::Of<'a>` in `for<'a> T::Of<'a>: Tr<'a>`, and `&'a T` in `for<'a> &'a T: Tr`, if `me` is that.
    fn item_bound(
        &mut self,
        s: &mut Lives,
        tr: TraitId,
        me: Ty,
        asks: &[Ask],
        own: &[u32],
        parts: &[&[u32]],
        args: &[Ty],
    ) -> Option<Full> {
        let own_lives = mods(me) == 0
            && matches!(self.g.tys[(me & BASE) as usize], Tk::Proj(it, _) if self.g.own_life_count(it) != 0);
        let any = |a: &Ask| a.own.iter().any(|x| *x > BOUND && *x != UNKNOWN);
        let ask = asks.iter().find(|a| a.who == me && a.tr == tr && (own_lives || any(a)))?;
        let p = self.bound_whole(ask)?;
        self.asked(s, &p, me, own, parts, args)
    }
    /// The closure of type `t` is called with `l`, in which some lifetimes are any at each call. One that nobody told
    /// so when it was read takes only a certain one.
    pub(super) fn takes_any(&mut self, s: &mut Lives, t: Ty, l: &[Full], tk: u32) {
        let Some(c) = s.clos.get(&t).map(|c| c.own) else { return };
        let to: Vec<(u32, u32)> = self.fx.tl.asked_of(c).iter().map(|x| (x.1, x.2)).collect();
        let narrow = |(a, (n, q)): (&Full, &(u32, u32))| {
            *q == ALONE && a.l.len() as u32 == self.slots(self.ty(*n)) && a.l.iter().any(|x| bound(*x))
        };
        if to.len() == l.len() && !s.narrow.iter().any(|x| x.1 == tk) && l.iter().zip(&to).any(narrow) {
            s.narrow.push((Some(FNONCE), tk));
        }
    }
    pub(super) fn asks_any(&mut self, f: FnId) -> bool {
        self.fx.asks_any(f)
    }
    /// Is such a fn called in this body, or one made a pointer?
    pub(super) fn asks_any_here(&mut self) -> bool {
        !self.fx.tl.pointed.is_empty()
            || (0..self.fx.tl.calls.len()).any(|i| {
                let (f, gv) = (self.fx.tl.calls[i].f, self.fx.tl.calls[i].gv);
                f.is_some_and(|f| self.asks_any(f) || self.fx.takes_fn(f, gv))
            })
    }
    /// The errors.
    pub(super) fn too_narrow(&self, s: &Lives, n: u32) -> Vec<(u32, String)> {
        let what = |tr: Option<TraitId>| {
            let Some(tr) = tr else { return "mismatched types".into() };
            format!("implementation of `{}` is not general enough", self.g.name(self.g.traits[tr].name))
        };
        let mut l: Vec<(u32, String)> = s.narrow.iter().map(|x| (x.1, what(x.0))).collect();
        for x in &s.placed {
            let to = s.reached([x.p].into_iter());
            let bad = (0..n).any(|i| to[i as usize])
                || s.placed.iter().any(|y| y.p != x.p && to[y.p as usize])
                || x.back.iter().any(|b| to[*b as usize]);
            if bad {
                l.push((x.tk, what(x.tr)));
            }
        }
        l.dedup();
        l
    }
}
/// A placeholder for each lifetime that is bound in `a`.
pub(super) fn place(s: &mut Lives, a: &mut Asked, tk: u32) {
    let mut to: HashMap<u32, u32> = HashMap::new();
    let mut now = |x: u32| {
        if !bound(x) {
            x
        } else {
            *to.entry(x).or_insert_with(|| {
                let p = s.fresh();
                s.placed.push(Placed { p, tr: a.tr, tk, back: vec![] });
                p
            })
        }
    };
    for x in &mut a.lifes {
        *x = now(*x);
    }
    for f in &mut a.of {
        if f.l.iter().any(|x| bound(*x)) {
            f.l = f.l.iter().map(|x| now(*x)).collect();
        }
    }
}
/// What was there before the placeholder `i`, and by the relations from `start` on has to outlive it, has to live for
/// ever. `late`: those are others at each call.
pub(super) fn reach_back(s: &mut Lives, i: usize, start: usize, late: &[u32]) {
    let (p, tk) = (s.placed[i].p, s.placed[i].tk);
    let mut l = vec![p];
    loop {
        let n = l.len();
        for e in &s.edges[start..] {
            if l.contains(&e.short) && !l.contains(&e.long) {
                l.push(e.long);
            }
        }
        if l.len() == n {
            break;
        }
    }
    l.retain(|x| *x < p && !late.contains(x));
    for x in &l {
        if !s.placed.iter().any(|y| y.p == *x) {
            s.edge(*x, STATIC, tk, Why::Predicate);
        }
    }
    s.placed[i].back = l;
}

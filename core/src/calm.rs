//! Which bodies cannot have an error about lifetimes that come from outside, by a short look at their trail: nothing in
//! them asks a lifetime of the signature to outlive another one or `'static`. A lifetime is asked for only by the
//! result, by what is behind a `&mut` (or stands elsewhere where it is not covariant), by a type that is written in the
//! body, and as `'static` by calls, fields and objects.
use super::{graph::*, lifetimes::*, regions::*, trail::*, *};
use crate::lex::Token;

/// What is known of a type; above `COUNT` how many lifetimes it has.
const SEEN: u32 = 1;
pub(super) const LIVES: u32 = 2;
/// There is an object in it, which lives for ever if nothing else is said.
const OBJECT: u32 = 4;
/// Parameters, associated types or closures: what lives in these is not said here.
pub(super) const OPEN: u32 = 8;
/// A pointer or an object in it binds lifetimes.
pub(super) const MARKED: u32 = 16;
/// A struct or enum in it says `'static` in its header: of a parameter, or in a `where`.
const FOREVER: u32 = 32;
/// All its lifetimes may be shortened, if it is known (`VARIES`).
const SHRINKS: u32 = 64;
const VARIES: u32 = 128;
/// Closures and associated types.
pub(super) const HIDDEN: u32 = 256;
const COUNT: u32 = 9;
/// What is only true of the type itself, not of one that it is in.
const OWN: u32 = SHRINKS | VARIES;

impl Fx<'_> {
    /// `G::life_slots`, which it counts as well.
    pub(super) fn tl_slots(&self, t: Ty) -> u32 {
        if t == Ty::NONE {
            0
        } else {
            self.tl_about(t) >> COUNT
        }
    }
    #[inline]
    pub(super) fn tl_about(&self, t: Ty) -> u32 {
        if t.is_prim() {
            return SEEN;
        }
        if t == Ty::NONE || t.is_local() {
            return SEEN | LIVES | OBJECT | OPEN | HIDDEN | MARKED;
        }
        if mods(t) != 0 {
            let (k, to) = self.g.deref(t);
            return (self.tl_about_known(to) & !OWN) + if k <= MUTREF { 1 << COUNT } else { 0 }
                | if k <= MUTREF { LIVES } else { 0 };
        }
        self.tl_about_known(t)
    }
    /// The same, at once if `t` has no pointer in front and was asked for before.
    fn tl_about_known(&self, t: Ty) -> u32 {
        if t.is_prim() || t.is_local() || mods(t) != 0 {
            return self.tl_about(t);
        }
        let old = self.tl.known.about.borrow().get(t.bits() as usize);
        if old != 0 {
            old
        } else {
            self.tl_about_new(t)
        }
    }
    #[cold]
    #[inline(never)]
    fn tl_about_new(&self, t: Ty) -> u32 {
        let o = self.g.opened(t);
        let own = match self.g.tys[t] {
            Tk::Dyn(_, _, m) => OBJECT | if m != t::UNMARKED { MARKED } else { 0 },
            Tk::FnPtr(_, m) if m != t::UNMARKED => MARKED,
            Tk::Proj(it, _) if self.g.is_hidden(it) => HIDDEN,
            Tk::Param(_) => OPEN,
            Tk::Closure(..) | Tk::Proj(..) => OPEN | HIDDEN,
            Tk::App(a, ..) | Tk::Struct(a) | Tk::Enum(a) if self.adt_forever(a) => FOREVER,
            _ => 0,
        };
        let mut r = SEEN | own | if o.n != 0 { LIVES } else { 0 } | o.n << COUNT;
        for t in o.parts {
            let x = self.tl_about(t);
            r = r + (x >> COUNT << COUNT) | x & ((1 << COUNT) - 1) & !OWN;
        }
        *self.tl.known.about.borrow_mut().at(t.bits() as usize) = r;
        r
    }
    /// Is there a `'static` from token `q` up to the body?
    fn head_forever(&self, mut q: u32) -> bool {
        loop {
            match self.g.tok(q) {
                t if matches!(t.kind(), k::LC | k::SEMI | k::EOF) => return false,
                t if t == tok(k::LIFE, s::STATIC) => return true,
                _ => q += 1,
            }
        }
    }
    fn adt_forever(&self, a: AdtId) -> bool {
        let x = &self.g.adts[a];
        [x.lt, x.gt & !GC, x.wh].into_iter().any(|q| q != 0 && self.head_forever(q))
    }
    fn impl_forever(&mut self, i: u32) -> bool {
        if let Some(r) = self.tl.known.forever.get(&i) {
            return *r;
        }
        let x = self.g.impl_at(i as usize);
        let r = self.head_forever(x.ty_tok) || [x.lt, x.gt & !GC].into_iter().any(|q| q != 0 && self.head_forever(q));
        self.tl.known.forever.insert(i, r);
        r
    }
    /// The same without a look at the lifetimes of the signature: no `'static` stands there, nor in what it uses.
    pub(super) fn says_little(&mut self, f: FnId) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        if fun.forever || fun.self_ty != Ty::NONE && self.tl_about(fun.self_ty) & (LIVES | OBJECT | FOREVER) != 0 {
            return false;
        }
        if fun.imp != 0 && self.impl_forever(fun.imp - 1) {
            return false;
        }
        // `fn f<'a: 'static>`, whose list names no types.
        let list = if fun.sig == 0 { 0 } else { own_list(g, fun.sig) };
        if list != 0 && self.head_forever(list) {
            return false;
        }
        let params = g.tylist.slice(fun.params as usize, fun.nparams as usize);
        if params
            .iter()
            .chain([&fun.ret])
            .any(|t| self.tl_about(*t) & (OBJECT | FOREVER) != 0)
        {
            return false;
        }
        if fun.of_trait().is_some_and(|t| self.trait_lives(t, 0) == 1) {
            return false;
        }
        g.bounds.slice(fun.b0 as usize, fun.nb as usize).iter().all(|b| {
            if !b.tr.is_trait() {
                b.tr == Asks::item(g.traits[FNONCE].t0)
            } else {
                is_fn_trait(b.tr)
                    || g.traits[b.tr.expect_trait()].np < 2
                        && g.traits[b.tr.expect_trait()].lt == 0
                        && self.trait_lives(b.tr.expect_trait(), 0) != 1
                        && g.life_slots(b.args) == 0
            }
        })
    }
    /// Is fn `f`, with the types from `gv` on, given a fn, a pointer to one, a closure or a `dyn Fn` that may take only
    /// certain lifetimes, where a bound like `F: Fn(&u8)` asks for one that takes any?
    pub(super) fn takes_fn(&self, f: FnId, gv: u32) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        // Also `F: FnMut(Self::Item)`: what that is may have some.
        let asks = |b: &Bound| is_fn_trait(b.tr) && (g.life_slots(b.args) != 0 || g.hasj(b.args));
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        // Another trait may have an `impl<F: Fn(&u8)> Handler for F`, or ask for that itself.
        let other = |b: &Bound| b.tr.is_trait() && !is_fn_trait(b.tr) && !g.is_auto(b.tr);
        let other = bounds.iter().any(other) || fun.of_trait().is_some_and(|tr| !is_fn_trait(tr));
        if !other && !bounds.iter().any(asks) {
            return false;
        }
        (0..fun.np as u32).any(|i| {
            let mut t = self.sh(self.ltl.get((gv + i) as usize).copied().unwrap_or(Ty::NONE));
            if other && self.has_code(t, 0) {
                return true;
            }
            // `&F` and `Box<F>` can be called as `F` can.
            for _ in 0..8 {
                if t == Ty::NONE {
                    return false;
                }
                t = if mods(t) != 0 {
                    self.sh(self.der(t).1)
                } else if let (Lt::App(_, s, _), true) =
                    (self.lk_any(t), self.adt_of(t) == Some(self.g.lang_adt(La::BOX)))
                {
                    self.sh(self.telem(t, s, 0))
                } else {
                    break;
                };
            }
            if t.is_local() && self.is_var(t) {
                return false;
            }
            match self.lk_any(t) {
                Lt::FnPtr(..) | Lt::Dyn(..) => self.life_slots(t) != 0,
                Lt::FnDef(..) => true,
                // `F: Fn(&'a u8)`
                _ => {
                    self.is_param(t)
                        && self.env.iter().any(|b| {
                            b.tr.is_trait()
                                && !b.args.is_local()
                                && asks(b)
                                && g.trargs(b.tr.expect_trait(), &b.args)[0] == t
                        })
                }
            }
        })
    }
    /// Is there a fn or a pointer to one in the type?
    fn has_code(&self, t: Ty, depth: u32) -> bool {
        let t = self.sh(t);
        if t == Ty::NONE || t.is_prim() || depth > 4 {
            return depth > 4;
        }
        if mods(t) != 0 {
            return self.has_code(self.der(t).1, depth + 1);
        }
        match self.lk_any(t) {
            Lt::FnDef(..) => true,
            Lt::FnPtr(..) => self.life_slots(t) != 0,
            Lt::App(_, s, n) => (0..n).any(|i| self.has_code(self.telem(t, s, i), depth + 1)),
            Lt::Tuple(s, n) => (0..n).any(|i| self.has_code(self.telem(t, s, i), depth + 1)),
            Lt::Array(t, _) | Lt::Slice(t) => self.has_code(t, depth + 1),
            _ => false,
        }
    }
    /// Does fn `f` ask nothing of the lifetimes of its arguments, and say so itself?
    pub(super) fn asks_little(&mut self, f: FnId) -> bool {
        match self.tl.known.little.get(f.row()) {
            1 => return true,
            2 => return false,
            _ => {}
        }
        let (g, fun) = (self.g, &self.g.fns[f]);
        let r = fun.opaques.is_none()
            && !fun.vari
            && !fun.asyn
            && fun.of_trait().is_none_or(|t| g.traits[t].lt == 0)
            && self.says_little(f)
            && !self.asks_any(f)
            && !g
                .bounds
                .slice(fun.b0 as usize, fun.nb as usize)
                .iter()
                .any(|b| b.tr.is_trait() && self.trait_lives(b.tr.expect_trait(), 0) == 1);
        *self.tl.known.little.at(f.row()) = 2 - r as u8;
        r
    }
    /// Does a bound of the fn that is being read say which lifetimes there are in what the fn `f` of a trait takes? In
    /// `T` of one like `From<T>`, as `U: From<&'a str>` does, or as `U: Tr<'a>`, or in an associated type, as `S:
    /// System<In = &'a str>`.
    pub(super) fn by_named_bound(&mut self, f: FnId) -> bool {
        let g = self.g;
        let Some(tr) = g.fns[f].of_trait().filter(|_| self.cur.is_some()) else {
            return false;
        };
        let params = g.tylist.slice(g.fns[f].params as usize, g.fns[f].nparams as usize);
        // `f.call((&x,))`: `F: Fn(&'a u8)` may name one.
        if is_fn_trait(tr) {
            return true;
        }
        let x = &g.traits[tr];
        let (typed, items) = (x.np > 1 || x.lt != 0, params.iter().any(|t| self.tl_about(*t) & HIDDEN != 0));
        if !typed && !items {
            return false;
        }
        let (in_type, in_item) = self.named_by_bounds();
        typed && in_type || items && in_item
    }
    /// Does a bound of the fn that is being read name a lifetime in what a trait is given, or in an associated type?
    fn named_by_bounds(&mut self) -> (bool, bool) {
        if let Some((_, r)) = self.tl.known.named.filter(|x| x.0 == self.cur) {
            return r;
        }
        let g = self.g;
        let fun = &g.fns[self.cur.unwrap()];
        let mut r = (false, false);
        for b in g.bounds.slice(fun.b0 as usize, fun.nb as usize) {
            if !b.tr.is_trait() {
                r.1 |= b.tr != Asks::item(g.traits[FNONCE].t0) && g.life_slots(g.tuple_of(b.args)[1]) != 0;
            } else if !is_fn_trait(b.tr) {
                let x = &g.traits[b.tr.expect_trait()];
                r.0 |= x.lt != 0 || x.np > 1 && g.life_slots(b.args) != 0;
            }
        }
        self.tl.known.named = Some((self.cur, r));
        r
    }
    /// Can no borrow be in a value of this type? In one of a type parameter are only those that came with it. `short`:
    /// or is it a pointer to such a value?
    pub(super) fn holds_none(&self, t: Ty, short: bool) -> bool {
        if t.is_prim() {
            return true;
        }
        let t = self.sh(t);
        if t == Ty::NONE || t.is_local() {
            return matches!(self.lk_any(t), Lt::IntVar | Lt::FloatVar);
        }
        let of = self.tl_about(t);
        if of & (LIVES | OBJECT | HIDDEN | MARKED) == 0 {
            return true;
        }
        if !short || mods(t) == 0 {
            return false;
        }
        let (k, to) = self.g.deref(t);
        k <= MUTREF && self.tl_about(to) & (LIVES | OBJECT | HIDDEN | MARKED) == 0
    }
}

impl Maker<'_, '_> {
    #[inline]
    pub(super) fn about(&self, t: Ty) -> u32 {
        self.fx.tl_about(t)
    }
    /// `G::life_slots`, which is asked for often.
    pub(super) fn slots(&self, t: Ty) -> u32 {
        if t == Ty::NONE || t.is_local() {
            return self.g.life_slots(t);
        }
        self.about(t) >> COUNT
    }
    pub(super) fn lives_in(&self, n: u32) -> bool {
        if n == NONE {
            return false;
        }
        let t = self.ty(n);
        self.about(t) & LIVES != 0
    }
    /// Is there nothing to find in this body?
    pub fn calm(&mut self) -> bool {
        let g = self.g;
        if g.full {
            return false;
        }
        let fun = &g.fns[self.fx.cur.unwrap()];
        if self.fx.tl.clos != 0 || fun.opaques.is_some() || self.binds {
            return false;
        }
        let params = g.tylist.slice(fun.params as usize, fun.nparams as usize);
        let some = params.iter().any(|t| self.about(*t) & LIVES != 0);
        // Without lifetimes of its own nothing outside can be asked for.
        let named = fun.gt != 0
            || matches!(g.tok(fun.sig - 1), k::GT | k::SHR)
            || fun.imp != 0 && g.impl_at(fun.imp as usize - 1).lt != 0;
        if !some && fun.np == 0 && self.about(fun.ret) & LIVES == 0 {
            return (!named || self.quiet) && !self.asks_any_here();
        }
        if !self.quiet {
            return false;
        }
        self.lends_one(fun, params)
            || !self.changes_params()
                && (self.takes_only(params, fun.ret)
                    || match self.fx.known_sig(self.fx.cur.unwrap()) {
                        Some(s) => self.settled(&s),
                        None => !self.fx.has_text(self.fx.cur.unwrap()),
                    })
    }
    /// Does the body put something with a lifetime into a parameter, or lend it to be changed? Then it has the
    /// lifetimes that the signature says, no shorter ones.
    fn changes_params(&self) -> bool {
        let l = &self.fx.tl.l;
        let own = |mut n: u32| loop {
            let x = &self.nodes[n as usize];
            if x.par == NONE {
                return self.fx.tl.params.iter().any(|p| p.1 == n);
            }
            // What is behind a pointer counts by the type of that.
            if matches!(x.el, El::Deref | El::Over) && mods(self.ty(x.par)) != 0 {
                return false;
            }
            n = x.par;
        };
        l.iter().any(|e| {
            let n = match e.k {
                K::Set | K::Change | K::Mut => e.node,
                K::Bind if e.x & !OF_PARAM > 1 => e.ty,
                _ => return false,
            };
            self.lives_in(n) && own(n)
        })
    }
    /// Is there only one lifetime, which nobody names?
    fn lends_one(&mut self, fun: &Func, params: &[Ty]) -> bool {
        let g = self.g;
        let all = params.iter().chain([&fun.ret]).fold(0, |r, t| r | self.about(*t));
        fun.np == 0
            && !fun.forever
            && all & (OBJECT | FOREVER | OPEN) == 0
            && params.iter().map(|t| self.slots(*t)).sum::<u32>() == 1
            && fun.gt == 0
            && !matches!(g.tok(fun.sig - 1), k::GT | k::SHR)
            && (fun.imp == 0 || g.impl_at(fun.imp as usize - 1).lt == 0 && self.about(fun.self_ty) & LIVES == 0)
    }
    /// Are the parameters covariant in all their lifetimes, and has the result none?
    fn takes_only(&mut self, params: &[Ty], ret: Ty) -> bool {
        self.about(ret) & LIVES == 0 && params.iter().all(|t| self.shrinks(*t)) && !self.item_lives(ret)
    }
    /// Is the result `Self::Item`, for which the impl says a type with lifetimes? As an associated type it has none.
    fn item_lives(&mut self, ret: Ty) -> bool {
        if self.about(ret) & HIDDEN == 0 {
            return false;
        }
        let is = guard(|| self.fx.nz(ret));
        self.fx.heard(is).is_none_or(|t| self.about(t) & LIVES != 0)
    }
    /// May all lifetimes in the type be shortened?
    pub(super) fn shrinks(&mut self, t: Ty) -> bool {
        let old = self.about(t);
        if old & LIVES == 0 {
            return true;
        }
        if old & VARIES != 0 {
            return old & SHRINKS != 0;
        }
        if mods(t) != 0 && t != Ty::NONE && !t.is_local() {
            let (k, to) = self.g.deref(t);
            if k != MUTREF {
                return self.shrinks(to);
            }
            return self.about(to) & LIVES == 0;
        }
        let mut l = vec![];
        self.variances(t, CO, &mut l);
        let r = l.iter().all(|v| *v == CO);
        if mods(t) == 0 {
            *self.fx.tl.known.about.borrow_mut().at(t.bits() as usize) |= VARIES | if r { SHRINKS } else { 0 };
        }
        r
    }
    /// Does all in the signature outlive whatever it may be asked to, except for `'static`?
    fn settled(&mut self, sig: &Sig) -> bool {
        let fun = &self.g.fns[self.fx.cur.unwrap()];
        let mut to = vec![false; sig.n as usize];
        for x in &sig.ret.l {
            match slot(*x) {
                Slot::Region(UNKNOWN) => return false,
                Slot::Region(x) if x < BOUND => to[x as usize] = true,
                Slot::Proj(_) => return false,
                _ => {}
            }
        }
        for (p, t) in sig
            .params
            .iter()
            .zip(self.g.tylist.slice(fun.params as usize, fun.nparams as usize))
        {
            let mut l = vec![];
            self.variances(*t, CO, &mut l);
            let own: Vec<u32> =
                p.l.iter()
                    .filter_map(|x| if let Slot::Region(x) = slot(*x) { Some(x) } else { None })
                    .collect();
            if own.len() != l.len() {
                return false;
            }
            for (x, v) in own.iter().zip(l) {
                if v != CO && *x < BOUND {
                    to[*x as usize] = true;
                }
            }
        }
        if to[0] {
            return false;
        }
        let known = outlived(sig);
        (1..sig.n).all(|b| {
            !to[b as usize]
                || (1..sig.n).all(|a| a == b || known[a as usize][b as usize])
                    && (0..fun.np as u32).all(|i| self.lives(sig, &known, Ty::param(i), b))
        })
    }
    /// Does the place `x`, of whose type `of` is known, ask for `'static`?
    pub(super) fn place_asks(&self, x: &Place, of: u32) -> bool {
        of & OBJECT != 0
            || of & LIVES != 0
                && match x.el {
                    El::Static => true,
                    El::Field(f) if f & PART == 0 => self.names_static(self.ty(x.par)),
                    _ => false,
                }
    }
    /// Does a value go where the type binds other lifetimes, as a `fn(&'static u8)` for a `for<'x> fn(&'x u8)`?
    pub(super) fn binds_others(&self, e: &Ev) -> bool {
        if e.k == K::Item && e.x == REIFIED {
            return true;
        }
        if e.k == K::Told && e.x != constlife::CONSTANT && e.x != constlife::WRITTEN {
            // Which type that is, only the text says.
            let code = [s::FN, s::DYN].map(kw);
            return (e.ty..self.g.skip_ty(e.ty)).any(|q| code.contains(&self.g.tok(q)));
        }
        if e.k == K::Call {
            // What a pointer or a closure takes is not looked up here.
            let c = &self.fx.tl.calls[e.node as usize];
            let args = &self.fx.tl.args[c.args.0 as usize..c.args.1 as usize];
            let takes = c.f.map(|f| {
                let fun = &self.g.fns[f];
                self.g.tylist.slice(fun.params as usize, fun.nparams as usize)
            });
            return args.iter().enumerate().any(|(i, n)| {
                *n != NONE
                    && self.about(self.ty(*n)) & MARKED != 0
                    && takes.is_none_or(|l| l.get(i).is_some_and(|t| *t != self.ty(*n)))
            });
        }
        if e.k != K::Give {
            return false;
        }
        let to = if e.node != NONE {
            self.ty(e.node)
        } else if self.fx.cur.is_some() {
            self.g.fns[self.fx.cur.unwrap()].ret
        } else {
            Ty::NONE
        };
        let from = self.ty(e.ty);
        from != to && (self.about(from) | self.about(to)) & MARKED != 0
    }
    /// Does the event ask neither for `'static` nor for a lifetime by its name? `generic`: the fn has parameters.
    #[inline]
    pub(super) fn asks_not(&mut self, e: &Ev, generic: bool) -> bool {
        match e.k {
            K::Give if e.node != NONE && matches!(self.nodes[e.ty as usize].el, El::Temp) => {
                let t = self.ty(e.ty);
                self.slots(t) < 2 || !self.has_bounds(t)
            }
            K::Told => {
                e.x != constlife::CONSTANT
                    && e.x != constlife::WRITTEN
                    && !self.binds_others(e)
                    && !(self.lives_in(e.node) && (e.ty..self.g.skip_ty(e.ty)).any(|q| self.g.tok(q).kind() == k::LIFE))
            }
            K::Call if self.binds_others(e) => false,
            K::Call => {
                let c = self.fx.tl.calls[e.node as usize];
                if c.said != 0 || c.f.is_some_and(|f| self.asks_any(f)) {
                    return false;
                }
                if c.f.is_some_and(|f| self.fx.takes_fn(f, c.gv)) {
                    return false;
                }
                // Those of a trait may be known from a bound.
                if c.f.is_some_and(|f| {
                    self.g.fns[f].of_trait().is_some_and(|t| self.g.traits[t].lt != 0) || self.fx.by_named_bound(f)
                }) {
                    return false;
                }
                // A closure and an `impl Trait` do not say what is in them: they are OPENS.
                let holds = |n: u32| n != NONE && self.holds(n);
                if !generic && !holds(c.to) && !(c.args.0..c.args.1).any(|i| holds(self.fx.tl.args[i as usize])) {
                    return true;
                }
                c.f.is_some_and(|f| self.fn_is_calm(f))
            }
            _ => true,
        }
    }
    /// Does the struct or enum have a `'static` in its fields?
    fn names_static(&self, t: Ty) -> bool {
        t != Ty::NONE && mods(t) == 0 && self.g.adt(t).is_some_and(|a| a.forever)
    }
    /// Does fn `f` ask nothing of its arguments but that they live as long as it says?
    pub(super) fn fn_is_calm(&mut self, f: FnId) -> bool {
        if let Some(r) = self.fx.tl.known.calm.get(&f) {
            return *r;
        }
        let little = self.fx.says_little(f);
        let r = little && self.g.bck < borrowck::SHOW
            || self.fx.known_sig(f).map_or(!self.fx.has_text(f), |s| {
                let fun = &self.g.fns[f];
                let bounds = self.g.bounds.slice(fun.b0 as usize, fun.nb as usize);
                let own = |b: &Bound| {
                    if !b.tr.is_trait() {
                        b.tr != Asks::item(self.g.traits[FNONCE].t0)
                    } else {
                        !is_fn_trait(b.tr)
                            && (self.g.traits[b.tr.expect_trait()].np > 1 || self.g.traits[b.tr.expect_trait()].lt != 0)
                    }
                };
                !s.params.iter().any(|p| p.l.contains(&STATIC))
                    && !s.ret.l.contains(&UNKNOWN)
                    && !s.outlives.iter().any(|x| x.1 == STATIC)
                    && !s.types.iter().any(|x| x.1 == STATIC && x.0 != Ty::NONE)
                    && (!s.ret.l.contains(&STATIC) || self.takes_only(&[fun.ret], t::UNIT))
                    && !bounds.iter().any(own)
                    && !s.asks.iter().any(|a| a.lifes.iter().any(|x| *x >= BOUND && *x != UNKNOWN))
            });
        if little && !r {
            eprintln!("WRONG: calm: fn {} asks for something", self.g.name(self.g.fns[f].name));
        }
        self.fx.tl.known.calm.insert(f, r);
        r
    }
    /// Has it a bound such as `F: Fn(&'x u8)`? What is given for `F` may be a `fn(&'static u8)`.
    fn calls_with_named(&mut self, f: FnId) -> bool {
        let g = self.g;
        let fun = &g.fns[f];
        let named = |a: &Ask| {
            let mut l = a.args.iter().flat_map(|p| &p.l);
            is_fn_trait(a.tr) && l.any(|x| matches!(slot(*x), Slot::Region(x) if x != STATIC && x < BOUND))
        };
        g.bounds
            .slice(fun.b0 as usize, fun.nb as usize)
            .iter()
            .any(|b| is_fn_trait(b.tr))
            && self.fx.known_sig(f).is_some_and(|s| s.asks.iter().any(named))
    }
    /// Does fn `f` ask that something lives for ever?
    pub(super) fn asks_ever(&mut self, f: FnId) -> bool {
        if let Some(r) = self.fx.tl.known.ever.get(&f) {
            return *r;
        }
        let g = self.g;
        let fun = &g.fns[f];
        let bounds = g.bounds.slice(fun.b0 as usize, fun.nb as usize);
        let r = bounds
            .iter()
            .any(|b| b.tr.is_trait() && self.fx.trait_lives(b.tr.expect_trait(), 0) == 1)
            || !self.fx.says_little(f)
                && self.fx.known_sig(f).is_none_or(|s| {
                    // `for<'a> T: Tr<'a>` may have an impl only for what lives longer than any `'a`; and `T:
                    // Tr<'static>` one that says it of `T`.
                    let any = |x: &u32| *x == STATIC || *x > BOUND && *x != UNKNOWN && *x & PARAM == 0;
                    let for_all = |a: &Ask| {
                        let args = a.args.iter().flat_map(|p| &p.l);
                        !is_fn_trait(a.tr) && a.lifes.iter().chain(&a.own).chain(args).any(any)
                    };
                    s.params.iter().any(|p| p.l.contains(&STATIC))
                        || s.outlives.iter().any(|x| x.1 == STATIC)
                        || s.types.iter().any(|x| x.1 == STATIC)
                        // `where &'a T: Tr` may hold only for one that lives for ever.
                        || !s.whole.is_empty()
                        || s.asks.iter().any(for_all)
                })
            || self.calls_with_named(f);
        self.fx.tl.known.ever.insert(f, r);
        r
    }
}

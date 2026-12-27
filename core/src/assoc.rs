//! What associated types and opaque types (`impl Trait`) are, by impls, by bounds in scope, or by the compiler's own
//! rules.
use crate::{attr, glob::*, lex::*};
use std::sync::atomic::{AtomicU32, Ordering::*};

impl G {
    /// Is that a type of a trait like `Pointee`, which does not wait for impls?
    #[cold]
    pub fn metadata(&self, it: u32) -> bool {
        self.innate(self.trait_of(it)).is_some()
    }
    #[inline]
    /// The fn of trait `t` that has the `impl Trait` for which `x` stands; a type may also be called `r#impl`.
    pub fn fn_around(&self, t: &Trait, x: &AType) -> Option<u32> {
        (t.f0..t.f0 + t.nf)
            .filter(|f| self.fns[*f as usize].sig <= x.tok)
            .max_by_key(|f| self.fns[*f as usize].sig)
    }
    /// What associated type `it` of a trait is in an impl with the arguments `args` and `np` parameters that does
    /// not say it, if it has a default.
    pub fn default_type(&self, it: u32, args: Ty, np: u32) -> ImplItem {
        let x = &self.atys[it as usize];
        if x.hid == 0 || x.name == s::IMPL {
            return ImplItem::NONE;
        }
        let mut l = self.trargs(self.trait_of(it), &args).to_vec();
        l.extend((0..x.np).map(|i| t::PARAM0 + np + i));
        ImplItem::of_ty(self.subst(x.hid - 1, &l))
    }
    /// Where impl `im` gives the associated type `it` of its trait.
    #[cold]
    pub fn given_at(&self, im: &TImpl, it: u32) -> u32 {
        let (x, t) = (&self.atys[it as usize], &self.traits[im.tr]);
        if x.name == s::IMPL {
            let f = self
                .fn_around(t, x)
                .map_or(Def::NONE, |f| self.iitems[(im.items + f - t.f0) as usize].def());
            return if f.is_some() { self.fns[di(f)].sig } else { im.tok };
        }
        let mut q = im.tok;
        while self.tok(q).kind() != k::LC {
            q += 1;
        }
        let end = q + self.tok(q).payload();
        while q < end && (self.tok(q) != kw(s::TYPE) || self.tok(q + 1) != tok(k::IDENT, x.name)) {
            q += 1;
        }
        if q == end {
            return im.tok;
        }
        q += 2;
        while q < end && self.tok(q) != k::EQ && self.tok(q) != k::SEMI {
            q += 1;
        }
        q + 1
    }
    /// Associated type `it` of concrete trait reference `args`, if there is an impl.
    pub fn try_proj(&self, it: u32, args: Ty) -> Option<Ty> {
        let p = self.intern(Tk::Proj(it, args));
        let r = self.appoff.read(p); // memoised here, + 1
        if r != 0 {
            return Some(self.known(r - 1));
        }
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let (tr, whole) = (self.trait_of(it), args);
        let args = self.own_split(it, args).0;
        if DEPTH.get() > self.deep() {
            self.too_deep(tr, args);
        }
        if it == OUTPUT {
            let (f, a) = self.pair(args);
            if let Some((_, q, r)) = self.callable(f) {
                if q != a {
                    return None;
                }
                self.appoff.publish(p as usize, r + 1);
                return Some(self.known(r));
            }
        }
        if self.virt(tr, args) {
            let r = self.dyn_bounds(self.trargs(tr, &args)[0]).iter().find_map(|b| {
                if b.tr == Asks::item(it) {
                    let (a, t) = self.pair(b.args);
                    (a == args).then_some(t)
                } else {
                    None
                }
            })?;
            self.appoff.publish(p as usize, r + 1);
            return Some(self.known(r));
        }
        if let Some(l) = self.innate(tr) {
            let r = self.innate_type(l, args);
            self.appoff.publish(p as usize, r + 1);
            return Some(self.known(r));
        }
        let level = Nest::on(&DEPTH);
        if let Some((c, a)) = self.flows(tr, args) {
            let x = &self.clos[c as usize];
            let r = self.subst(self.flow_ty(x.kind, x.ret, tr, it), self.tuple_of(a));
            drop(level);
            self.appoff.publish(p as usize, r + 1);
            return Some(self.known(r));
        }
        let s = self.select(tr, args, 0);
        drop(level);
        let s = s?;
        let (v, iargs) = self.slot(&s, self.iitem(mkdef(d::ATYPE, it), tr));
        // An impl whose types are yet to be read: it stays as it is until then.
        if v.is_none() && *self.ready == 1 {
            return Some(p);
        }
        if v.is_none() {
            self.no_type(it, &self.timpls[s.im as usize])
        }
        let level = Nest::on(&DEPTH);
        let Tk::Tuple(a, n) = self.tys[iargs as usize] else {
            unreachable!()
        };
        let l = self.tylist.slice(a as usize, n as usize);
        let r = if whole == args {
            self.subst(v.ty(), l)
        } else {
            self.subst(v.ty(), &[l, self.tuple_of(self.own_split(it, whole).1)].concat())
        };
        drop(level);
        // Nor is it noted if a part of it stays as it is.
        if *self.ready != 1 || !self.hasj(r) {
            self.appoff.publish(p as usize, r + 1);
        }
        Some(self.known(r))
    }
    /// `im` does not say what `it` is: it is missing, or was asked for too early.
    #[cold]
    pub fn no_type(&self, it: u32, im: &TImpl) -> ! {
        let (x, t) = (&self.atys[it as usize], &self.traits[im.tr]);
        let hidden = x.name == crate::lex::s::IMPL;
        let mut q = im.tok;
        while !matches!(self.tok(q).kind(), k::LC | k::EOF) {
            q += 1;
        }
        let says = (q..q + self.tok(q).payload())
            .any(|i| self.tok(i) == kw(crate::lex::s::TYPE) && self.tok(i + 1) == tok(k::IDENT, x.name));
        // The `impl` in the result of a fn: that is missing.
        let gone = (0..t.nf)
            .find(|k| {
                hidden && self.iitems[(im.items + k) as usize].is_none() && self.fns[(t.f0 + k) as usize].body == 0
            })
            .map(|k| self.fns[(t.f0 + k) as usize].name);
        let gone = if hidden {
            gone
        } else {
            (im.par == 0 && !says).then_some(x.name)
        };
        fail(
            im.tok,
            match gone {
                Some(n) => format!("not all trait items implemented, missing: `{}`", self.name(n)),
                None => "unsupported: a constant used in an associated type depends on that type".into(),
            },
        )
    }
    #[inline]
    /// The opaque type that the body of a trait's fn defines, for the associated type `it` that an `impl` in its result
    /// stands for.
    pub fn defined(&self, it: u32) -> u32 {
        let x = &self.atys[it as usize];
        if x.name == crate::lex::s::IMPL && !x.of.is_opaque() && x.hid != 0 {
            x.hid - 1
        } else {
            it
        }
    }
    /// The trait of associated type `it`. Who may have an opaque type asks `AType::of`.
    #[inline]
    #[track_caller]
    pub fn trait_of(&self, it: u32) -> TraitId {
        self.atys[it as usize].of.expect_trait()
    }
    pub fn opaque(&self, it: u32) -> bool {
        self.atys[it as usize].of.is_opaque()
    }
    /// `t`, with opaque types replaced by what they are if this thread may know. All that is memoised while bodies were
    /// checked may have some.
    #[inline]
    pub fn known(&self, t: Ty) -> Ty {
        // The parameters of the fn that is read stay.
        const OWN: [Ty; t::NPARAM as usize] = {
            let mut l = [0; t::NPARAM as usize];
            let mut i = 0;
            while i < l.len() {
                l[i] = t::PARAM0 + i as u32;
                i += 1;
            }
            l
        };
        if self.hasp(t) && shown() {
            self.subst(t, &OWN)
        } else {
            t
        }
    }
    /// `AType::hid` of an opaque type, while bodies are read: another thread may just be telling it.
    pub fn hid_of(&self, it: u32) -> u32 {
        self.hidden_in(it).load(Acquire)
    }
    pub fn set_hid(&self, it: u32, hid: u32) {
        self.hidden_in(it).store(hid, Release);
    }
    /// The same for `AType::end`.
    pub fn end_of_opaque(&self, it: u32) -> u32 {
        self.end_in(it).load(Acquire)
    }
    pub fn set_end(&self, it: u32, end: u32) {
        self.end_in(it).store(end, Release);
    }
    fn end_in(&self, it: u32) -> &AtomicU32 {
        // SAFETY: the row stays where it is.
        unsafe { AtomicU32::from_ptr(&raw mut (*self.atys.spot(it as usize)).end) }
    }
    fn hidden_in(&self, it: u32) -> &AtomicU32 {
        // SAFETY: the row stays where it is.
        unsafe { AtomicU32::from_ptr(&raw mut (*self.atys.spot(it as usize)).hid) }
    }
    /// The type behind an opaque type with known arguments.
    #[cold]
    pub fn reveal(&self, it: u32, a: Ty) -> Ty {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let p = self.intern(Tk::Proj(it, a));
        let r = self.appoff.read(p);
        if r != 0 {
            return r - 1;
        }
        let x = &self.atys[it as usize];
        if DEPTH.get() > 100 {
            fail(x.tok, "cannot resolve opaque type");
        }
        let f = x.of.as_fn().unwrap_or(NONE);
        // That of another crate is found when it is needed. Of this one all bodies have been checked, unless
        // `find_tail` asks while one is read: a body is always read as by one who does not know what is behind opaque
        // types.
        crate::glob::hiding(|| {
            if f < self.base.fns {
                crate::instances::ask_body(self, f);
            }
            if self.hid_of(it) == 0 {
                crate::instances::ask_own(self, it);
            }
        });
        let hidden = self.hid_of(it);
        if hidden == 0 {
            fail(x.tok, "cannot resolve opaque type");
        }
        let level = Nest::on(&DEPTH);
        // It is kept for all, so with nothing opaque in it.
        let r = crate::glob::showing(true, || self.subst(hidden - 1, self.tuple_of(self.known(a))));
        drop(level);
        self.appoff.publish(p as usize, r + 1);
        r
    }
    /// Is a value of an opaque type of this crate in one of type `t`?
    #[cold]
    pub fn has_opaque(&self, t: Ty, depth: u32) -> bool {
        if t == NONE || t == t::UNIT || mods(t) != 0 || depth > 60 {
            return false;
        }
        let list = |a: u32, n: u32| (a..a + n).any(|i| self.has_opaque(self.tylist[i as usize], depth + 1));
        match self.tys[t as usize] {
            Tk::Proj(it, _) => self.opaque(it) && it >= self.base.atys,
            Tk::Tuple(a, n) => list(a, n),
            Tk::Array(e, _) => self.has_opaque(e, depth + 1),
            Tk::App(a, ..) if a == self.lang[La::PHANTOM as usize] => false,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                self.all_fields(t).iter().any(|x| self.has_opaque(x.2, depth + 1))
            }
            _ => false,
        }
    }
    /// Fails if an opaque type of this crate is made of itself.
    #[cold]
    pub fn endless(&self) {
        /// The same for what a value of type `t` consists of.
        fn inside(g: &G, t: Ty, depth: u32, on: &mut Vec<u32>, done: &mut Vec<bool>) {
            if t == NONE || t == t::UNIT || mods(t) != 0 || depth > 60 {
                return;
            }
            match g.tys[t as usize] {
                Tk::Tuple(a, n) => {
                    for i in a..a + n {
                        inside(g, g.tylist[i as usize], depth + 1, on, done);
                    }
                }
                Tk::Closure(c, _) => {
                    let c = &g.clos[c as usize];
                    for i in c.caps..c.caps + c.ncaps {
                        inside(g, g.tylist[i as usize], depth + 1, on, done);
                    }
                }
                Tk::Array(e, _) => inside(g, e, depth + 1, on, done),
                Tk::App(a, ..) if a == g.lang[La::PHANTOM as usize] => {}
                Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                    for x in g.all_fields(t) {
                        inside(g, x.2, depth + 1, on, done);
                    }
                }
                Tk::Proj(it, _) if g.opaque(it) => walk(g, t, on, done),
                _ => {}
            }
        }
        fn walk(g: &G, t: Ty, on: &mut Vec<u32>, done: &mut Vec<bool>) {
            let list = |a: u32, n: u32, on: &mut Vec<u32>, done: &mut Vec<bool>| {
                for i in a..a + n {
                    walk(g, g.tylist[i as usize], on, done);
                }
            };
            if t == NONE {
                return;
            }
            match g.tys[(t & BASE) as usize] {
                Tk::Tuple(a, n) | Tk::App(_, a, n) => list(a, n, on, done),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Dyn(_, e, _) => {
                    walk(g, e, on, done)
                }
                // A future may hold itself behind a pointer.
                Tk::Closure(c, _) if g.clos[c as usize].kind >= CORO => inside(g, t, 0, on, done),
                Tk::Closure(c, _) => {
                    let c = &g.clos[c as usize];
                    list(c.caps, c.ncaps, on, done);
                }
                Tk::Proj(it, a) => {
                    walk(g, a, on, done);
                    let x = &g.atys[it as usize];
                    if !x.of.is_opaque() || it < g.base.atys || done[(it - g.base.atys) as usize] {
                        return;
                    }
                    if on.contains(&it) {
                        fail(
                            x.tok,
                            if x.hid != 0 && g.coro(x.hid - 1).is_some() {
                                "recursion in an async fn requires boxing"
                            } else {
                                "cannot resolve opaque type"
                            },
                        );
                    }
                    on.push(it);
                    if x.hid != 0 {
                        walk(g, x.hid - 1, on, done);
                    }
                    on.pop();
                    done[(it - g.base.atys) as usize] = true;
                }
                _ => {}
            }
        }
        let mut done = vec![false; self.atys.len() - self.base.atys as usize];
        for it in self.base.atys..self.atys.len() as u32 {
            if self.opaque(it) {
                walk(self, self.intern(Tk::Proj(it, self.intern_tuple(&[]))), &mut vec![], &mut done);
            }
        }
    }
    /// Is `sup` a supertrait of `tr`, or one of a supertrait?
    pub fn has_super(&self, tr: TraitId, sup: TraitId, depth: u32) -> bool {
        let t = &self.traits[tr];
        depth < 16
            && self
                .bounds
                .slice(t.b0 as usize, t.ns as usize)
                .iter()
                .any(|b| b.tr.is_trait() && (b.tr == sup || self.has_super(b.tr.expect_trait(), sup, depth + 1)))
    }
    /// Do the supertraits of `tr`, or theirs, name associated types?
    pub fn supers_name(&self, tr: Asks, depth: u32) -> bool {
        if depth > 8 || !tr.is_trait() {
            return false;
        }
        let t = &self.traits[tr.expect_trait()];
        self.bounds
            .slice(t.b0 as usize, t.ns as usize)
            .iter()
            .any(|b| self.hasj(b.args) || self.supers_name(b.tr, depth + 1))
    }
    #[cold]
    #[inline(never)]
    pub fn no_proj(&self, it: u32, args: Ty) -> Ty {
        // The bounds of an `impl Trait` that a closure returns are not known here: it stays as it is until the thread
        // may know the type itself.
        if !shown() && self.hasc(args) {
            return self.intern(Tk::Proj(it, args));
        }
        // Nor can anything be said of an associated type whose impl is yet to be read, see `try_proj`.
        if *self.ready == 1 && self.hasj(args) {
            return self.intern(Tk::Proj(it, args));
        }
        let (tr, of) = (self.trait_of(it), self.own_split(it, args).0);
        // The impl was not found because this type is needed to find it. The search for a better reason would come back
        // here, and again.
        if self.is_sought(tr, of) {
            let itself = self.tyname(self.intern(Tk::Proj(it, args)));
            fail(0, format!("overflow evaluating the requirement `{itself} == _`"));
        }
        self.unmet(Written::NOWHERE, tr, of).raise()
    }
    /// The arguments of the trait in those of associated type `it`, and its own if it has any (else `()`), see gat.rs.
    #[inline]
    pub fn own_split(&self, it: u32, a: Ty) -> (Ty, Ty) {
        if self.atys[it as usize].np == 0 {
            (a, t::UNIT)
        } else {
            self.pair(a)
        }
    }
    /// Position of a trait's fn, const or type among the items of an impl.
    pub fn iitem(&self, x: Def, tr: TraitId) -> u32 {
        let t = &self.traits[tr];
        let i = di(x) as u32;
        // The fns are first, then the constants, then the types.
        match dk(x) {
            d::FN => i - t.f0,
            d::CONST => i - t.c0.bits() + t.nf,
            _ => i - t.t0 + t.nf + t.nc,
        }
    }
    /// The first parameter of an impl that is settled neither by its header `args`, nor by what its bounds say about
    /// those that are.
    pub fn unsettled(&self, args: Ty, np: u32, l: &[Bound]) -> Option<u32> {
        let mut k: Vec<bool> = (0..np).map(|i| self.occurs(args, i)).collect();
        loop {
            let old = k.clone();
            for b in l {
                if !b.tr.is_trait() {
                    let (a, t) = self.pair(b.args);
                    if !self.mentions(a, &|i| !k[i as usize]) {
                        for i in 0..np {
                            k[i as usize] |= self.occurs(t, i);
                        }
                    }
                }
            }
            if k == old {
                return k.iter().position(|settled| !settled).map(|i| i as u32);
            }
        }
    }
    /// Does a closure occur in `t` whose fn is still being read?
    pub fn unread(&self, t: Ty) -> bool {
        if t & LOCAL != 0 || !self.hasc(t) {
            return false;
        }
        let list = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize).iter().any(|t| self.unread(*t));
        match self.tys[(t & BASE) as usize] {
            Tk::Closure(c, a) => self.clos[c as usize].kind == 0 || self.unread(a),
            Tk::App(_, a, n) | Tk::Tuple(a, n) => list(a, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Proj(_, e) => {
                self.unread(e)
            }
            _ => false,
        }
    }
    /// Binds the parameters that only bounds settle, see `settled`; false if a bound does not hold. `env`: bounds in
    /// scope.
    #[cold]
    pub fn bind_rest(&self, l: &[Bound], b: &mut [Ty], rlx: u64, env: &[Bound], depth: u32) -> bool {
        while b.contains(&NONE) {
            let n = b.iter().filter(|x| **x == NONE).count();
            for x in l {
                if !x.tr.is_trait() {
                    let (a, t) = self.pair(x.args);
                    if !self.mentions(a, &|i| b[i as usize] == NONE) {
                        let Some(r) =
                            self.output_of(x.tr.expect_item(), self.led_in(self.subst(a, b), env, depth), env)
                        else {
                            return false;
                        };
                        let r = if self.hasj(r) && depth < 32 {
                            self.led(r, env, depth)
                        } else {
                            r
                        };
                        if !self.matr(t, r, b, rlx) {
                            return false;
                        }
                    }
                }
            }
            if n == b.iter().filter(|x| **x == NONE).count() {
                return false;
            }
        }
        true
    }
    /// How `f`, a type with parameters, can be called with the arguments `l`, and what it returns. What a closure is
    /// must be known by now.
    #[cold]
    pub fn called_with(&self, f: Ty, l: Ty) -> Option<(u8, Ty)> {
        if f & LOCAL != 0 || self.unread(f) {
            return None;
        }
        self.callable(f).filter(|x| x.1 == l).map(|x| (x.0, x.2))
    }
    /// The associated type `it` of `a` if that is a closure or a future, which have no impl.
    #[cold]
    fn body_gives(&self, it: u32, a: Ty) -> Option<Ty> {
        if it == OUTPUT {
            let (f, l) = self.pair(a);
            return self.called_with(f, l).map(|x| x.1);
        }
        if a & LOCAL != 0 || !self.hasc(a) || self.unread(a) || self.flows(self.trait_of(it), a).is_none() {
            return None;
        }
        self.try_proj(it, a)
    }
    /// The associated type `it` of `a`: what `env` tells or an impl. Of a type with parameters it may stay as it is.
    pub fn output_of(&self, it: u32, a: Ty, env: &[Bound]) -> Option<Ty> {
        let told = env
            .iter()
            .filter(|e| e.tr == Asks::item(it))
            .map(|e| self.pair(e.args))
            .find(|e| e.0 == a);
        if let Some((_, t)) = told {
            return Some(t);
        }
        if a & LOCAL != 0 {
            return None;
        }
        if self.hasp(a) {
            if let Some(t) = self.body_gives(it, a) {
                return Some(t);
            }
        }
        if self.hasp(a) {
            return Some(self.told(self.intern(Tk::Proj(it, a)), env));
        }
        self.try_proj(it, a)
    }
    /// The associated type `it` of `a` if that is an `impl Iterator<Item = u8>`, which says so.
    #[cold]
    fn opaque_says(&self, it: u32, a: Ty) -> Option<Ty> {
        let me = self.trargs(self.trait_of(it), &a)[0];
        let Tk::Proj(o, own) = self.tys[(me & BASE) as usize] else {
            return None;
        };
        if mods(me) != 0 || !self.opaque(o) {
            return None;
        }
        let (x, own) = (&self.atys[o as usize], self.tuple_of(own));
        // The bounds are about the opaque type, not about what it is.
        let old = show(false);
        let r = self
            .bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr == Asks::item(it))
            .map(|b| self.pair(self.subst(b.args, own)))
            .find(|b| b.0 == a)
            .map(|b| b.1);
        show(old);
        r
    }
    /// `t` with the associated types in it replaced of which `of` tells what they are.
    pub fn with_items(&self, mut t: Ty, of: &dyn Fn(u32, Ty) -> Option<Ty>) -> Ty {
        for _ in 0..8 {
            let Some((from, to)) = self.item_in(t, of) else { break };
            t = self.swap(t, from, to);
        }
        t
    }
    /// One of those, and what it is.
    fn item_in(&self, t: Ty, of: &dyn Fn(u32, Ty) -> Option<Ty>) -> Option<(Ty, Ty)> {
        let t = t & BASE;
        if t & LOCAL != 0 || !self.hasj(t) {
            return None;
        }
        match self.tys[t as usize] {
            Tk::Proj(it, a) => of(it, a).filter(|x| *x != t).map(|x| (t, x)).or_else(|| self.item_in(a, of)),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnDef(_, e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => {
                self.item_in(e, of)
            }
            Tk::Tuple(a, n) | Tk::App(_, a, n) => self
                .tylist
                .slice(a as usize, n as usize)
                .iter()
                .find_map(|x| self.item_in(*x, of)),
            _ => None,
        }
    }
    /// `t` with the associated types replaced that the bounds of others tell: with `trait Filter { type Future: Try<Ok
    /// = Self::Extract>; .. }` `<T::Future as Try>::Ok` is `T::Extract`.
    pub fn told_by_items(&self, t: Ty) -> Ty {
        self.with_items(t, &|it, a| self.item_gives(it, a))
    }
    /// `t` with those replaced that `env` and the impls that fit tell, as in the bound `G: FnOnce(F::Output) -> U`.
    #[cold]
    pub fn led_in(&self, t: Ty, env: &[Bound], depth: u32) -> Ty {
        if !self.hasj(t) {
            return t;
        }
        if depth > 16 {
            self.cut_short();
            return t;
        }
        self.with_items(self.told(t, env), &|it, a| self.type_by_impl(it, a, env, depth + 1).map(|t| self.told(t, env)))
    }
    /// The associated type `it` of `a` if that is one of a trait whose bounds there say it.
    fn item_gives(&self, it: u32, a: Ty) -> Option<Ty> {
        if self.opaque(it) {
            return None;
        }
        let me = self.trargs(self.trait_of(it), &a)[0];
        let (0, Tk::Proj(of, whole)) = (mods(me), self.tys[(me & BASE) as usize]) else {
            return None;
        };
        if self.opaque(of) {
            return None;
        }
        let x = &self.atys[of as usize];
        let (args, own) = self.own_split(of, whole);
        let mut l = self.trargs(self.trait_of(of), &args).to_vec();
        if own != t::UNIT {
            l.extend(self.tuple_of(own));
        }
        self.bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr == Asks::item(it))
            .map(|b| self.pair(self.subst(b.args, &l)))
            .find(|b| b.0 == a)
            .map(|b| b.1)
    }
    /// The associated type `it` of `a`, which has parameters in it, if the only impl that fits gives it.
    #[cold]
    pub fn type_by_impl(&self, it: u32, a: Ty, env: &[Bound], depth: u32) -> Option<Ty> {
        // An opaque type is no associated one.
        if self.opaque(it) {
            return None;
        }
        if a & LOCAL != 0 {
            return None;
        }
        let (a, own) = self.own_split(it, a);
        if own == t::UNIT {
            if let Some(t) = self.body_gives(it, a) {
                return Some(t);
            }
        }
        if own == t::UNIT {
            if let Some(t) = self.opaque_says(it, a).or_else(|| self.item_gives(it, a)) {
                return Some(t);
            }
        }
        self.asked_once(Goal::Is(it, a, own), env, depth, || self.type_by_impl_of(it, a, own, env, depth))
    }
    /// The last part of `type_by_impl`: `it` of `a` with the arguments `own`, by the impls.
    fn type_by_impl_of(&self, it: u32, a: Ty, own: Ty, env: &[Bound], depth: u32) -> Option<Ty> {
        let tr = self.trait_of(it);
        // `<M::Data as Yokeable>::Output`
        let mut within = a;
        for _ in 0..16 {
            let Tk::Proj(i, x) = self.tys[(within & BASE) as usize] else {
                break;
            };
            if mods(within) != 0 {
                break;
            }
            within = if !self.opaque(i) {
                let Some(t) = self.type_by_impl(i, x, env, depth + 1) else {
                    break;
                };
                t
            } else if shown() {
                self.reveal(i, x)
            } else {
                break;
            };
        }
        if within != a && own == t::UNIT {
            if let Some(t) = self.body_gives(it, within) {
                return Some(t);
            }
        }
        let a = within;
        let mut chosen: Option<Chosen> = None;
        for h in [self.head(self.trargs(tr, &a)[0]), ANY] {
            let mut l = self.impls_for(tr, h, || Some(self.second(tr, a)));
            while let Some((c, im)) = l.next(self) {
                let mut b = vec![NONE; im.np as usize];
                if chosen.is_some_and(|x| x.im == c - 1) || !self.matr(im.args, a, &mut b, im.rlx) {
                    continue;
                }
                let l = self.bounds.slice(im.b0 as usize, im.nb as usize);
                if im.par != 0 {
                    return None;
                }
                // Of impls only one holds for a type.
                if !self.bind_rest(l, &mut b, im.rlx, env, depth)
                    || !l.iter().all(|x| self.follows(x.tr, self.subst(x.args, &b), env, depth))
                {
                    continue;
                }
                if chosen.is_some() {
                    return None;
                }
                chosen = Some(Chosen { im: c - 1, iargs: self.intern_tuple(&b), args: a });
            }
        }
        let r = chosen?;
        let k = self.iitem(mkdef(d::ATYPE, it), tr);
        let (v, iargs) = self.slot(&r, k);
        (v.is_some() && !self.is_default(&self.timpls[r.im as usize], k)).then(|| {
            self.subst(v.ty(), &[self.tuple_of(iargs), if own == t::UNIT { &[] } else { self.tuple_of(own) }].concat())
        })
    }
    /// `t` with the associated types replaced that `env` tells: `S::Stack: List<Item = u8>`.
    #[cold]
    pub fn told(&self, mut t: Ty, env: &[Bound]) -> Ty {
        for _ in 0..8 {
            let old = t;
            for b in env.iter().filter(|b| b.tr.as_item().is_some() && b.args & LOCAL == 0) {
                let l = self.tuple_of(b.args);
                t = self.swap(t, self.intern(Tk::Proj(b.tr.expect_item(), l[0])), l[1]);
            }
            if t == old || !self.hasj(t) {
                break;
            }
        }
        t
    }
    /// Do the bounds of associated type `it` of `whole` in its trait, or what these are bounds on in turn, say `args:
    /// tr`?
    #[cold]
    pub fn item_says(&self, it: u32, whole: Ty, tr: TraitId, args: Ty) -> bool {
        let x = &self.atys[it as usize];
        // An `impl Trait` is in no trait: its arguments are the parameters of the fn, and its bounds are about itself,
        // not about what it is.
        let opaque = self.opaque(it);
        let l = if opaque {
            if whole == t::UNIT {
                vec![]
            } else {
                self.tuple_of(whole).to_vec()
            }
        } else {
            let (a, own) = self.own_split(it, whole);
            let mut l = self.trargs(self.trait_of(it), &a).to_vec();
            if own != t::UNIT {
                l.extend(self.tuple_of(own));
            }
            l
        };
        let old = if opaque { show(false) } else { shown() };
        let mut said = self
            .bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr.is_trait())
            .map(|b| Bound { tr: b.tr, args: self.subst(b.args, &l) })
            .collect();
        self.supers(&mut said);
        show(old);
        said.contains(&Bound { tr: tr.into(), args })
    }
    /// What associated type `t`, which has parameters in it, is by `env` and the impls that fit.
    #[cold]
    fn led(&self, mut t: Ty, env: &[Bound], depth: u32) -> Ty {
        for depth in depth..32 {
            t = self.told(t, env);
            let (0, Tk::Proj(it, a)) = (mods(t), self.tys[(t & BASE) as usize]) else {
                break;
            };
            let Some(y) = self.type_by_impl(it, a, env, depth + 1) else {
                break;
            };
            t = y;
            if depth == 31 {
                self.cut_short();
            }
        }
        t
    }
    /// Is associated type `x`, which has parameters in it, `t` by `env` and the impls that fit?
    #[cold]
    pub fn leads_to(&self, mut x: Ty, t: Ty, env: &[Bound], depth: u32) -> bool {
        for depth in depth..32 {
            let (0, Tk::Proj(it, a)) = (mods(x), self.tys[(x & BASE) as usize]) else {
                return false;
            };
            let Some(y) = self.type_by_impl(it, a, env, depth + 1) else {
                return false;
            };
            x = if y == t { y } else { self.told(y, env) };
            if x == t {
                return true;
            }
        }
        false
    }
    /// The associated type of such a trait for type `t` without parameters: of `Pointee` the metadata, of
    /// `DiscriminantKind` the type of the discriminant.
    #[cold]
    pub fn innate_type(&self, la: La, t: Ty) -> Ty {
        if la == La::DISCR {
            return self.adt(t).filter(|a| a.is_enum()).map_or(t::U8, |a| {
                if a.repr >> attr::INT == 0 {
                    t::ISIZE
                } else {
                    a.repr >> attr::INT
                }
            });
        }
        if !self.no_size(t) {
            return t::UNIT;
        }
        let t = self.end_of(t);
        if !self.is_dyn(t) {
            return t::USIZE;
        }
        let m = self.lang[La::DYNMETA as usize];
        if m == 0 {
            fail(0, "unsupported: the metadata of a trait object: core has no `DynMetadata`");
        }
        self.intern_app(m, &[t])
    }
    /// The same for the associated type `t`, also by what is above the traits in `l`, or do they say which type it is?
    #[cold]
    pub fn proj_size(&self, t: Ty, l: &[Bound]) -> bool {
        let Tk::Proj(it, _) = self.tys[t as usize] else {
            return false;
        };
        let mut l = l.to_vec();
        self.supers(&mut l);
        // `trait A: Deref<Target: Sized>`
        for i in 0..l.len() {
            let Bound { tr, args } = l[i];
            if !tr.is_trait() {
                continue;
            }
            let x = self.traits[tr.expect_trait()];
            l.extend(
                self.bounds
                    .slice((x.b0 + x.ns) as usize, (x.na - x.ns) as usize)
                    .iter()
                    .map(|s| Bound { tr: s.tr, args: self.subst(s.args, self.trargs(tr.expect_trait(), &args)) }),
            );
        }
        self.asks_size(t, &l)
            || l.iter()
                .any(|b| b.tr == Asks::item(it) && self.bound_without_size(t, b).is_none())
    }
    /// The type that bound `b` says the associated type `t` is, if that has no size: `str` for `T: Deref<Target =
    /// str>`.
    #[cold]
    pub fn bound_without_size(&self, t: Ty, b: &Bound) -> Option<Ty> {
        let Tk::Proj(it, of) = self.tys[t as usize] else {
            return None;
        };
        if b.tr != Asks::item(it) || b.args & LOCAL != 0 {
            return None;
        }
        let args = self.tuple_of(b.args);
        (args[0] == of && self.no_size(args[1])).then_some(args[1])
    }
    /// The trait that a coroutine of such a kind has of itself.
    pub fn flow_tr(kind: u8) -> La {
        match kind {
            CORO => La::FUTURE,
            GENR => La::ITERATOR,
            AGEN => La::AITER,
            _ => La::COROUTINE,
        }
    }
    /// `args` of trait `tr`, if its type is a coroutine that has the trait of itself.
    #[inline]
    pub fn flows(&self, tr: TraitId, args: Ty) -> Option<(u32, Ty)> {
        if self.traits[tr].lang == 0 {
            None
        } else {
            self.flows1(tr, args)
        }
    }
    fn flows1(&self, tr: TraitId, args: Ty) -> Option<(u32, Ty)> {
        let l = self.traits[tr].lang;
        if ![La::FUTURE, La::ITERATOR, La::FUSED, La::COROUTINE, La::AITER]
            .iter()
            .any(|x| *x as u8 + 1 == l)
        {
            return None;
        }
        let (me, arg) = if l == La::COROUTINE as u8 + 1 {
            self.pair(args)
        } else {
            (args, NONE)
        };
        let (c, a) = self.coro(me)?;
        let x = &self.clos[c as usize];
        let of = Self::flow_tr(x.kind);
        (of as u8 + 1 == l && (arg == NONE || self.subst(self.pair(x.params).1, self.tuple_of(a)) == arg)
            || of == La::ITERATOR && l == La::FUSED as u8 + 1)
            .then_some((c, a))
    }
    /// The associated type `it` of trait `tr` for one of `kind` with `Clo::ret`.
    pub fn flow_ty(&self, kind: u8, ret: Ty, tr: TraitId, it: u32) -> Ty {
        if kind < COR {
            ret
        } else {
            let (y, r) = self.pair(ret);
            if it == self.traits[tr].t0 {
                y
            } else {
                r
            }
        }
    }
    /// Is it an associated type that may have no size?
    #[inline]
    pub fn open_proj(&self, t: Ty) -> bool {
        mods(t) == 0
            && t & LOCAL == 0
            && self.hasj(t)
            && matches!(self.tys[t as usize], Tk::Proj(it, _) if self.atys[it as usize].rlx)
    }
}

//! What associated types and opaque types (`impl Trait`) are, by impls, by bounds in scope, or by the compiler's own
//! rules.
use crate::{glob::*, lex::*};

impl G {
    /// Is that a type of a trait like `Pointee`, which does not wait for impls?
    #[cold]
    pub fn metadata(&self, it: ATyId) -> bool {
        self.innate(self.trait_of(it)).is_some()
    }
    #[inline]
    /// The fn of trait `t` that has the `impl Trait` for which `x` stands; a type may also be called `r#impl`.
    pub fn fn_around(&self, t: &Trait, x: &AType) -> Option<FnId> {
        (t.f0.run(t.nf))
            .filter(|f| self.fns[*f].sig <= x.tok)
            .max_by_key(|f| self.fns[*f].sig)
    }
    /// What associated type `it` of a trait is in an impl with the arguments `args` and `np` parameters that does
    /// not say it, if it has a default.
    pub fn default_type(&self, it: ATyId, args: Ty, np: u32) -> ImplItem {
        let x = &self.atys[it];
        let Some(default) = x.hid.get() else {
            return ImplItem::NONE;
        };
        let mut l = self.trargs(self.trait_of(it), &args).to_vec();
        l.extend((0..x.np).map(|i| Ty::param(np + i)));
        ImplItem::of_ty(self.subst(default, &l))
    }
    /// Where impl `im` gives the associated type `it` of its trait.
    #[cold]
    pub fn given_at(&self, im: &TImpl, it: ATyId) -> u32 {
        let (x, t) = (&self.atys[it], &self.traits[im.tr]);
        if x.name == s::IMPL {
            let f = self
                .fn_around(t, x)
                .map_or(Def::NONE, |f| self.iitems[(im.items + f.behind(t.f0)) as usize].def());
            return if f.is_some() { self.fns[FnId::of(f)].sig } else { im.tok };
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
    /// What `try_proj` or `reveal` has found `p` to be, a `Tk::Proj`.
    #[inline]
    fn projected(&self, p: Ty) -> Option<Ty> {
        debug_assert!(matches!(self.itself(p), Some(Tk::Proj(..))));
        Maybe::of_bits(self.found.row(p).get()).get()
    }
    #[inline]
    fn keep_projected(&self, p: Ty, is: Ty) {
        debug_assert!(matches!(self.itself(p), Some(Tk::Proj(..))));
        self.found.row(p).set(Maybe::from(Some(is)).bits());
    }
    /// Associated type `it` of concrete trait reference `args`, if there is an impl.
    pub fn try_proj(&self, it: ATyId, args: Ty) -> Option<Ty> {
        let p = self.intern(Tk::Proj(it, args));
        if let Some(r) = self.projected(p) {
            return Some(self.known(r));
        }
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if DEPTH.get() > self.deep() {
            self.too_deep(self.trait_of(it), self.own_split(it, args).0);
        }
        // An `async` closure has two bodies, and this says which future is meant: that of a call by reference, or by value.
        let (tr, of) = (self.trait_of(it), self.own_split(it, args).0);
        if let Some(gives) = self.called_async(tr, of) {
            let is_value = self.traits[tr].is(La::ASYNC_ONCE) && it != self.traits[tr].t0;
            let is = if is_value {
                self.try_proj(self.traits[self.lang_trait(La::FUTURE)?].t0, gives)?
            } else {
                gives
            };
            self.keep_projected(p, is);
            return Some(self.known(is));
        }
        let level = Nest::on(&DEPTH);
        let is = self.given_type(p)?;
        drop(level);
        // It is not noted if a part of it stays as it is.
        if self.ready.peek() > 1 || !self.hasj(is) {
            self.keep_projected(p, is);
        }
        Some(self.known(is))
    }
    /// `im` does not say what `it` is: it is missing, or was asked for too early.
    #[cold]
    pub fn no_type(&self, it: ATyId, im: &TImpl) -> ! {
        let (x, t) = (&self.atys[it], &self.traits[im.tr]);
        let hidden = x.name == crate::lex::s::IMPL;
        let mut q = im.tok;
        while !matches!(self.tok(q).kind(), k::LC | k::EOF) {
            q += 1;
        }
        let says = (q..q + self.tok(q).payload())
            .any(|i| self.tok(i) == kw(crate::lex::s::TYPE) && self.tok(i + 1) == tok(k::IDENT, x.name));
        // The `impl` in the result of a fn: that is missing.
        let gone = (0..t.nf)
            .find(|k| hidden && self.iitems[(im.items + k) as usize].is_none() && !self.fns[t.f0.nth(*k)].has_body())
            .map(|k| self.fns[t.f0.nth(k)].name);
        let gone = if hidden {
            gone
        } else {
            (im.par.is_none() && !says).then_some(x.name)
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
    pub fn defined(&self, it: ATyId) -> ATyId {
        self.atys[it].defines.get().unwrap_or(it)
    }
    /// The trait of associated type `it`. Who may have an opaque type asks `AType::of`.
    #[inline]
    #[track_caller]
    pub fn trait_of(&self, it: ATyId) -> TraitId {
        self.atys[it].of.peek().expect_trait()
    }
    pub fn opaque(&self, it: ATyId) -> bool {
        self.atys[it].of.peek().is_opaque()
    }
    /// `t`, with opaque types replaced by what they are if this thread may know. All that is memoised while bodies were
    /// checked may have some.
    #[inline]
    pub fn known(&self, t: Ty) -> Ty {
        // The parameters of the fn that is read stay.
        const OWN: [Ty; t::NPARAM as usize] = {
            let mut l = [t::UNIT; t::NPARAM as usize];
            let mut i = 0;
            while i < l.len() {
                l[i] = Ty::param(i as u32);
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
    /// The type behind an opaque type with known arguments.
    #[cold]
    pub fn reveal(&self, it: ATyId, a: Ty) -> Ty {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let p = self.intern(Tk::Proj(it, a));
        if let Some(r) = self.projected(p) {
            return r;
        }
        let x = &self.atys[it];
        if DEPTH.get() > 100 {
            fail(x.tok, "cannot resolve opaque type");
        }
        let f = x.of.peek().as_fn();
        // That of another crate is found when it is needed. Of this one all bodies have been checked, unless
        // `find_tail` asks while one is read: a body is always read as by one who does not know what is behind opaque
        // types.
        crate::glob::hiding(|| {
            if let Some(f) = f.filter(|f| *f < self.base.fns) {
                crate::instances::ask_body(self, f);
            }
            if self.atys[it].hid.get().is_none() {
                crate::instances::ask_own(self, it);
            }
        });
        let Some(hidden) = self.atys[it].hid.get() else {
            fail(x.tok, "cannot resolve opaque type")
        };
        let level = Nest::on(&DEPTH);
        // It is kept for all, so with nothing opaque in it.
        let r = crate::glob::showing(true, || self.subst(hidden, self.tuple_of(self.known(a))));
        drop(level);
        self.keep_projected(p, r);
        r
    }
    /// Is a value of an opaque type of this crate in one of type `t`?
    #[cold]
    pub fn has_opaque(&self, t: Ty, depth: u32) -> bool {
        if t == Ty::NONE || t == t::UNIT || mods(t) != 0 || depth > 60 {
            return false;
        }
        let list = |a: List| self.list(a).iter().any(|i| self.has_opaque(*i, depth + 1));
        match self.tys[t] {
            Tk::Proj(it, _) => self.opaque(it) && it >= self.base.atys,
            Tk::Tuple(a) => list(a),
            Tk::Array(e, _) => self.has_opaque(e, depth + 1),
            Tk::App(a, ..) if self.is_lang(a, La::PHANTOM) => false,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                self.all_fields(t).iter().any(|x| self.has_opaque(x.2, depth + 1))
            }
            _ => false,
        }
    }
    /// Fails if an opaque type of this crate is made of itself.
    #[cold]
    pub fn endless(&self) {
        /// What is walked through now.
        #[derive(Default)]
        struct On {
            opaques: Vec<ATyId>,
            blocks: Vec<CloId>,
        }
        /// The same for what a value of type `t` consists of.
        fn inside(g: &G, t: Ty, depth: u32, on: &mut On, done: &mut Vec<bool>) {
            if t == Ty::NONE || t == t::UNIT || mods(t) != 0 || depth > 60 {
                return;
            }
            match g.tys[t] {
                Tk::Tuple(a) => {
                    for part in g.list(a) {
                        inside(g, *part, depth + 1, on, done);
                    }
                }
                Tk::Closure(c, _) => {
                    let c = &g.clos[c];
                    for part in g.list(c.caps.peek()) {
                        inside(g, *part, depth + 1, on, done);
                    }
                }
                Tk::Array(e, _) => inside(g, e, depth + 1, on, done),
                Tk::App(a, ..) if g.is_lang(a, La::PHANTOM) => {}
                Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                    for x in g.all_fields(t) {
                        inside(g, x.2, depth + 1, on, done);
                    }
                }
                Tk::Proj(it, _) if g.opaque(it) => walk(g, t, on, done),
                _ => {}
            }
        }
        fn walk(g: &G, t: Ty, on: &mut On, done: &mut Vec<bool>) {
            let list = |a: List, on: &mut On, done: &mut Vec<bool>| {
                for part in g.list(a) {
                    walk(g, *part, on, done);
                }
            };
            if t == Ty::NONE {
                return;
            }
            match g.kind(t) {
                Tk::Tuple(a) | Tk::App(_, a) => list(a, on, done),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Dyn(_, e, _) => {
                    walk(g, e, on, done)
                }
                // A future may hold itself behind a pointer.
                Tk::Closure(c, _) if g.clos[c].kind.peek().is_block() => {
                    // It may be told among the arguments of an opaque type that it holds, which has nothing of it.
                    if !on.blocks.contains(&c) {
                        on.blocks.push(c);
                        inside(g, t, 0, on, done);
                        on.blocks.pop();
                    }
                }
                Tk::Closure(c, _) => {
                    let c = &g.clos[c];
                    list(c.caps.peek(), on, done);
                }
                Tk::Proj(it, a) => {
                    walk(g, a, on, done);
                    let x = &g.atys[it];
                    if !x.of.peek().is_opaque() || it < g.base.atys || done[it.behind(g.base.atys) as usize] {
                        return;
                    }
                    if on.opaques.contains(&it) {
                        fail(
                            x.tok,
                            if x.hid.get().is_some_and(|t| g.coro(t).is_some()) {
                                "recursion in an async fn requires boxing"
                            } else {
                                "cannot resolve opaque type"
                            },
                        );
                    }
                    on.opaques.push(it);
                    if let Some(t) = x.hid.get() {
                        walk(g, t, on, done);
                    }
                    on.opaques.pop();
                    done[it.behind(g.base.atys) as usize] = true;
                }
                _ => {}
            }
        }
        let mut done = vec![false; self.own_atys().len()];
        for it in self.own_atys() {
            if self.opaque(it) {
                walk(self, self.intern(Tk::Proj(it, self.intern_tuple(&[]))), &mut On::default(), &mut done);
            }
        }
    }
    /// Is `sup` a supertrait of `tr`, or one of a supertrait?
    pub fn has_super(&self, tr: TraitId, sup: TraitId, depth: u32) -> bool {
        let t = &self.traits[tr];
        depth < 16
            && self
                .bounds
                .slice(t.b0, t.ns as usize)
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
            .slice(t.b0, t.ns as usize)
            .iter()
            .any(|b| self.hasj(b.args) || self.supers_name(b.tr, depth + 1))
    }
    #[cold]
    #[inline(never)]
    pub fn no_proj(&self, it: ATyId, args: Ty) -> Ty {
        // The bounds of an `impl Trait` that a closure returns are not known here: it stays as it is until the thread
        // may know the type itself.
        if !shown() && self.hasc(args) {
            return self.intern(Tk::Proj(it, args));
        }
        // Nor can anything be said of an associated type whose impl is yet to be read, see `try_proj`.
        if self.ready.peek() == 1 && self.hasj(args) {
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
    pub fn own_split(&self, it: ATyId, a: Ty) -> (Ty, Ty) {
        if self.atys[it].np == 0 {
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
            d::FN => i - t.f0.bits(),
            d::CONST => i - t.c0.bits() + t.nf,
            _ => i - t.t0.bits() + t.nf + t.nc,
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
        if t.is_local() || !self.hasc(t) {
            return false;
        }
        let list = |a: List| self.list(a).iter().any(|t| self.unread(*t));
        match self.kind(t) {
            Tk::Closure(c, a) => {
                let (kind, real) = (self.clos[c].kind.peek(), self.clos[c].real.peek());
                // One of a block has at least the field with its state, once it is written.
                kind == CloKind::Unread || kind.is_block() && real.is_empty() || self.unread(a)
            }
            Tk::App(_, a) | Tk::Tuple(a) => list(a),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Proj(_, e) => {
                self.unread(e)
            }
            _ => false,
        }
    }
    /// The trait that a coroutine of such a kind has of itself.
    pub fn flow_tr(kind: CloKind) -> La {
        match kind {
            CloKind::Async => La::FUTURE,
            CloKind::Gen => La::ITERATOR,
            CloKind::AsyncGen => La::AITER,
            _ => La::COROUTINE,
        }
    }
    /// `args` of trait `tr`, if its type is a coroutine that has the trait of itself.
    #[inline]
    pub fn flows(&self, tr: TraitId, args: Ty) -> Option<(CloId, Ty)> {
        if self.traits[tr].lang.is_none() {
            None
        } else {
            self.flows1(tr, args)
        }
    }
    fn flows1(&self, tr: TraitId, args: Ty) -> Option<(CloId, Ty)> {
        let l = self.traits[tr].lang.get()?;
        if !matches!(l, La::FUTURE | La::ITERATOR | La::FUSED | La::COROUTINE | La::AITER) {
            return None;
        }
        let (me, arg) = if l == La::COROUTINE {
            self.pair(args)
        } else {
            (args, Ty::NONE)
        };
        let (c, a) = self.coro(me)?;
        let x = &self.clos[c];
        let of = Self::flow_tr(x.kind.peek());
        (of == l && (arg == Ty::NONE || self.subst(self.pair(x.params.peek()).1, self.tuple_of(a)) == arg)
            || of == La::ITERATOR && l == La::FUSED)
            .then_some((c, a))
    }
    /// The associated type `it` of trait `tr` for one of `kind` with `Clo::ret`.
    pub fn flow_ty(&self, kind: CloKind, ret: Ty, tr: TraitId, it: ATyId) -> Ty {
        if !kind.is_coroutine() {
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
            && !t.is_local()
            && self.hasj(t)
            && matches!(self.itself(t), Some(Tk::Proj(it, _)) if self.atys[it].rlx)
    }
}

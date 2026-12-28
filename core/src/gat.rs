//! Associated types with parameters of their own. Lifetimes are none: `type Item<'a>` is like any other. With types or
//! constants the arguments of the `Tk::Proj` are a pair: those of the trait, and a tuple of the type's own
//! (`G::own_split`). Its parameters come behind those of the trait or impl.
use super::*;
use crate::wording::wrong_count;

impl Fx<'_> {
    /// The arguments `<..>` at the cursor of associated type `it`, whose trait has the arguments `a`: those of
    /// `Tk::Proj`.
    #[inline]
    pub(super) fn own_args(&mut self, it: ATyId, a: Ty, tk: u32) -> Ty {
        let turbo = self.t() == k::PATH && self.at_lt(1);
        // Said for this one, also if it has no list: else the next that has one would be taken for it, in another body.
        let marking = self.slo.own_args;
        self.slo.own_args = false;
        let x = &self.g.atys[it];
        if x.np == 0 && !self.at_lt(0) && !turbo {
            // In the path of a value, `T::Item::new()` or `T::Item { .. }`, they are found out.
            if matches!(self.g.tok(x.tok - 1), k::GT | k::SHR)
                && !(self.inbody && matches!(self.t().kind(), k::PATH | k::LC | k::LP))
            {
                fail(tk, format!("missing generics for associated type `{}`", self.g.name(x.name)));
            }
            if (x.sized || x.nw != 0) && self.inbody {
                self.own_where(it, a, tk);
            }
            return a;
        }
        self.own_args1(it, a, tk, turbo, marking)
    }
    #[cold]
    #[inline(never)]
    fn own_args1(&mut self, it: ATyId, a: Ty, tk: u32, turbo: bool, marking: bool) -> Ty {
        let g = self.g;
        let x = g.atys[it].clone();
        if turbo {
            self.p += 1;
        }
        let old = self.binds.len();
        let at = self.p;
        // Of `T::Item<'a>` only what is in its own list has slots.
        self.marking |= marking;
        let mut l = if self.at_lt(0) {
            self.argof = Def::NONE;
            let saying = self.trees.hush();
            self.trees.on = saying.on || saying.wanted;
            let l = self.targ_list();
            self.trees.go_on(saying);
            if !turbo && self.t() != k::PATH && g.own(tk) {
                self.own_lifetimes(&x, at, tk);
            }
            l
        } else {
            vec![]
        };
        if self.binds.len() != old {
            fail(tk, "associated item constraints are not allowed here");
        }
        // `T::Item::new()`: they are found out, as those of `Vec::new()`.
        if l.is_empty() && !turbo && self.inbody && self.t() == k::PATH {
            l = (0..x.np).map(|_| self.newvar(false)).collect();
        }
        if l.len() as u32 != x.np {
            wrong_count(tk, "associated type", g.name(x.name), "generic", (x.np, x.np), l.len() as u32).raise();
        }
        if x.np == 0 {
            if self.inbody {
                self.own_where(it, a, tk);
            }
            return a;
        }
        self.fit(x.gt, g.traits[x.of.peek().expect_trait()].module, &mut l, tk);
        self.own_sized(&x, &l, tk, at);
        let own = self.tuple(&l);
        let r = self.tuple(&[a, own]);
        if self.inbody {
            self.own_where(it, r, tk);
        } else if x.nw != 0 && !r.is_local() && !g.hasp(r) && g.own(tk) && !self.binds_life(at) {
            g.gats.lock().unwrap().push((it, r, tk));
        }
        r
    }
    /// Are there as many lifetimes in the list at `given` as associated type `x` has? None of them can be left out.
    fn own_lifetimes(&self, x: &AType, given: u32, tk: u32) {
        let g = self.g;
        // They come before all others.
        let count = |open: u32| {
            let (mut n, mut q) = (0, open + 1);
            while g.tok(q).kind() == k::LIFE {
                n += 1;
                // Over its bounds.
                while !matches!(g.tok(q), k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ | k::EOF) {
                    q += 1;
                }
                q += 1;
            }
            n
        };
        let has_list = matches!(g.tok(x.tok - 1), k::GT | k::SHR);
        let takes = if has_list {
            count(crate::spans::open_angle(g, x.tok - 1))
        } else {
            0
        };
        let is = count(given);
        if is != takes {
            wrong_count(tk, "associated type", g.name(x.name), "lifetime", (takes, takes), is).raise();
        }
    }
    /// Rejects arguments `l` of associated type `x` that have no size and need one.
    fn own_sized(&mut self, x: &AType, l: &[Ty], tk: u32, at: u32) {
        let bad = |t: &Ty| {
            let t = self.sh(*t);
            !t.is_local() && self.g.no_size(t) || self.inbody && self.may_open(t) && !self.env_asks_size(t)
        };
        if let Some(i) = l.iter().position(bad) {
            if self.own_open(x) >> i & 1 == 0 && !self.binds_life(at) {
                self.no_size_here(l[i], tk);
            }
        }
    }
    /// Is a lifetime in the arguments from `at` on one of a `for<..>` before them? rustc does not look at the bounds
    /// then.
    #[cold]
    fn binds_life(&self, at: u32) -> bool {
        let g = self.g;
        let l: Vec<u32> = (at..self.p)
            .map(|q| g.tok(q))
            .filter(|t| t.kind() == k::LIFE && t.payload() != s::STATIC)
            .collect();
        let mut q = at;
        while !l.is_empty() && q > 1 && !matches!(g.tok(q).kind(), k::SEMI | k::LC) {
            q -= 1;
            if g.tok(q) == kw(s::FOR)
                && g.tok(q + 1) == k::LT
                && (q + 2..g.skip_angles(q + 1)).any(|q| l.contains(&g.tok(q)))
            {
                return true;
            }
        }
        l.contains(&(s::UNDERSCORE << 6 | k::LIFE))
    }
    /// Which of its own parameters of an associated type `x` may have no size. An `impl Trait` in the result of a fn of
    /// a trait has those of the fn, where they are checked.
    #[cold]
    pub(super) fn own_open(&self, x: &AType) -> u64 {
        if x.gt == 0 {
            u64::MAX
        } else {
            self.open_own(
                x.gt,
                self.g.bounds.slice(x.w0 as usize, x.nw as usize),
                self.g.traits[x.of.peek().expect_trait()].np,
            )
        }
    }
    /// The same for those in the list at `gt`, of which the bounds `l` tell more; `n` parameters are around them.
    #[cold]
    fn open_own(&self, gt: u32, l: &[Bound], n: u32) -> u64 {
        let mut r = self.open_params(&mut vec![], gt, self.g.find_where(self.g.skip_angles(gt & !GC)));
        for i in 0..64 {
            if r >> i & 1 != 0 && self.g.asks_size(Ty::param(n + i), l) {
                r &= !(1 << i);
            }
        }
        r
    }
    /// Requires what the `where` of associated type `it` says; `a`: as in `Tk::Proj`.
    #[cold]
    #[inline(never)]
    pub fn own_where(&mut self, it: ATyId, a: Ty, tk: u32) {
        let g = self.g;
        let x = g.atys[it].clone();
        let gv = self.gat_args(it, a);
        for b in g.bounds.slice(x.w0 as usize, x.nw as usize) {
            let args = self.inst(b.args, gv);
            self.oblige(b.tr, args, Written::at(tk));
        }
        if x.sized {
            let t = self.inst(t::PARAM0, gv);
            let t = self.sh(t);
            if self.lacking(t) || self.may_open(t) && !self.env_asks_size(t) {
                self.no_size(t, tk);
            }
        }
    }
    /// The same for all associated types with parameters in `t`, as it is written: when they are known nothing tells of
    /// them any more. What is behind a `for<..>` is not looked at.
    pub fn wf_own(&mut self, t: Ty, tk: u32) {
        let g = self.g;
        if t == Ty::NONE || t.is_local() || !g.hasj(t) {
            return;
        }
        let mut t = t;
        while mods(t) != 0 {
            t = g.deref(t).1;
        }
        match g.tys[t] {
            Tk::App(_, s) | Tk::Tuple(s) => {
                for part in g.list(s) {
                    self.wf_own(*part, tk);
                }
            }
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.wf_own(e, tk),
            Tk::Proj(it, a) => {
                self.wf_own(a, tk);
                let x = &g.atys[it];
                if x.asks_of_own() && !g.opaque(it) {
                    let a = self.nz(a);
                    self.own_where(it, a, tk);
                }
            }
            _ => {}
        }
    }
    /// The arguments of the trait and the type's own.
    pub(super) fn own_split(&self, it: ATyId, a: Ty) -> (Ty, Option<Ty>) {
        if self.g.atys[it].np == 0 {
            (a, None)
        } else {
            let (a, o) = self.pair(a);
            (a, Some(o))
        }
    }
    /// All of them as a list for `inst`.
    #[cold]
    pub(super) fn gat_args(&mut self, it: ATyId, a: Ty) -> u32 {
        let (a, o) = self.own_split(it, a);
        let mut l = if self.g.opaque(it) {
            if a == t::UNIT {
                vec![]
            } else {
                self.elems(a)
            }
        } else if self.g.traits[self.g.trait_of(it)].np == 1 {
            vec![a]
        } else {
            self.elems(a)
        };
        if let Some(o) = o {
            l.extend(self.elems(o));
        }
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        gv
    }
    /// The first `np` of the list at `gv`, then the type's own arguments.
    #[cold]
    pub(super) fn with_own(&mut self, gv: u32, np: u32, own: Ty) -> u32 {
        let mut l = self.ltl[gv as usize..(gv + np) as usize].to_vec();
        l.extend(self.elems(own));
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        gv
    }
    /// `Item<..> =` or `Item<..>:` at the cursor, a constraint on an associated type with parameters: where the `=` or
    /// `:` is. Its arguments, a tuple, or `()` without any.
    #[cold]
    pub(super) fn bind_args(&mut self) -> Ty {
        let n = self.binds.len();
        let l = self.targ_list();
        if self.binds.len() != n {
            self.err("associated item constraints are not allowed here");
        }
        if l.is_empty() {
            t::UNIT
        } else {
            self.tuple(&l)
        }
    }
    /// The arguments `a` of the trait and those that `bind_args` read, for item `it`.
    #[inline]
    pub(super) fn bind_own(&mut self, it: ATyId, a: Ty, own: Ty, tk: u32) -> Ty {
        let np = self.g.atys[it].np;
        if np == 0 && own == t::UNIT {
            return a;
        }
        let mut l = if own == t::UNIT { vec![] } else { self.elems(own) };
        if l.len() as u32 != np {
            let name = self.g.name(self.g.atys[it].name);
            wrong_count(tk, "associated type", name, "generic", (np, np), l.len() as u32).raise();
        }
        let x = self.g.atys[it].clone();
        self.fit(x.gt, self.g.traits[x.of.peek().expect_trait()].module, &mut l, tk);
        self.own_sized(&x, &l, tk, self.p);
        let own = self.tuple(&l);
        self.tuple(&[a, own])
    }
    pub(super) fn gat_bind(&self) -> Option<u32> {
        if self.t().kind() != k::IDENT || !(self.at_lt(1) || self.peek(1) == k::PATH && self.at_lt(2)) {
            return None;
        }
        let (mut q, mut d) = (self.p + 1 + (self.peek(1) == k::PATH) as u32, 0);
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                // `Item<'a>=`
                k::GE if d == 1 => return Some(q),
                k::SHREQ if d == 2 => return Some(q),
                k::GE | k::SHREQ | k::EOF | k::SEMI => return None,
                _ => {}
            }
            q += 1;
            // Below 0: the end of the list around it.
            if d <= 0 {
                return (d == 0 && matches!(self.g.tok(q), k::EQ | k::COLON)).then_some(q);
            }
        }
    }
    /// `const` or `[const]` before a trait. That a bound without it is not enough in a constant shows only when that is
    /// evaluated.
    #[inline]
    pub(super) fn const_mark(&mut self) -> bool {
        (self.t().kind() == k::LB || self.t() == kw(s::CONST)) && self.const_mark1()
    }
    #[cold]
    fn const_mark1(&mut self) -> bool {
        self.g.needs(self.p, crate::mac::CONSTT);
        if self.eat(kw(s::CONST)) {
            return true;
        }
        self.p += 1;
        self.want(kw(s::CONST), "`const`");
        self.want(k::RB, "`]`");
        true
    }
    /// Has `trait_ref` read `Item = Type` or `Item: Bounds`?
    #[inline]
    pub fn constrained(&self) -> bool {
        !self.binds.is_empty()
    }
    /// Goes over the bounds at the cursor, in a list of arguments of a trait: `Item: A + B<C>`.
    #[cold]
    pub(super) fn skip_bounds(&mut self) {
        let mut d = 0;
        loop {
            let t = self.t();
            match t.kind() {
                k::COMMA | k::GT | k::GE if d == 0 => return,
                // The first half may end a list in them.
                k::SHR | k::SHREQ if d < 2 => {
                    self.half = d == 1;
                    return;
                }
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::LP | k::LB | k::LC => self.p += t.payload(),
                k::EOF | k::SEMI => self.err("expected `,` or `>`"),
                _ => {}
            }
            self.p += 1;
        }
    }
    /// The bounds at `at` on associated type `it` of the trait arguments `a`.
    #[cold]
    pub(super) fn item_bounds(&mut self, it: ATyId, a: Ty, at: u32, out: &mut Vec<Bound>) {
        let save = (self.p, self.half, self.halfo, self.eqp);
        (self.p, self.half, self.halfo) = (at, false, false);
        let me = self.proj(it, a, at);
        self.bound_list(me, out);
        if let Some(q) = (at..self.p).find(|q| self.g.tok(*q) == odd::QUEST) {
            fail(q, "this relaxed bound is not permitted here");
        }
        if !matches!(self.t(), k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ) {
            self.err("expected `,` or `>`");
        }
        (self.p, self.half, self.halfo, self.eqp) = save;
    }
    /// Has the associated type of an impl, whose parameters or `=` are at the cursor, as many lifetimes as `it` in the
    /// trait?
    pub fn same_lifetimes(&self, it: ATyId) {
        let (g, tok) = (self.g, self.g.atys[it].tok);
        let list =
            tok != 0 && (matches!(g.tok(tok - 1).kind(), k::GT | k::SHR) || matches!(g.tok(tok), k::GE | k::SHREQ));
        if list || self.t() == k::LT {
            self.same_lifetimes1(tok, list);
        }
    }
    #[cold]
    fn same_lifetimes1(&self, tok: u32, list: bool) {
        let g = self.g;
        // Each that begins an entry of the list at `q`.
        let count = |q: u32| {
            (q + 1..g.skip_angles(q))
                .filter(|p| g.tok(*p).kind() == k::LIFE && matches!(g.tok(*p - 1).kind(), k::LT | k::COMMA | k::RB))
                .count()
        };
        let theirs = if list {
            count((0..tok).rev().find(|q| g.tok(*q - 1) == kw(s::TYPE)).unwrap() + 1)
        } else {
            0
        };
        let own = self.t() == k::LT;
        if theirs == if own { count(self.p) } else { 0 } {
            return;
        }
        fail(
            if own { self.p } else { self.p - 1 },
            format!(
                "lifetime parameters or bounds on associated type `{}` do not match the trait declaration",
                g.name(g.tok(self.p - 1).payload())
            ),
        );
    }
    /// Reads the parameters and bounds of associated type `a` of trait `i`, whose parameters are in scope.
    #[cold]
    pub fn gat_decl(&mut self, i: TraitId, a: ATyId) {
        let g = self.g;
        let (t, x) = (g.traits[i], g.atys[a].clone());
        self.enter_trait(i, &t);
        let (n, m) = self.generics(t.gt, x.gt, true);
        self.gat = x.gt;
        let args = self.identity(i);
        let args = if m == n {
            args
        } else {
            let l: Vec<Ty> = (n..m).map(|i| Ty::param(i)).collect();
            let own = g.intern_tuple(&l);
            g.intern_tuple(&[args, own])
        };
        let mut w = vec![];
        if x.gt != 0 {
            self.param_bounds(x.gt, &mut w, false);
        }
        let mut l = vec![];
        self.p = x.tok;
        let me = g.intern(Tk::Proj(a, args));
        self.relaxes = false;
        if self.eat(k::COLON) {
            self.bound_list(me, &mut l);
        }
        let rlx = self.relaxes;
        self.sized = false;
        self.where_bounds(&mut w);
        if matches!(self.t(), k::EQ | k::GE | k::SHREQ) {
            self.default_type(a);
            self.where_bounds(&mut w);
        }
        if self.t() != k::SEMI {
            fail(self.p, "expected `;`");
        }
        let x = g.atys.at(a);
        (x.b0, x.nb, x.rlx, x.sized) = (g.bounds.extend(&l), l.len() as u32, rlx, self.sized);
        (x.w0, x.nw) = (g.bounds.extend(&w), w.len() as u32);
    }
    /// Reads the type behind the `=` at the cursor, which impls that say nothing about item `a` have, in terms of the
    /// parameters of its trait and then its own.
    #[cold]
    fn default_type(&mut self, a: ATyId) {
        self.g.gate(self.p, "associated_type_defaults");
        self.p += 1;
        let t = self.ty_unsized();
        self.g.atys[a].hid.set(Some(t));
    }
    /// With the cursor behind the name of an associated type in impl `im`: reads its parameters and goes to the type.
    /// The bounds are kept for `check_impl`.
    #[cold]
    pub fn gat_value(&mut self, im: &Impl, id: TImplId, it: ATyId) {
        let g = self.g;
        let at = self.p;
        let mut gt = 0;
        if self.at_lt(0) {
            let mut c = 0;
            let (n, end) = g.generics(at, |_, q| {
                if g.tok(q - 1) == kw(s::CONST) {
                    c = GC;
                }
            });
            if n != 0 {
                gt = at | c;
            }
            self.p = end;
        }
        let x = g.atys[it].clone();
        let (n, m) = if gt | x.np != 0 {
            self.generics(im.gt, gt, false)
        } else {
            (0, 0)
        };
        if m - n != x.np {
            fail(
                at - 1,
                format!(
                    "type `{}` has {} generic parameters but its trait declaration has {}",
                    g.name(x.name),
                    m - n,
                    x.np
                ),
            );
        }
        if (gt | x.gt) & GC != 0
            && self.cpars(gt, self.module) != self.cpars(x.gt, g.traits[x.of.peek().expect_trait()].module)
        {
            fail(at - 1, format!("type `{}` has an incompatible generic parameter for its trait", g.name(x.name)));
        }
        self.gat = gt;
        let mut l = vec![];
        self.szd = 0;
        self.where_bounds(&mut l);
        // `type A<T>= ..`: the lexer has read `>=`.
        if matches!(self.t(), k::GE | k::SHREQ) && g.ends_in_eq(at, self.p) {
            self.p += 1;
        } else {
            self.want(k::EQ, "`=`");
        }
        let p = self.p;
        if gt != 0 {
            self.param_bounds(gt, &mut l, false);
        }
        self.p = p;
        let _ = self.ty_unsized();
        self.where_bounds(&mut l);
        if self.t() != k::SEMI {
            fail(self.p, "expected `;`");
        }
        self.p = p;
        for i in 0..64 {
            if self.szd >> i & 1 != 0 {
                l.push(Bound { tr: g.lang_tr(La::TSIZED).into(), args: Ty::param(i) });
            }
        }
        let open = if gt == 0 {
            0
        } else {
            self.open_own(gt, &l, g.timpls[id].np)
        };
        if !l.is_empty() || open != 0 {
            g.wheres.lock().unwrap().push((id, it, l, open));
        }
    }
    /// For `check_impl`: brings into scope what the trait says of the parameters of its associated type `it`, and
    /// returns the arguments of that type in the impl.
    #[cold]
    pub fn gat_impl(&mut self, id: TImplId, im: &TImpl, it: ATyId) -> Vec<Ty> {
        let g = self.g;
        let x = g.atys[it].clone();
        let mut l = g.trargs(im.tr, &im.args).to_vec();
        l.extend((0..x.np).map(|i| Ty::param(im.np + i)));
        let w: Vec<Bound> = g
            .bounds
            .slice(x.w0 as usize, x.nw as usize)
            .iter()
            .map(|b| Bound { tr: b.tr, args: g.subst(b.args, &l) })
            .collect();
        let own: Vec<Bound> = g
            .wheres
            .lock()
            .unwrap()
            .iter()
            .filter(|w| (w.0, w.1) == (id, it))
            .flat_map(|w| w.2.clone())
            .collect();
        let sized = g.lang_tr(La::TSIZED);
        // What the trait says must follow from what the item of the impl says itself and its parameters.
        let (e, s) = (self.env.len(), self.seenp.len());
        self.assume_all(&own);
        for b in &w {
            self.oblige(b.tr, b.args, Written::at(im.tok));
        }
        if x.gt != 0 {
            let (theirs, mine) = (
                self.own_open(&x),
                g.wheres
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|w| (w.0, w.1) == (id, it))
                    .fold(0, |r, w| r | w.3),
            );
            for i in 0..x.np.min(64) {
                let t = Ty::param(im.np + i);
                match (theirs >> i & 1, mine >> i & 1) {
                    (0, 1) => self.no_size(t, im.tok),
                    (1, 0) => fail(
                        im.tok,
                        format!("impl has stricter requirements than trait: `{}` must have a size", g.tyname(t)),
                    ),
                    _ => {}
                }
            }
        }
        self.cut_env(e);
        self.seenp.truncate(s);
        // What `Self` ends in, if that may have no size.
        let tail = |mut t: Ty| {
            while mods(t) == 0 && g.tail_type(t) != t::UNIT {
                t = g.tail_type(t);
            }
            t
        };
        let me = tail(l[0]);
        let open = |t: Ty| {
            t.param_number() < 64
                && im.rlx >> t.param_number() & 1 != 0
                && !g.asks_size(t, g.bounds.slice(im.b0 as usize, im.nb as usize))
        };
        if x.sized && (g.no_size(me) || open(me) && !g.asks_size(me, &own) && !g.asks_size(l[0], &own)) {
            self.no_size(l[0], im.tok);
        }
        self.assume_all(&w);
        for b in own {
            if b.tr != sized {
                self.prove(b.tr, b.args, Written::at(im.tok));
            } else if !(x.sized && b.args == l[0]) && open(tail(b.args)) && !g.asks_size(b.args, &w) {
                fail(
                    im.tok,
                    format!("impl has stricter requirements than trait: `{}` must have a size", g.tyname(b.args)),
                );
            }
        }
        l
    }
}
/// A type with a lifetime that methods only give away as `Self::Item<'l>` of a `&'l self` must have `where Self: 'a`,
/// as rustc asks; see `check_gat_where_clauses` there. What is not plain from the text is accepted.
#[cold]
pub fn lent_by_self(g: &G, i: TraitId) {
    let t = &g.traits[i];
    // One bound of the trait on a lifetime may give it already.
    let mut q = t.tok;
    while !matches!(g.tok(q).kind(), k::LC | k::EOF) {
        if g.tok(q).kind() == k::LIFE {
            return;
        }
        q += if g.tok(q).kind() == k::LP {
            g.tok(q).payload()
        } else {
            0
        } + 1;
    }
    let (from, to) = (q + 1, q + g.tok(q).payload());
    for a in g.atys.slice(t.t0, t.nt as usize) {
        if a.tok <= from || a.tok >= to || g.tok(a.tok - 1) != k::GT {
            continue;
        }
        let mut q = a.tok - 1;
        while g.tok(q) != k::LT {
            q -= 1;
            if q <= from {
                return;
            }
        }
        let at = q - 1;
        if g.tok(at) != tok(k::IDENT, a.name) {
            continue;
        }
        // The lifetimes come first. With any other on them this is not plain.
        let mut n = 0;
        while g.tok(q + 1).kind() == k::LIFE && matches!(g.tok(q + 2), k::COMMA | k::GT) {
            n += 1;
            q += 2;
        }
        if g.tok(q) != k::GT && g.tok(q + 1) != k::GT {
            continue;
        }
        let end = (a.tok..to).find(|q| g.tok(*q) == k::SEMI).unwrap_or(to);
        if (a.tok..end).any(|q| g.tok(q).kind() == k::LIFE) {
            continue;
        }
        if (0..n).any(|x| lent(g, from, to, at, end, x) == Some(true)) {
            fail(
                at,
                format!(
                    "missing required bound on `{0}`: `where Self: 'a`, as all methods that return it borrow \
                    `self` for as long",
                    g.name(a.name)
                ),
            );
        }
    }
}
/// Do all fns in `q..to` that name the type declared at `at..end` have a `&'l self`, with `'l` as its lifetime number
/// `n`? `None` if that is not known.
#[cold]
fn lent(g: &G, mut q: u32, to: u32, at: u32, end: u32, n: u32) -> Option<bool> {
    let name = g.tok(at);
    let mut all = false;
    while q < to {
        if q == at {
            q = end;
            continue;
        }
        let t = g.tok(q);
        // What is made by a macro, left out or named elsewhere is not looked at.
        if t == k::BANG
            || t == name && g.tok(q - 1) == k::PATH
            || t == k::HASH && g.tok(q + 2).kind() == k::IDENT && g.name(g.tok(q + 2).payload()).starts_with("cfg")
        {
            return None;
        }
        if t.kind() == k::NTO {
            return None;
        }
        if t != kw(s::FN) || g.tok(q + 1).kind() != k::IDENT {
            q += if matches!(t.kind(), k::LP | k::LB | k::LC) {
                t.payload()
            } else {
                0
            } + 1;
            continue;
        }
        if g.tok(q - 1) == kw(s::ASYNC) || g.tok(q - 2) == kw(s::ASYNC) {
            return None;
        }
        let mut p = q + 2;
        if g.tok(p) == k::LT {
            p = g.skip_angles(p);
        }
        if g.tok(p).kind() != k::LP {
            return None;
        }
        let ret = p + g.tok(p).payload() + 1;
        let mut e = ret;
        while !matches!(g.tok(e).kind(), k::SEMI | k::LC) && g.tok(e) != kw(s::WHERE) {
            e += if matches!(g.tok(e).kind(), k::LP | k::LB) {
                g.tok(e).payload()
            } else {
                0
            } + 1;
            if e >= to {
                return None;
            }
        }
        // `&self`, `&'l self`, `&mut self`, `&'l mut self`.
        let mut r = p + 1;
        let mut me = None;
        if g.tok(r) == k::AND {
            r += 1;
            let l = if g.tok(r).kind() == k::LIFE {
                r += 1;
                g.tok(r - 1).payload()
            } else {
                s::UNDERSCORE
            };
            if g.tok(r) == kw(s::MUT) {
                r += 1;
            }
            if g.tok(r) == kw(s::SELF) && matches!(g.tok(r + 1).kind(), k::COMMA | k::RP) && l != s::STATIC {
                me = Some(l);
            }
        }
        let (mut named, mut by_self) = (false, false);
        for q in p..e {
            let t = g.tok(q);
            if t.kind() == k::NTO || t == kw(s::IMPL) || t == kw(s::FOR) || t == kw(s::DYN) {
                return None;
            }
            if t != name || g.tok(q - 1) != k::PATH {
                continue;
            }
            if g.tok(q - 2) != kw(s::SELFTY) || g.tok(q + 1) != k::LT {
                return None;
            }
            named = true;
            let l = q + 2 + 2 * n;
            if (0..n).any(|i| g.tok(q + 2 + 2 * i).kind() != k::LIFE) || g.tok(l).kind() != k::LIFE {
                return None;
            }
            let l = g.tok(l).payload();
            // An elided one is that of `self` only in the result.
            by_self |= me.is_some_and(|m| if l == s::UNDERSCORE { q >= ret } else { m == l });
        }
        if named {
            if !by_self {
                return Some(false);
            }
            all = true;
        }
        q = e;
    }
    Some(all)
}

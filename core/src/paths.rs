//! Paths to items, their generic arguments, and constants and statics as values.
use super::*;

impl<'g> Fx<'g> {
    /// Definition to look names up in for type `t`; applied types also set `pty`.
    fn tdef(&mut self, t: Ty) -> Def {
        if mods(t) == 0 && !t.is_local() {
            if let Some(Tk::App(a, ..)) = self.g.itself(t) {
                self.pty = t;
                return self.g.adts[a].ty.def();
            }
        }
        t.def()
    }
    /// The same for a type that may be open; none if it has no definition.
    pub(super) fn nominal(&mut self, t: Ty) -> Option<Def> {
        if !t.is_local()
            && mods(t) == 0
            && (t.is_prim() || matches!(self.g.itself(t), Some(Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))))
        {
            return Some(self.tdef(t));
        }
        let t = self.sh(t);
        let a = self.adt_of(t)?;
        self.pty = t;
        Some(self.g.adts[a].ty.def())
    }
    /// Which `sym` in `cur` has the arguments that follow, if some may be constants, whose types it tells.
    fn arg_owner(&self, cur: Def, sym: u32) -> Def {
        let g = self.g;
        if !(self.p + 1..g.skip_angles(self.p)).any(|q| matches!(g.tok(q).kind(), k::LC | k::NTO)) {
            return Def::NONE;
        }
        if dk(cur) == d::TYPE {
            return g.names.get(Owner::of_type(cur.ty()), sym).val;
        }
        if dk(cur) != d::MOD {
            return Def::NONE;
        }
        match g.member(cur, sym, 0, self.module) {
            x if matches!(dk(x), d::TYPE | d::TRAIT | d::ALIAS) => x,
            _ => g.member(cur, sym, 1, self.module),
        }
    }
    /// What `td` stands for in front of `{`, with the arguments that the path had at its end.
    #[inline]
    pub(super) fn unalias(&mut self, td: Def) -> Def {
        if dk(td) != d::ALIAS {
            return td;
        }
        let l = std::mem::take(&mut self.targs);
        let t = self.applied_alias(AliasId::of(td), l, self.p - 1, true);
        self.nominal(t).unwrap_or(Def::NONE)
    }
    /// `<` type arguments `>` with the cursor at `<`.
    pub(super) fn targ_list(&mut self) -> Vec<Ty> {
        let of = std::mem::take(&mut self.argof);
        let (at, nb) = (self.p, self.binds.len());
        self.open_lt();
        let mut l = vec![];
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            if self.t().kind() == k::LIFE {
                if !l.is_empty() {
                    self.err("type provided when a lifetime was expected");
                }
                self.life();
                if self.marking {
                    let n = self.g.tok(self.p - 1).payload();
                    self.slot(n);
                }
            } else if self.t().kind() == k::IDENT
                && (matches!(self.peek(1), k::EQ | k::COLON) || self.gat_bind().is_some())
            {
                let n = self.ident();
                self.eat(k::PATH);
                let node = self.trees.on.then(|| self.trees.begin());
                let own = if self.at_lt(0) { self.bind_args() } else { t::UNIT };
                self.p += 1;
                self.used = true;
                if self.g.tok(self.p - 1) == k::COLON {
                    if let Some(node) = node {
                        self.trees.is(said::Of::Bind(n));
                        self.trees.end(node);
                    }
                    self.room.binds.push((n, Ty::NONE, own, self.room.p));
                    self.skip_bounds();
                    if !self.eat(k::COMMA) {
                        break;
                    }
                    continue;
                }
                let im = self.impls;
                self.impls &= 3 | opaque::ALI;
                let t = self.ty_unsized();
                self.impls = im | self.impls & opaque::MET;
                if let Some(node) = node {
                    self.trees.is(said::Of::Bind(n));
                    self.trees.end(node);
                }
                self.binds.push((n, t, own, 0));
            } else if self.binds.len() != nb {
                self.err("generic arguments must come before the first constraint")
            } else if self.at_carg() {
                let saying = self.trees.hush();
                let t = self.carg(of, l.len());
                self.trees.go_on(saying);
                self.trees.constant();
                l.push(t);
            } else {
                (self.argat, self.argin) = (self.p, (of, l.len()));
                let t = self.ty_unsized();
                l.push(t);
            }
            if !self.eat(k::COMMA) {
                break;
            }
        }
        self.close_gt();
        // Not that of a list within this one, which may end with it.
        self.ltat = 0;
        if self.g.tok(at + 1).kind() == k::LIFE && self.inbody {
            self.ltat = at;
            crate::life::of_type(self.g, of, at);
        }
        l
    }
    /// Lifetimes were given in the last list: if that is the one of fn `f`, which is called or used here, it must take
    /// them.
    #[cold]
    pub(super) fn lifes_given(&mut self, f: &Func, method: bool) {
        let at = std::mem::take(&mut self.ltat);
        if self.g.skip_angles(at) == self.p {
            crate::life::given(self.g, f, at, method);
        }
    }
    /// The same for `V::<'a>` of an enum.
    #[cold]
    fn variant_lifes(&mut self, v: Def, ty: Ty) {
        let at = std::mem::take(&mut self.ltat);
        if dk(v) == d::VARIANT && self.g.skip_angles(at) == self.p {
            let a = &self.g.adts[self.adt_of(ty).unwrap()];
            crate::life::of_type(self.g, a.ty.def(), at);
        }
    }
    /// Fails if parameter `t` of this fn, which may have no size, is argument `i` of fn `f`, which needs one. `own`:
    /// the parameters of this fn like that, once known.
    #[inline(never)]
    pub(super) fn passes(&self, t: Ty, f: FnId, i: u32, own: &mut Option<u64>) {
        // Provided methods: see `check_unsized`.
        let own = *own.get_or_insert_with(|| {
            if self.cur.is_none() {
                0
            } else {
                self.relaxed_of(self.cur.unwrap().into()) & !(self.g.fns[self.cur.unwrap()].of_trait().is_some() as u64)
            }
        });
        if t.param_number() < 64 && own >> t.param_number() & 1 == 0 || i < 64 && self.relaxed_of(f) >> i & 1 != 0 {
            return;
        }
        if self.env_asks_size(t) {
            return;
        }
        let close = self.p.saturating_sub(1);
        self.no_size(t, sizes::argument_with(self.g, f, i, close).unwrap_or(close));
    }
    /// Rejects `r` as argument `i` of fn `f` if that needs a size and `r` has none.
    #[inline]
    pub(super) fn sized_arg(&self, f: FnId, i: u32, r: Ty, own: &mut Option<u64>) {
        if r.param_number() < 64 || self.g.open_proj(r) {
            self.passes(r, f, i, own);
        }
        if self.g.lacking(r)
            && (i > 63
                || self.relaxed_of(f) >> i & 1 == 0
                || !self.g.no_size(r) && f >= NBF.into() && !self.g.any_pointee(&self.g.fns[f]))
        {
            let close = self.p.saturating_sub(1);
            let at = sizes::argument_with(self.g, f, i, close);
            self.no_size(
                r,
                at.unwrap_or_else(|| crate::spans::argument(self.g, close, Some(self.lang_tr(La::TSIZED).into()))),
            );
        }
    }
    /// The same for all arguments `e` of a fn that is only named.
    pub(crate) fn sized_named(&self, f: FnId, e: Ty) {
        if e.is_local() || e == t::UNIT || !self.inbody {
            return;
        }
        let x = &self.g.fns[f];
        let (skip, mut own) = ((x.of_trait().is_some() && !x.sized) as usize, None);
        for (i, r) in self.g.tuple_of(e).iter().enumerate().skip(skip) {
            self.sized_arg(f, i as u32, *r, &mut own);
        }
    }
    /// Which parameters of fn `f` may stand for types without a size?
    #[cold]
    #[inline(never)]
    pub fn relaxed_of(&self, f: FnId) -> u64 {
        let g = self.g;
        if f < NBF {
            return u64::MAX;
        }
        let fun = &g.fns[f];
        if fun.derived() {
            return if fun.home.is_impl() {
                g.timpls[fun.home.expect_impl()].rlx
            } else if let (true, Some(a)) = (fun.home.is_own(), self.adt_of(fun.self_ty)) {
                // A tuple struct or variant as a fn.
                // What a field ends in has to be a value.
                let tail = g.adts[a].tail.param_number();
                (0..fun.np.min(64) as u32).fold(0, |r, i| r | ((self.relaxed(a, i) && i != tail) as u64) << i)
            } else {
                0
            };
        }
        // These two may not be known yet when it is asked for the first time. The rest is in the text.
        let known = match fun.of_trait() {
            Some(t) => (!fun.sized && !g.self_sized(t)) as u64,
            None if fun.home.is_impl() => g.timpls[fun.home.expect_impl()].rlx,
            None => 0,
        };
        let mut kept = self.rlx_read.take();
        if kept.is_empty() {
            kept.resize(256, (FCLONE, 0, 0));
        }
        let k = &mut kept[f.row() % 256];
        if k.0 != f {
            let (r, szd) = self.relaxed_read(fun);
            *k = (f, r, szd);
        }
        let r = (known | k.1) & !k.2;
        self.rlx_read.set(kept);
        r
    }
    /// What the text of fn `fun` says of its parameters: which are `?Sized`, and which `Sized`. Each argument of a call
    /// may ask, hence `rlx_read`.
    pub(super) fn relaxed_read(&self, fun: &Func) -> (u64, u64) {
        let g = self.g;
        let (mut r, mut l) = (0, vec![]);
        if fun.of_trait().is_some() {
            l.push(s::SELFTY);
        }
        for q in [fun.igt, fun.gt] {
            if q != 0 {
                g.generics(q, |n, _| l.push(n));
            }
        }
        // The head of a trait impl has been read.
        let head = if fun.home.is_impl() { 0 } else { fun.igt & !GC };
        // Parameters that are `Sized` elsewhere, which outdoes `?Sized`.
        let mut szd = 0;
        // What follows the signature, up to the body.
        let wh = if fun.sig != 0 {
            fun.sig + g.tok(fun.sig).payload() + 1
        } else {
            0
        };
        // The `where` of an impl without a trait.
        let iw = if head == 0 {
            0
        } else {
            let mut q = g.skip_angles(head);
            loop {
                match g.tok(q).kind() {
                    k::LC => break 0,
                    k::LT | k::SHL => q = g.skip_angles(q),
                    k::LP | k::LB => q += g.tok(q).payload() + 1,
                    _ if g.tok(q) == kw(s::WHERE) => break q,
                    _ => q += 1,
                }
            }
        };
        let own = fun.of_trait().map_or(0, |t| g.traits[t].tok);
        // `Self` is a parameter as well in `impl<T: ?Sized> Tr for T`.
        let (n, me) = (l.len(), fun.self_ty.param_number());
        let alias = fun.of_trait().is_none() && (me as usize) < n && n < 64;
        if alias {
            l.push(s::SELFTY);
        }
        self.relaxed_in(
            &l,
            &[(head, 0), (iw, u32::MAX), (own, u32::MAX), (fun.gt & !GC, 0), (wh, u32::MAX)],
            &mut r,
            &mut szd,
        );
        if alias {
            szd = szd & !(1 << n) | (szd >> n & 1) << me;
        }
        if fun.anon {
            self.relaxed_impls(fun, n as u32, &mut r, &mut szd);
        }
        (r, szd)
    }
    /// What the bounds in `at` (from, to: 0 for the end of the list in `<>`, `u32::MAX` for a body) say of the
    /// parameters `l`: which are `?Sized`, which `Sized`.
    pub(super) fn relaxed_in(&self, l: &[u32], at: &[(u32, u32)], r: &mut u64, szd: &mut u64) {
        let g = self.g;
        for (mut q, end) in at.iter().copied() {
            if q == 0 {
                continue;
            }
            let (q0, end) = (q, if end == 0 { g.skip_angles(q) } else { end });
            let mut on = None;
            while q < end {
                let t = g.tok(q);
                match t.kind() {
                    k::LC | k::SEMI | k::EOF if end == u32::MAX => break,
                    k::IDENT | k::KW if g.tok(q + 1) == k::COLON => on = l.iter().position(|n| *n == t.payload()),
                    k::COMMA => on = None,
                    k::LT | k::SHL if q > q0 => {
                        q = g.skip_angles(q);
                        continue;
                    }
                    k::LP | k::LB | k::LC => q += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(q) => {
                        if t == odd::QUEST {
                            q = unasked(g, q);
                        }
                        if let Some(i) = on {
                            if i < 64 {
                                *r |= 1 << i;
                            }
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => {
                        if let Some(i) = on {
                            if i < 64 {
                                *szd |= 1 << i;
                            }
                        }
                    }
                    _ => {}
                }
                q += 1;
            }
        }
    }
    /// The arguments of a trait in the head of an impl must have a size, unless the trait says otherwise.
    pub(super) fn sized_head(&self, im: &TImpl) {
        let g = self.g;
        let args = g.trargs(im.tr, &im.args);
        let Some(i) = args.iter().position(|t| g.lacking(*t)) else {
            return;
        };
        let t = &g.traits[im.tr];
        if t.gt | t.tok == 0 {
            return;
        }
        let (mut r, mut szd, mut l) = (0, 0, vec![s::SELFTY]);
        if t.gt != 0 {
            g.generics(t.gt, |n, _| l.push(n));
        }
        self.relaxed_in(&l, &[(t.gt & !GC, 0), (t.tok, u32::MAX)], &mut r, &mut szd);
        let own = g.bounds.slice(im.b0 as usize, im.nb as usize);
        for i in i..args.len() {
            if g.lacking(args[i])
                && !own.iter().any(|b| b.tr == self.lang_tr(La::TSIZED) && b.args == args[i])
                && if i == 0 {
                    g.self_sized(im.tr)
                } else {
                    i > 63 || r & !szd & 1 << i == 0
                }
            {
                self.no_size(args[i], im.tok);
            }
        }
    }
    /// Those that `impl A + ?Sized` in the parameters at `sig` stands for, which are numbered from `i` on.
    fn relaxed_impls(&self, fun: &Func, mut i: u32, r: &mut u64, szd: &mut u64) {
        let (g, sig) = (self.g, fun.sig);
        // In the order in which they became parameters.
        let gt = if fun.gt == 0 { sig } else { fun.gt & !GC };
        for q in (sig + 1..sig + g.tok(sig).payload()).chain(gt..sig) {
            if g.tok(q) != kw(s::IMPL) {
                continue;
            }
            if i > 63 {
                return;
            }
            let mut p = q + 1;
            loop {
                let t = g.tok(p);
                match t.kind() {
                    k::LT | k::SHL => {
                        p = g.skip_angles(p);
                        continue;
                    }
                    k::LP if g.tok(p + 1) != odd::QUEST => p += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(p) => {
                        *r |= 1 << i;
                        if t == odd::QUEST {
                            p = unasked(g, p);
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => *szd |= 1 << i,
                    k::COMMA | k::GT | k::SHR | k::RP | k::RB | k::EQ | k::SEMI | k::EOF => break,
                    _ => {}
                }
                p += 1;
            }
            i += 1;
        }
    }
    pub fn relaxed(&self, a: AdtId, i: u32) -> bool {
        relaxed(self.g, a, i)
    }
    /// `use` in a body, its tree at `q`: a path must not begin with a type parameter, nor be the name of a variable.
    #[cold]
    #[inline(never)]
    pub(super) fn local_use(&mut self, q: u32) {
        let g = self.g;
        if g.edition_of(q) < "2018" || self.of_lib() {
            return;
        }
        let many = g.tok(q).kind() == k::LC;
        let end = if many { q + g.tok(q).payload() } else { q + 1 };
        let mut a = if many { q + 1 } else { q };
        while a < end {
            let t = g.tok(a);
            if t.kind() == k::IDENT {
                let sym = t.payload();
                let var = g.tok(a + 1) != k::PATH && self.var_at(a, sym) != 0;
                if var || self.psc.iter().any(|x| x.0 == sym && x.2 == cgen::NO_CONST) {
                    fail(
                        a,
                        if var {
                            "imports cannot refer to local variables"
                        } else {
                            "imports cannot refer to type parameters"
                        },
                    );
                }
            }
            while a < end && g.tok(a) != k::COMMA {
                a += if g.tok(a).kind() == k::LC {
                    g.tok(a).payload() + 1
                } else {
                    1
                };
            }
            a += 1;
        }
    }
    /// Applies nominal type `ty` (a definition) to arguments.
    pub(super) fn apply(&mut self, tk: u32, ty: Ty, l: &[Ty]) -> Ty {
        let np = if mods(ty) == 0 {
            match self.g.tys[ty] {
                Tk::Struct(a) | Tk::Enum(a) => {
                    let a = &self.g.adts[a];
                    if a.lt != 0 {
                        self.lf |= 1;
                    }
                    a.np
                }
                _ => 0,
            }
        } else {
            0
        };
        let full;
        let l = if l.len() < np as usize {
            let a = self.g.adts[self.adt_of(ty).unwrap()];
            let mut v = l.to_vec();
            self.defaults(a.gt, a.module, None, &mut v);
            full = v;
            &full
        } else {
            l
        };
        if np as usize != l.len() {
            let Some(a) = self.adt_of(ty) else {
                fail(tk + 2, format!("type arguments are not allowed on builtin type `{}`", self.g.tyname(ty)));
            };
            let a = &self.g.adts[a];
            let (kind, name) = (crate::wording::adt_kind(a), self.g.name(a.name));
            let takes = crate::wording::takes(self.g, a.gt);
            crate::wording::wrong_count(tk, kind, name, "generic", takes, l.len() as u32).raise();
        }
        if np == 0 {
            if self.inbody && self.g.adtb.peek() {
                self.wf(ty, tk);
            }
            return ty;
        }
        let a = self.adt_of(ty).unwrap();
        for (i, &x) in l.iter().enumerate() {
            if x >= t::STR
                && self.lacking(x)
                && !self.relaxed(a, i as u32)
                && !self.granted(self.lang_tr(La::TSIZED), x)
            {
                self.no_size_here(x, tk);
            }
        }
        if self.inbody && self.cur.is_some() {
            self.open_args(a, l, tk);
        }
        let (gt, m) = {
            let a = &self.g.adts[a];
            (a.gt, a.module)
        };
        let mut fit;
        let l = if gt & GC != 0 || self.cargs {
            fit = l.to_vec();
            self.fit(gt, m, &mut fit, tk);
            &fit[..]
        } else {
            l
        };
        let r = if l.iter().all(|x| !x.is_local()) {
            self.intern_app(a, l)
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            self.newlt(Lt::App(a, Elems::own(s, np)))
        };
        if self.g.adtb.peek() {
            if self.inbody {
                self.wf_app(a, r, tk);
            } else if self.g.adts[a].nb != 0 {
                self.g.wfs.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        r
    }
    /// In a body: rejects parameters of the fn that may have no size as arguments `l` of the type `a`, if it needs one.
    #[inline]
    fn open_args(&mut self, a: AdtId, l: &[Ty], tk: u32) {
        for (i, &x) in l.iter().enumerate() {
            if x.param_number() >= 64 {
                continue;
            }
            if self.own_rlx.0 != self.cur {
                self.own_rlx = (self.cur, self.relaxed_of(self.cur.unwrap()));
            }
            if self.own_rlx.1 >> x.param_number() & 1 != 0 && !self.relaxed(a, i as u32) && !self.env_asks_size(x) {
                self.no_size(x, tk);
            }
        }
    }
    /// `T::<u8>::f` with `trait T<A, B = A>`, whose parameters are the variables from `gv` on.
    fn path_defaults(&mut self, tr: TraitId, gv: u32, l: &mut Vec<Ty>) {
        let t = self.g.traits[tr];
        if (l.len() as u32) + 1 < t.np {
            let me = self.ltl[gv as usize];
            self.defaults(t.gt, t.module, Some(me), l);
        }
    }
    /// Adds the default values of the type parameters in the list at `gt` that `l` leaves out.
    #[cold]
    #[inline(never)]
    pub(crate) fn defaults(&mut self, gt: u32, module: u32, me: Option<Ty>, l: &mut Vec<Ty>) {
        if me != Some(t::NEVER) {
            return self.defaults1(gt, module, me, l);
        }
        // It stands for the `Self` that a trait object hides, see `dyn_ty`.
        let (at, n) = (self.p - 1, l.len());
        let Err(e) = guard(|| self.defaults1(gt, module, me, l)) else {
            return;
        };
        if e.code().is_none_or(|code| code != "E0277") {
            std::panic::resume_unwind(Box::new(e));
        }
        let (mut i, mut name) = (0, s::SELFTY);
        self.g.generics(gt, |sym, _| {
            if i == n {
                name = sym;
            }
            i += 1;
        });
        fail(at, format!("the type parameter `{}` must be explicitly specified", self.g.name(name)))
    }
    fn defaults1(&mut self, gt: u32, module: u32, me: Option<Ty>, l: &mut Vec<Ty>) {
        let g = self.g;
        let (all, gt) = (gt, gt & !GC);
        let (mut names, mut vals) = (vec![], vec![]);
        let end = g.skip_angles(gt);
        let (mut q, mut head, mut d) = (gt, true, 0);
        while q < end {
            let t = g.tok(q);
            match t.kind() {
                k::HASH if head => {
                    q = g.generic_attrs(q);
                    continue;
                }
                k::LT => d += 1,
                k::GT | k::GE => d -= 1,
                k::SHR | k::SHREQ => d -= 2,
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::COMMA if d == 1 => {
                    head = true;
                    q += 1;
                    continue;
                }
                k::IDENT if head => {
                    names.push((t.payload(), g.tok(q - 1) == kw(s::CONST)));
                    vals.push(0);
                }
                _ => {}
            }
            match t {
                k::EQ | k::ADDEQ | k::GE | k::SHREQ if d == 1 => {
                    if let Some(v) = vals.last_mut() {
                        *v = q + 1;
                    }
                }
                _ => {}
            }
            if q + 1 < end && t != k::LT && t != kw(s::CONST) {
                head = false;
            }
            q += 1;
        }
        let psc: Vec<(u32, Ty, Ty)> = me
            .map(|m| (s::SELFTY, m, cgen::NO_CONST))
            .into_iter()
            .chain(names.iter().zip(l.iter()).map(|(n, t)| (n.0, *t, cgen::said_const(n.1))))
            .collect();
        let psc = std::mem::replace(&mut self.psc, psc);
        let saying = self.trees.hush();
        // The list that leaves them out may end in a `>>=`, and they have lists of their own.
        let save = (self.p, self.module, self.self_ty, self.half, self.halfo, self.eqp);
        (self.module, self.self_ty, self.half, self.halfo) = (module, Ty::NONE, false, false);
        let dfl = std::mem::replace(&mut self.dfl, (gt, 0));
        // An `impl Trait` is not allowed there, whoever leaves the argument out.
        let impls = self.impls;
        self.impls = 0;
        // The lifetimes in them are read by `record_defaults`, where `T` stands for itself.
        let marks = (std::mem::take(&mut self.marking), std::mem::take(&mut self.slo.rec));
        while l.len() < names.len() && vals[l.len()] != 0 {
            self.p = vals[l.len()];
            let (n, c) = names[l.len()];
            let i = l.len();
            let t = if c {
                self.carg_as(|f| {
                    f.cpars(all, module)
                        .get(i)
                        .copied()
                        .filter(|t| *t != cgen::NO_CONST)
                        .unwrap_or(Ty::NONE)
                })
            } else {
                self.ty_unsized()
            };
            self.psc.push((n, t, cgen::said_const(c)));
            l.push(t);
        }
        (self.marking, self.slo.rec) = marks;
        self.trees.go_on(saying);
        (self.dfl, self.impls) = (dfl, impls);
        (self.p, self.module, self.self_ty, self.half, self.halfo, self.eqp) = save;
        self.psc = psc;
    }
    /// Brings the parameters of up to two generic parameter lists into scope, in a trait after `Self`.
    pub fn generics(&mut self, igt: u32, gt: u32, tr: bool) -> (u32, u32) {
        self.psc.clear();
        if tr {
            self.psc.push((s::SELFTY, t::PARAM0, cgen::NO_CONST));
        }
        let g = self.g;
        let mut nig = 0;
        for (i, q) in [igt, gt].into_iter().enumerate() {
            if q != 0 {
                g.generics(q, |sym, at| {
                    let n = self.psc.len() as u32;
                    if n >= 64 {
                        if n >= t::NPARAM {
                            fail(at, "too many generic parameters");
                        }
                        t::one_more(n);
                    }
                    if self.psc.iter().any(|x| x.0 == sym) {
                        fail(
                            at,
                            format!(
                        "the name `{}` is already used for a generic parameter in this item's generic parameters",
                            g.name(sym)),
                        );
                    }
                    let c = if g.tok(at - 1) == kw(s::CONST) {
                        g.mark(sym, 1);
                        self.cpar_ty(at)
                    } else {
                        cgen::NO_CONST
                    };
                    self.psc.push((sym, Ty::param(n), c));
                });
            }
            if i == 0 {
                nig = self.psc.len() as u32;
            }
        }
        (nig, self.psc.len() as u32)
    }
    #[inline]
    pub(super) fn no_targs(&self, tk: u32) {
        if !self.targs.is_empty() {
            crate::wording::wrong_count(tk, "item", "", "generic", (0, 0), self.targs.len() as u32).raise();
        }
    }
    pub(super) fn bind_targs(&mut self, tk: u32, f: &Func, gv: u32) {
        if self.targs.is_empty() {
            return;
        }
        let (nig, np) = (f.nig as u32, f.np as u32);
        let mut l = std::mem::take(&mut self.targs);
        let np = if f.anon {
            let mut n = nig;
            if f.gt != 0 {
                self.g.generics(f.gt, |_, _| n += 1);
            }
            n
        } else {
            np
        };
        if l.len() as u32 != np - nig {
            let takes = (np - nig, np - nig);
            crate::wording::wrong_count(tk, crate::wording::kind_of_fn(f), "", "generic", takes, l.len() as u32)
                .raise();
        }
        self.fit(f.gt, f.module, &mut l, tk);
        for (i, t) in l.into_iter().enumerate() {
            let v = self.ltl[(gv + nig) as usize + i];
            self.unify(v, t);
        }
    }
    /// A call with constants of the fn among its arguments, those of numbers `l`.
    #[cold]
    #[inline(never)]
    pub(super) fn legacy(&mut self, f: FnId, gv: u32, l: &[usize], dst: Dst, want: Ty) -> E {
        let (g, tk, base) = (self.g, self.p, self.args.len());
        let fun = &g.fns[f];
        let end = tk + self.t().payload();
        // First the constants: types of parameters depend on them.
        let (mut at, mut q) = (vec![], tk + 1);
        while q < end {
            at.push(q);
            q = g.skip_expr(q);
            if q < end {
                if g.tok(q) != k::COMMA {
                    fail(q, "expected `,` or `)`");
                }
                q += 1;
            }
        }
        if at.len() != fun.params.len() as usize + l.len() {
            self.arity(fun.params.len() + l.len() as u32);
        }
        let mut targs = vec![];
        for (i, &n) in l.iter().enumerate() {
            self.p = at[n];
            let t = self.carg_expr(f.def(), i);
            if !matches!(self.t(), k::COMMA) && self.p != end {
                self.err("expected `,` or `)`");
            }
            targs.push(t);
        }
        self.targs = targs;
        self.bind_targs(tk, fun, gv);
        let mut k = 0;
        for (i, &q) in at.iter().enumerate() {
            if l.contains(&i) {
                continue;
            }
            self.p = q;
            let pt = self.inst(g.list(fun.params)[k as usize], gv);
            let h = self.hints.len();
            self.arg(pt, h);
            k += 1;
        }
        self.p = end - 1;
        self.call(f, base, k, dst, gv, want)
    }
    pub(super) fn arg1(&mut self, ty: Ty) -> E {
        let ns = std::mem::replace(&mut self.nostruct, false);
        self.p += 1;
        let e = self.expr(ty, ND);
        self.eat(k::COMMA);
        self.nostruct = ns;
        let e = self.coerce(e, ty);
        self.rv(e)
    }
    pub(super) fn close(&mut self, end: u32, e: E) -> E {
        if self.tl_on {
            self.tl.flush();
        }
        if self.p != end {
            self.err("expected `)`");
        }
        self.p += 1;
        e
    }

    // ---- paths
    pub(super) fn path(&mut self) -> P {
        if self.p >= self.sited {
            return self.at_site(|s| s.path1());
        }
        self.path1()
    }
    /// Reads the path at the cursor, which is in an expansion, with `f`: names in it may be those that a `macro` sees.
    #[cold]
    pub(super) fn at_site<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = (self.module, self.home);
        let m = if self.home == NONE { self.module } else { self.home };
        let s = self.g.near(self.p, m, self.t().payload());
        (self.module, self.home) = (s, if s == m { NONE } else { m });
        let r = f(self);
        (self.module, self.home) = old;
        r
    }
    /// Can what is visible in `vis` be seen from the token at `tk`?
    #[cold]
    pub(super) fn sees_at(&self, vis: u32, tk: u32) -> bool {
        let m = if self.home == NONE { self.module } else { self.home };
        self.g.sees(vis, if tk >= self.sited { self.g.site(tk, m) } else { m })
    }
    fn path1(&mut self) -> P {
        let t = self.t();
        let sym = t.payload();
        let start = self.p;
        self.p += 1;
        self.pty = Ty::NONE;
        self.targs.clear();
        if self.t() != k::PATH || t == k::LT || t == k::SHL {
            if t.kind() == k::IDENT {
                let v = self.var_at(start, sym);
                if v != 0 && !(self.t().kind() == k::LC && !self.nostruct) {
                    if self.tl_on {
                        self.tl_var(start, v - 1);
                    }
                    return P::Var(v - 1);
                }
                if let Some((t, c)) = self.cpar(sym) {
                    return P::Par(t, c);
                }
                let v = self.scoped(self.module, sym, 1);
                if self.g.modules[self.module as usize].globs != 0 {
                    self.using(v, start);
                }
                if v.is_none() && self.t().kind() == k::LC && self.psc.iter().any(|x| x.0 == sym) {
                    fail(
                        start,
                        format!("expected struct, variant or union type, found type parameter `{}`", self.g.name(sym)),
                    );
                }
                return P::Def(
                    if v.is_none() || self.t().kind() == k::LC {
                        self.scoped(self.module, sym, 0)
                    } else {
                        Def::NONE
                    },
                    v,
                );
            }
            if sym == s::SELF {
                let v = self.var_at(start, sym);
                if v != 0 {
                    if self.tl_on {
                        self.tl_var(start, v - 1);
                    }
                    return P::Var(v - 1);
                }
                CompileError::new(start, "cannot find value `self` in this scope")
                    .with_code(424)
                    .raise();
            }
            if sym == s::SELFTY && self.self_ty != Ty::NONE {
                let ty = self.self_ty;
                if mods(ty) != 0 {
                    fail(start, "expected value");
                }
                let ty = self.tdef(ty).ty();
                let c = if let Some(Tk::Struct(a)) = self.g.itself(ty) {
                    if self.g.adts[a].kind != Form::Named {
                        if self.g.adts[a].module != self.module {
                            self.self_ctor(a, start);
                        }
                        a.def()
                    } else {
                        Def::NONE
                    }
                } else {
                    Def::NONE
                };
                return P::Def(ty.def(), c);
            }
            if sym == s::SELFTY && t.kind() == k::KW && self.t().kind() == k::LP {
                let ty = self.outer_self(start);
                if ty != Ty::NONE {
                    self.self_ty = ty;
                    self.p = start;
                    let r = self.path1();
                    self.self_ty = Ty::NONE;
                    return r;
                }
            }
            if t == k::LT || t == k::SHL {
                self.p -= 1;
                self.open_lt();
                return self.qpath();
            }
            if t == k::PATH {
                return self.crate_path(start);
            }
            return self.path_in(start);
        }
        if !self.psc.is_empty() {
            if let Some(x) = self.psc.iter().rev().find(|x| x.0 == sym) {
                let ty = x.1;
                return self.tyrel(ty, sym == s::SELFTY);
            }
        }
        if sym == s::SELFTY
            && self.self_ty != Ty::NONE
            && (self.own.is_some() && self.peek(2) == k::PATH && !self.at_lt(3)
                || matches!(self.peek(2).kind(), k::LC | k::PATH) && self.lit_of_assoc()
                || self.hides && self.t() == k::PATH && self.peek(2).kind() != k::LC
                || mods(self.self_ty) != 0
                || !matches!(self.g.itself(self.self_ty), Some(Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))))
        {
            return self.tyrel(self.self_ty, true);
        }
        let cur = if sym == s::SELFTY {
            let t = self.self_ty;
            self.tdef(t)
        } else {
            self.first(self.module, sym, 0)
        };
        self.segments(start, sym, cur)
    }
    /// Is `Self::X {`, with the cursor behind `Self`, about an associated type?
    #[cold]
    fn lit_of_assoc(&mut self) -> bool {
        let behind = if self.peek(2) == k::PATH {
            self.at_lt(3) && self.g.tok(self.g.skip_angles(self.p + 3)).kind() == k::LC
        } else {
            true
        };
        behind && self.own.is_some() && !self.nostruct && {
            let t = self.tdef(self.self_ty).ty();
            self.assoc(t, self.peek(1).payload()).is_none()
        }
    }
    /// `::x..`: the name of a crate.
    #[cold]
    fn crate_path(&mut self, start: u32) -> P {
        let sym = self.ident();
        let q = self.p - 1;
        let cur = self.g.colons(self.module, q, sym, 0);
        if self.t() != k::PATH {
            return P::Def(cur, self.g.colons(self.module, q, sym, 1));
        }
        self.segments(start, sym, cur)
    }
    /// `Self(..)` at `p` in an item in a body: rustc still takes the type of the impl around it, if that has no
    /// parameters.
    #[cold]
    #[inline(never)]
    fn outer_self(&mut self, p: u32) -> Ty {
        let g = self.g;
        let mut q = crate::attrform::around(g, p);
        while q != 0 {
            let mut h = q;
            while !matches!(g.tok(h - 1).kind(), k::LC | k::RC | k::SEMI | k::EOF) {
                h -= 1;
            }
            if let Some(i) = (h..q).find(|i| g.tok(*i) == kw(s::IMPL)) {
                if g.tok(i + 1) == k::LT {
                    return Ty::NONE;
                }
                let old = std::mem::replace(&mut self.p, (i..q).find(|i| g.tok(*i) == kw(s::FOR)).unwrap_or(i) + 1);
                let ty = self.ty();
                self.p = old;
                return ty;
            }
            q = crate::attrform::around(g, q);
        }
        Ty::NONE
    }
    /// `Self` as the constructor of tuple struct `a`, which is not of this module.
    #[cold]
    fn self_ctor(&self, a: AdtId, tk: u32) {
        let a = &self.g.adts[a];
        if self.t().kind() != k::LC && !self.g.sees(self.g.names.get(a.module, a.name).vvis, self.module) {
            self.private(self.g.names.get(a.module, a.name).val, a.name, tk);
        }
    }
    /// The rest of a path whose first segment `sym` is `cur`; the cursor is at `::`.
    #[inline(always)]
    pub(super) fn segments(&mut self, start: u32, sym: u32, mut cur: Def) -> P {
        if self.at_lt(1) {
            // `f::<T>` or `Type::<T>::..`
            self.p += 1;
            self.argof = cur;
            if dk(cur) != d::TYPE {
                let v = self.scoped(self.module, sym, 1);
                if dk(v) == d::FN {
                    self.argof = v;
                }
            }
            let l = self.targ_list();
            if self.t() != k::PATH {
                self.targs = l;
                return P::Def(cur, self.scoped(self.module, sym, 1));
            }
            if dk(cur) == d::TRAIT {
                self.used = true;
                self.tq = l;
            } else if dk(cur) == d::ALIAS {
                let t = self.applied_alias(AliasId::of(cur), l, start, true);
                match self.nominal(t) {
                    Some(x) => cur = x,
                    _ => return self.tyrel(t, false),
                }
            } else if dk(cur) != d::TYPE {
                self.no_type_for_arguments(start, cur);
            } else {
                self.pty = self.apply(start, cur.ty(), &l);
            }
        }
        if cur.is_none()
            && sym == s::CORE
            && self.peek(1) == tok(k::IDENT, s::MEM)
            && self.peek(3) == tok(k::IDENT, s::SIZE_OF)
        {
            self.p += 4;
            self.want(k::PATH, "`::<`");
            if !self.at_lt(0) {
                self.err("expected `<`");
            }
            self.open_lt();
            let ty = self.ty();
            self.close_gt();
            return P::SizeOf(ty);
        }
        let mut sup = sym == s::SUPER || sym == s::SELF;
        while self.eat(k::PATH) {
            if cur.is_none() && self.t().kind() != k::MACID {
                self.not_found(start, "value");
            }
            if dk(cur) == d::ALIAS {
                let t = self.applied_alias(AliasId::of(cur), vec![], start, true);
                match self.nominal(t) {
                    Some(x) => cur = x,
                    _ => {
                        self.p -= 1;
                        return self.tyrel(t, false);
                    }
                }
            }
            let t = self.t();
            if dk(cur) == d::TRAIT {
                if let Some(ty) = self.bare_owner(TraitId::at(di(cur) as u32), t, start) {
                    self.p -= 1;
                    return self.tyrel(ty, false);
                }
            }
            if !matches!(t.kind(), k::IDENT | k::KW) {
                if t.kind() == k::MACID {
                    self.p = start;
                    return P::Mac;
                }
                self.err(if t.kind() == k::LP {
                    "parenthesized type parameters may only be used with a `Fn` trait"
                } else {
                    "expected path segment"
                });
            }
            self.p += 1;
            if sup && t == kw(s::SUPER) {
                cur = self.up(cur);
                continue;
            }
            if t.kind() == k::KW {
                let n = self.g.name(t.payload());
                fail(
                    self.p - 1,
                    if matches!(t.payload(), s::CRATE | s::SELF | s::SUPER) {
                        format!("`{n}` in paths can only be used in start position")
                    } else {
                        format!("expected identifier, found keyword `{n}`")
                    },
                );
            }
            sup = false;
            if self.t() == k::PATH && self.at_lt(1) {
                if dk(cur) == d::MOD && self.p == start + 3 && self.of_prim(di(cur) as u32, sym, t.payload()) {
                    self.p = start + 1;
                    return self.segments(start, sym, prim(sym));
                }
                self.p += 1;
                self.argof = self.arg_owner(cur, t.payload());
                let l = self.targ_list();
                if self.t() == k::PATH {
                    cur = self.member(cur, t.payload(), 0);
                    if dk(cur) == d::TRAIT {
                        self.used = true;
                        self.tq = l;
                        continue;
                    }
                    if dk(cur) == d::ALIAS {
                        let t = self.applied_alias(AliasId::of(cur), l, start, true);
                        match self.nominal(t) {
                            Some(x) => cur = x,
                            _ => return self.tyrel(t, false),
                        }
                        continue;
                    }
                    if dk(cur) != d::TYPE {
                        self.no_type_for_arguments(start, cur);
                    }
                    self.pty = self.apply(start, cur.ty(), &l);
                    continue;
                }
                self.targs = l;
            }
            if self.t() != k::PATH {
                if dk(cur) == d::TYPE {
                    let ty = cur.ty();
                    if ty.is_prim() {
                        if is_int(ty) && (t.payload() == s::MIN || t.payload() == s::MAX) {
                            return P::MinMax(ty, t.payload() == s::MAX);
                        }
                        if self.has_builtin(ty, t.payload()) {
                            return P::Method(ty, t.payload());
                        }
                    }
                    let mut r = self.g.names.get(Owner::of_type(ty), t.payload()).val;
                    if self.g.unseen.name && r.is_some() && ty.is_prim() && self.unseen(ty, t.payload()) {
                        r = Def::NONE;
                    }
                    if dk(r) == d::CANDS {
                        r = self.pick(r, self.pty, self.p - 1);
                    } else if self.pty != Ty::NONE && r.is_some() && !self.of_pty(r) {
                        r = Def::NONE;
                    }
                    let hid = r.is_some() && !self.usable(r);
                    let found = r;
                    let mut old = if r.is_some() && !hid && self.yields_to(r, t.payload()) {
                        r
                    } else {
                        Def::NONE
                    };
                    if r.is_some() && !hid && old.is_none() && self.in_traits(t.payload()) && self.asks_more(r) {
                        if self.pty == Ty::NONE {
                            self.pty = match self.adt_of(ty) {
                                Some(a) if self.g.adts[a].np != 0 => {
                                    let n = self.g.adts[a].np;
                                    let s = self.fresh(n);
                                    self.newlt(Lt::App(a, Elems::own(s, n)))
                                }
                                _ => ty,
                            };
                        }
                        if !self.item_reaches(r, self.pty) {
                            old = r;
                        }
                    }
                    if hid || old.is_some() {
                        r = Def::NONE;
                    }
                    if r.is_none() && self.in_traits(t.payload()) {
                        if self.pty == Ty::NONE {
                            self.pty = match self.adt_of(ty) {
                                Some(a) if self.g.adts[a].np != 0 => {
                                    let n = self.g.adts[a].np;
                                    let s = self.fresh(n);
                                    self.newlt(Lt::App(a, Elems::own(s, n)))
                                }
                                _ => ty,
                            };
                        }
                        r = self.trait_item(self.pty, t.payload(), self.p - 1);
                    }
                    if hid && r.is_none() {
                        self.private(found, t.payload(), self.p - 1);
                    }
                    if r.is_none() {
                        r = old;
                    }
                    if self.of_older(cur) || dk(r) == d::FN {
                        self.using(r, self.p - 1);
                    }
                    return P::Def(Def::NONE, r);
                }
                if dk(cur) == d::MOD && self.p == start + 3 && self.of_prim(di(cur) as u32, sym, t.payload()) {
                    self.p = start + 1;
                    return self.segments(start, sym, prim(sym));
                }
                if dk(cur) == d::TRAIT {
                    self.fn_member(TraitId::at(di(cur) as u32));
                    let r = self.g.names.get(Owner::of_trait(TraitId::of(cur)), t.payload()).val;
                    self.using(r, self.p - 1);
                    return P::Def(Def::NONE, r);
                }
                return self.both(cur, t.payload());
            }
            cur = self.member(cur, t.payload(), 0);
        }
        unreachable!()
    }
    /// `use std::f64;`: what the module `m` of the name `sym` of a primitive type does not have the type may have.
    #[cold]
    fn of_prim(&self, m: u32, sym: u32, name: u32) -> bool {
        prim(sym).is_some() && (0..2).all(|ns| self.g.lookup(m, name, ns).is_none())
    }
    /// Was `Self` all of the type at `q`, perhaps as a macro fragment?
    pub(super) fn just_self(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        self.g.tok(q) == kw(s::SELFTY) && matches!(self.g.tok(q + 1).kind(), k::NTC | k::GT | k::GE | k::SHR | k::SHREQ)
    }
    /// `<T>::item` or `<T as Trait>::item`, after the `<`.
    #[inline(never)]
    fn qpath(&mut self) -> P {
        let q = self.p;
        let ty = self.ty_unsized();
        if !self.eat(kw(s::AS)) {
            let own = self.just_self(q);
            self.close_gt();
            return self.tyrel(ty, own);
        }
        let b = self.trait_ref0(ty, true);
        if self.constrained() {
            self.err("associated item constraints are not allowed here");
        }
        self.close_gt();
        self.want(k::PATH, "`::`");
        let sym = self.ident();
        self.targs.clear();
        // Of a type in the middle of the path they are its own, see `own_args`.
        let inner = self.t() == k::PATH && (!self.at_lt(1) || self.g.tok(self.g.skip_angles(self.p + 1)) == k::PATH);
        if !inner && self.t() == k::PATH {
            self.p += 1;
            self.targs = self.targ_list();
        }
        if inner {
            let t = self.item_ty(b, sym, self.p - 1);
            return self.tyrel(t, false);
        }
        self.pty = ty;
        if let Lt::Tuple(s) = self.lk_any(b.args) {
            if self.g.traits[b.tr.expect_trait()].np != 1 {
                self.used = true;
                self.tq = (1..s.len()).map(|i| self.telem(s, i)).collect();
            }
        }
        self.fn_member(b.tr.expect_trait());
        let r = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).val;
        self.using(r, self.p - 1);
        P::Def(Def::NONE, r)
    }
    /// Rest of a path after a type that is not (just) a definition; the cursor is at `::`.
    #[inline(never)]
    fn tyrel(&mut self, ty: Ty, kwself: bool) -> P {
        self.want(k::PATH, "`::`");
        let tk = self.p;
        let sym = self.ident();
        self.targs.clear();
        // Of a type in the middle of the path they are its own, see `own_args`.
        let inner = self.t() == k::PATH && (!self.at_lt(1) || self.g.tok(self.g.skip_angles(self.p + 1)) == k::PATH);
        if !inner && self.t() == k::PATH {
            self.p += 1;
            self.targs = self.targ_list();
        }
        if inner {
            let t = self.assoc_ty(ty, sym, kwself, tk);
            return self.tyrel(t, false);
        }
        // An impl may be of an opaque type that this fn defines.
        let ty = if kwself && self.hides { self.with_vars(ty) } else { ty };
        let ty = self.sh(ty);
        self.pty = ty;
        if mods(ty) == 0 && is_int(ty) && (sym == s::MIN || sym == s::MAX) {
            return P::MinMax(ty, sym == s::MAX);
        }
        if self.has_builtin(ty, sym) {
            return P::Method(ty, sym);
        }
        let mut r = match self.adt_of(ty) {
            Some(a) if mods(ty) == 0 => self.assoc(self.g.adts[a].ty, sym),
            _ if self.on() => match self.own_prim(ty, sym) {
                Ty::NONE => Def::NONE,
                o => self.assoc(o, sym),
            },
            _ => Def::NONE,
        };
        if dk(r) == d::CANDS {
            r = self.pick(r, ty, tk);
        }
        let hid = r.is_some() && !self.usable(r);
        let old = if r.is_some()
            && !hid
            && (self.yields_to(r, sym) || self.in_traits(sym) && self.asks_more(r) && !self.item_reaches(r, ty))
        {
            r
        } else {
            Def::NONE
        };
        let found = r;
        if r.is_none() || hid || old.is_some() {
            r = self.trait_item(ty, sym, tk);
        }
        if hid && r.is_none() {
            self.private(found, sym, tk);
        }
        if r.is_none() {
            r = old;
        }
        self.using(r, tk);
        // The impl that has it says what the opaque type is.
        if kwself
            && ty.is_local()
            && dk(r) == d::FN
            && self.g.fns[FnId::of(r)].self_ty != Ty::NONE
            && !self.g.hasp(self.g.fns[FnId::of(r)].self_ty)
        {
            self.unify(ty, self.g.fns[FnId::of(r)].self_ty);
        }
        // `T::A { x: 1 }`; `<T>::A {..}` is not stable.
        if r.is_none() && self.t().kind() == k::LC && self.g.tok(tk - 2) != k::GT {
            // Its arguments, as in `Self::A::<'a> {`, are read as those of a type.
            self.targs.clear();
            self.p = tk + 1;
            let t = self.assoc_ty(ty, sym, kwself, tk);
            if let Some(d) = self.nominal(t) {
                return P::Def(d, Def::NONE);
            }
        }
        P::Def(Def::NONE, r)
    }
    /// Is the cursor at a `=`? It may be the end of a `>=`.
    #[inline]
    pub fn at_eq(&self) -> bool {
        self.t() == k::EQ || self.eqp == self.p
    }
    pub(super) fn close_gt(&mut self) {
        if self.eat(k::GT) {
            return;
        }
        if self.t() == k::SHR {
            self.half = !self.half;
            self.p += !self.half as u32;
            return;
        }
        self.close_eq();
    }
    /// Uses up a `>` of a `>=` or `>>=`; what comes after them is up to `at_eq`.
    #[cold]
    fn close_eq(&mut self) {
        let t = self.t();
        if t == k::SHREQ && !self.half {
            self.half = true;
            return;
        }
        if self.eqp != self.p && (t == k::GE || t == k::SHREQ) {
            self.half = false;
            self.eqp = self.p;
            return;
        }
        self.err(if t == k::PLUS {
            "expected a path on the left-hand side of `+`"
        } else {
            "expected `>`"
        })
    }
    /// `<.. as b>::sym`, a type.
    pub(super) fn item_ty(&mut self, b: Bound, sym: u32, tk: u32) -> Ty {
        let e = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
        if e.is_none() {
            fail(
                tk,
                format!(
                    "cannot find associated type `{}` in trait `{}`",
                    self.g.name(sym),
                    self.g.name(self.g.traits[b.tr.expect_trait()].name)
                ),
            );
        }
        let a = self.own_args(ATyId::of(e), b.args, tk);
        let saying = self.trees.hush();
        let r = self.proj(ATyId::of(e), a, tk);
        self.trees.go_on(saying);
        if saying.on {
            self.trees.is(said::Of::Item { it: ATyId::of(e), args: a });
        }
        self.slo.projected = Some((ATyId::of(e), a));
        // A bound may have been read on the way.
        self.nominal_ty = false;
        r
    }
    /// A const named through type `own` (or `NONE`).
    fn const_ref(&mut self, c: ConstId, own: Ty, tk: u32) -> E {
        if self.g.consts[c].np == 0 {
            return self.const_place(c);
        }
        self.const_gen(c, own, tk)
    }
    /// One that depends on type parameters: known now if its arguments are, else an instruction for the instance.
    #[inline(never)]
    fn const_gen(&mut self, c: ConstId, own: Ty, tk: u32) -> E {
        let g = self.g;
        let (a, ty) = self.const_args(c, own, tk);
        if self.conc(a) {
            let v = crate::ceval::inst(g, c, a);
            let x = &g.kinsts[v as usize]; // `obj` may still change if it is a scalar
            if x.scalar {
                return E::new(ty, S(self.imm(x.val)));
            }
            return self.const_use(E::new(ty, L(mk(OBJ, x.obj.get()), 0)), x.holds);
        }
        self.const_late(c, a, ty)
    }
    fn const_late(&mut self, c: ConstId, a: Ty, ty: Ty) -> E {
        // Pointers, also those to fns, are relocated: not known as a number.
        if self.cls(ty) == Cls::Scalar && mods(self.sh(ty)) == 0 && !matches!(self.lk(self.sh(ty)), Lt::FnPtr(_, _)) {
            return E::new(ty, S(self.raw(op::ACONST, Mode::NONE, ty, c.bits(), a.bits())));
        }
        let r = self.raw(op::ACADDR, Mode::NONE, t::USIZE, c.bits(), a.bits());
        self.roots.push((r, ty));
        self.const_use(E::new(ty, L(r, 0)), 3)
    }
    /// The const at the place `e`, in which there may be what `holds` says. One that `&` can change is copied at once,
    /// others when they are (`own`). One that is not known yet is copied by its type; if it turns out to hold neither,
    /// `PICK` takes the shared one. What needs drop waits for `addr_of`, since nobody may borrow it.
    pub(super) fn const_use(&mut self, e: E, holds: u8) -> E {
        let t = self.sh(e.ty());
        if self.cmode || self.is_var(t) || self.cls(t) != Cls::Agg {
            return self.pre(e);
        }
        let (nd, cells) = (self.nd(t), t.is_local() || self.g.cells(t));
        if !nd && !cells {
            return self.pre(e);
        }
        if holds == 0 {
            return e;
        }
        let L(p, _) = e.v() else { return self.pre(e) };
        let late = rk(p) != OBJ;
        if late && nd || !cells || holds & 1 == 0 {
            return self.pre(e);
        }
        let L(q, _) = self.temp(e).v() else { unreachable!() };
        if late {
            E::new(e.ty(), L(self.e2(op::PICK, t::USIZE, p, q), 0))
        } else {
            E::new(e.ty(), M(q, 0))
        }
    }
    /// The arguments (a tuple type) and the type of const `c`, which has type parameters around it, named through
    /// `own`.
    pub(super) fn const_args(&mut self, c: ConstId, own: Ty, tk: u32) -> (Ty, Ty) {
        let g = self.g;
        crate::ceval::need(g, c);
        let k = g.consts[c].clone();
        let gv = self.fresh(k.np);
        if k.home.as_trait().is_some() {
            if own != Ty::NONE {
                self.ltl[gv as usize] = own;
            }
            let mut l = std::mem::take(&mut self.tq);
            if !l.is_empty() {
                self.path_defaults(k.home.expect_trait(), gv, &mut l);
            }
            if !l.is_empty() && l.len() as u32 + 1 != k.np {
                fail(tk, "wrong number of generic arguments for the trait");
            }
            for (i, t) in l.into_iter().enumerate() {
                let v = self.ltl[gv as usize + 1 + i];
                self.unify(v, t);
            }
            let tr = k.home.expect_trait();
            let a = self.trref(tr, gv);
            self.oblige(tr.into(), a, Written::at(tk));
        } else if own != Ty::NONE {
            let st = self.inst(k.self_ty, gv);
            self.unify(st, own);
        }
        if k.home.is_own() && k.nb != 0 {
            self.oblige_const(c, gv);
        }
        let l: Vec<Ty> = (gv..gv + k.np).map(|i| self.norm(self.ltl[i as usize], false)).collect();
        let a = self.tuple(&l);
        if self.tl_on {
            self.tl.of_const = a;
        }
        (a, self.inst(k.ty.peek(), gv))
    }
    /// Const or static `c`, named by a closure in its own value: it is there before the closure is called.
    #[cold]
    fn const_own(&mut self, c: ConstId) -> E {
        let k = self.g.consts[c].clone();
        if k.kind.is_static() {
            return E::new(k.ty.peek(), L(mk(OBJ, k.obj.peek()), 0));
        }
        let none = self.g.intern_tuple(&[]);
        if self.cls(k.ty.peek()) == Cls::Scalar
            && mods(k.ty.peek()) == 0
            && !matches!(self.lk(k.ty.peek()), Lt::FnPtr(_, _))
        {
            return E::new(k.ty.peek(), S(self.raw(op::ACONST, Mode::NONE, k.ty.peek(), c.bits(), none.bits())));
        }
        let r = self.raw(op::ACADDR, Mode::NONE, t::USIZE, c.bits(), none.bits());
        self.roots.push((r, k.ty.peek()));
        self.const_use(E::new(k.ty.peek(), L(r, 0)), 3)
    }
    pub(super) fn const_place(&mut self, c: ConstId) -> E {
        let k = &self.g.consts[c];
        if k.unsaf {
            if !self.uns && !self.raw_static() {
                self.risky(
                    if k.kind == ConstKind::StaticMut {
                        "use of mutable static"
                    } else {
                        "use of extern static"
                    },
                    self.p - 1,
                );
            }
            if k.kind == ConstKind::StaticMut {
                self.of_static_mut();
            }
        }
        if self.g.consts[c].import.is_some() {
            return self.outer_static(c);
        }
        if self.g.consts[c].tls {
            return self.thread_place(c);
        }
        if self.incl && !self.cmode && crate::ceval::within(self.g, c) {
            return self.const_own(c);
        }
        // Of a static another constant needs no more than the address; the evaluator asks for the value when it reads
        // it. Nothing is read of a value without size, but it may be a cycle.
        if self.kclo && !self.g.consts[c].kind.is_static() {
            let t = crate::ceval::type_of(self.g, c);
            return self.const_late(c, self.g.intern(Tk::Tuple(List::EMPTY)), t);
        }
        if (self.cmode || self.kclo) && self.g.consts[c].kind.is_static() {
            crate::ceval::declare(self.g, c);
            if self.cls(self.g.consts[c].ty.peek()) == Cls::Unit {
                crate::ceval::need(self.g, c);
            }
        } else {
            crate::ceval::need(self.g, c);
        }
        let c = &self.g.consts[c];
        if c.scalar.peek() && !c.kind.is_static() {
            return E::new(c.ty.peek(), S(self.imm(c.val.peek())));
        }
        let p = mk(OBJ, c.obj.peek());
        E::new(
            c.ty.peek(),
            if !c.kind.is_static() {
                let e = E::new(c.ty.peek(), L(p, 0));
                self.const_use(e, c.holds.peek()).v()
            } else {
                L(p, 0)
            },
        )
    }
    /// The copy that this thread has of static `c`. On wasm there is one thread.
    #[cold]
    fn thread_place(&mut self, c: ConstId) -> E {
        if self.cmode || self.kctx {
            self.err("thread-local statics cannot be accessed at compile-time");
        }
        crate::ceval::need(self.g, c);
        let k = &self.g.consts[c];
        let p = mk(OBJ, k.obj.peek());
        let y = self.g.layout(k.ty.peek());
        // One without size is the same for all.
        if self.g.target.arch == crate::target::Arch::Wasm32 || y.size == 0 {
            return E::new(k.ty.peek(), L(p, 0));
        }
        let p = self.raw(op::THREAD, Mode::NONE, t::USIZE, p, NOREF);
        E::new(k.ty.peek(), L(p, 0))
    }
    /// A static from an `extern` block: one of this program, or behind an address that the loader finds out.
    #[cold]
    fn outer_static(&mut self, c: ConstId) -> E {
        crate::ceval::need(self.g, c);
        let k = &self.g.consts[c];
        if let Some(own) = self.g.meant_static(c) {
            // What counts is how it is declared here.

            let u = std::mem::replace(&mut self.uns, true);
            let v = self.const_place(own).v();
            self.uns = u;
            if !self.cmode {
                return E::new(k.ty.peek(), v);
            }
        }
        // No constant can read it. `ceval::publish` or the writers of files make an address in a constant that of the
        // static, not of its slot.
        if self.cmode {
            return E::new(k.ty.peek(), L(mk(OBJ, k.obj.peek()), 0));
        }
        if k.tls {
            self.err("unsupported: a `thread_local` static of another program");
        }
        // The slot itself is what has the address as its value.
        if k.val.peek() != 0 {
            return E::new(k.ty.peek(), L(mk(OBJ, k.obj.peek()), 0));
        }
        let p = self.load(t::USIZE, mk(OBJ, k.obj.peek()), 0);
        E::new(k.ty.peek(), L(p, 0))
    }
    #[inline(never)]
    pub(super) fn path_expr(&mut self, want: Ty, dst: Dst) -> E {
        let tk = self.p;
        let ext = self.d.ext;
        if ext {
            (self.d.ext, self.d.rel) = (false, false);
        }
        let path = self.path();
        if ext && self.d.wraps != 0 {
            self.p = std::mem::take(&mut self.d.wraps);
        }
        let mut def = match path {
            P::Var(i) => {
                if self.fast == 0 {
                    return self.slow_var(i);
                }
                return self.vars[i as usize];
            }
            P::Mac => {
                self.d.ext = ext;
                return self.mac_path(want, dst);
            }
            P::SizeOf(ty) => {
                if self.t().kind() != k::LP || self.peek(1) != k::RP {
                    self.err("expected `()`");
                }
                self.p += 2;
                let v = if self.conc(ty) {
                    let n = self.g.about(0, ty);
                    self.imm(n)
                } else {
                    self.raw(op::SIZEOF, Mode::NONE, ty, 0, 0)
                };
                return E::new(t::USIZE, S(v));
            }
            P::MinMax(ty, max) if is_wide(ty) => {
                return self.wlit(
                    ty,
                    match (ty == t::I128, max) {
                        (true, true) => i128::MAX as u128,
                        (true, _) => i128::MIN as u128,
                        (_, true) => u128::MAX,
                        _ => 0,
                    },
                )
            }
            P::MinMax(ty, max) => {
                let kd = self.g.layout(ty).kind;
                let bits = 8 << (kd & 3);
                let v = if kd & 4 != 0 {
                    let m = i64::MIN >> (64 - bits);
                    if max {
                        !m
                    } else {
                        m
                    }
                } else if max {
                    (u64::MAX >> (64 - bits)) as i64
                } else {
                    0
                };
                return E::new(ty, S(self.imm(v)));
            }
            P::Def(a, b) => (a, b),
            P::Par(x, ty) if is_wide(ty) => {
                let (a, b) = (
                    self.raw(op::ACONST, Mode::NONE, t::U64, crate::ceval::CPAR_LO.bits(), x.bits()),
                    self.raw(op::ACONST, Mode::NONE, t::U64, crate::ceval::CPAR_HI.bits(), x.bits()),
                );
                return self.wjoin(ty, a, b);
            }
            P::Par(x, ty) if !self.plain(ty) => return self.const_late(crate::ceval::CPAR, x, ty),
            P::Par(x, ty) => {
                return E::new(ty, S(self.raw(op::ACONST, Mode::NONE, ty, crate::ceval::CPAR.bits(), x.bits())))
            }
            P::Method(ty, name) => return self.method_value(ty, name, tk),
        };
        if self.tl_on && dk(def.1) == d::CONST && !self.g.consts[ConstId::of(def.1)].kind.is_static() {
            self.room.tl.consts.push((tk, self.room.p, ConstId::of(def.1)));
        }
        if let Some(e) = self.held_path(tk, &mut def) {
            return e;
        }
        let (td, vd) = def;
        let own = self.pty;
        let nx = self.t().kind();
        if nx == k::LC && !self.nostruct {
            let end = self.p + self.t().payload() + 1;
            if self.g.tok(end) == k::EQ && self.g.tok(tk - 1) != k::STAR {
                return self.destructure(tk, end);
            }
            self.d.ext = ext;
            let vd = braced(td, vd);
            if dk(vd) == d::VARIANT {
                return self.struct_lit(vd, dst, own, want);
            }
            let td = self.unalias(td);
            let own = self.pty;
            if dk(td) == d::TYPE {
                return self.struct_lit(td, dst, own, want);
            }
        }
        match dk(vd) {
            d::FN => {
                if !self.g.sigs.peek() {
                    crate::ceval::early_sig(self.g, FnId::of(vd));
                }
                let b = self.args.len();
                let f = &self.g.fns[FnId::of(vd)];
                if !self.g.open(f.vis) && f.vis != self.module {
                    self.see_sig(FnId::of(vd), tk);
                }
                if self.ltat != 0 {
                    self.lifes_given(f, false);
                }
                if nx == k::LP && own != Ty::NONE && f.np == 1 && !f.home.is_own() {
                    if let Some(f) = self.direct(FnId::of(vd), own) {
                        return self.call(f, b, 0, dst, 0, want);
                    }
                }
                let gv = if f.np != 0 {
                    let (gv, ok) = if own != Ty::NONE {
                        self.callee_args(f, own)
                    } else {
                        (self.fresh(f.np as u32), true)
                    };
                    if !ok {
                        fail(tk, "associated function is not implemented for this type");
                    }
                    if nx == k::LP && f.gt & GC != 0 && self.targs.is_empty() {
                        if let Some(l) = self.g.legacy(f.sig) {
                            return self.legacy(FnId::of(vd), gv, &l, dst, want);
                        }
                    }
                    self.bind_targs(tk, f, gv);
                    if !self.tq.is_empty() {
                        let mut l = std::mem::take(&mut self.tq);
                        if let Some(tr) = f.of_trait() {
                            self.path_defaults(tr, gv, &mut l);
                            if l.len() as u32 + 1 != self.g.traits[tr].np {
                                fail(tk, "wrong number of generic arguments for the trait");
                            }
                            for (i, t) in l.into_iter().enumerate() {
                                let v = self.ltl[gv as usize + 1 + i];
                                self.unify(v, t);
                            }
                        }
                    }
                    gv
                } else {
                    self.no_targs(tk);
                    if own != Ty::NONE && own.is_local() {
                        self.unify(f.self_ty, own);
                    }
                    0
                };
                if nx != k::LP {
                    return self.fn_value(FnId::of(vd), gv, tk);
                }
                self.call(FnId::of(vd), b, 0, dst, gv, want)
            }
            d::CTOR | d::VARIANT => {
                let asked = self.pending.len();
                let (ty, fields, n, kind) = self.ctor(vd, own);
                self.open_ctor(vd);
                if self.ltat != 0 {
                    self.variant_lifes(vd, ty);
                }
                if kind == Form::Unit && nx == k::EQ {
                    self.pending.truncate(asked);
                    return self.destructure(tk, self.p);
                }
                if self.g.adts[self.adt_of(ty).unwrap()].np != 0 && want != Ty::NONE && nx != k::DOT {
                    let w = self.sh(want);
                    if self.adt_of(w) == self.adt_of(ty) && !self.unsized_(w) {
                        self.unify(ty, w);
                    }
                }
                if kind == Form::Unit {
                    // `None::<&'static T>` is a constant, but its type is written.
                    let whole = self.tl_whole(tk, ty);
                    self.tl_ctor(whole, self.p);
                }
                if kind == Form::Tuple && nx == k::LP {
                    let end = self.p + self.t().payload() + 1;
                    // `*Wrapper(1) = 2` writes to what `deref_mut` gives.
                    if self.g.tok(end) == k::EQ && self.g.tok(tk - 1) != k::STAR {
                        // No value is made, and nobody would tell what its type is.
                        self.pending.truncate(asked);
                        return self.destructure(tk, end);
                    }
                    if n == 0 && self.t().payload() == 1 && self.is_cenum(ty) {
                        self.p += 2;
                        return E::new(ty, S(self.imm(self.g.disc(di(vd)))));
                    }
                    let ns = std::mem::replace(&mut self.nostruct, false);
                    let (ds, v) = self.aggdst(ty, dst);
                    self.tag(vd, ds, ty);
                    self.counted = (self.p, n as u32);
                    if self.telling {
                        self.note_taken_fields(vd, ty, fields, n as usize);
                    }
                    self.p += 1;
                    let s0 = self.due();
                    let whole = self.tl_whole(tk, ty);
                    self.tl_ctor(whole, self.p - 1);
                    // For rustc `<E>::A(&x)`, `Alias::A(&x)` and `Self::A(&x)` are calls like any other.
                    let ext = ext
                        && !self.d.rel
                        && !matches!(self.g.tok(tk).kind(), k::LT | k::SHL)
                        && !(self.g.tok(tk) == kw(s::SELFTY) && self.g.tok(tk + 1) == k::PATH);
                    for i in 0..n {
                        self.d.ext = ext;
                        if self.t() == k::HASH {
                            self.elem();
                        }
                        if self.t() == k::RP {
                            self.arity(n as u32);
                        }
                        self.finit(ty, ds, fields + i);
                        self.tl_part(whole, trail::El::Field(fields + i));
                        if !self.eat(k::COMMA) && self.t() != k::RP {
                            self.err("expected `,` or `)`");
                        }
                    }
                    if self.t() == k::HASH {
                        self.elem();
                    }
                    if !self.eat(k::RP) {
                        self.arity(n as u32);
                    }
                    self.nostruct = ns;
                    self.land(s0);
                    if self.tl_on {
                        self.tl.flush();
                    }
                    self.tl_done(whole, tk, ty);
                    return E::new(ty, v);
                }
                if kind != Form::Unit {
                    if kind != Form::Tuple {
                        self.bare_value(vd, tk);
                    }
                    return self.ctor_value(vd, ty, fields, n, tk);
                }
                if dk(vd) == d::VARIANT && self.is_cenum(ty) {
                    return E::new(ty, S(self.imm(self.g.disc(di(vd)))));
                }
                if self.cmode {
                    self.d.unit = self.p;
                }
                // `E::A.method()`: `dst` is for the method's result.
                let (ds, v) = self.aggdst(ty, if nx == k::DOT { ND } else { dst });
                self.tag(vd, ds, ty);
                E::new(ty, v)
            }
            d::CONST => {
                if !self.g.consts[ConstId::of(vd)].kind.is_static() {
                    self.kpath = (tk, self.p);
                }
                self.no_targs(tk);
                let e = self.const_ref(ConstId::of(vd), own, tk);
                let e = E::new(self.plain_ty(e.ty()), e.v());
                if self.tl_on {
                    self.tl_static(ConstId::of(vd), tk, e.ty());
                    let args = self.tl.of_const;
                    self.tl_constant(ConstId::of(vd), tk, args, e.ty(), NONE);
                }
                self.see_ty(e.ty(), tk);
                let mut q = tk - 1;
                while matches!(self.g.tok(q).kind(), k::LP | k::NTO) {
                    q -= 1;
                }
                if matches!(e.v(), M(..))
                    && !(self.dr && self.nd(e.ty()))
                    && self.g.tok(q) == kw(s::MUT)
                    && matches!(self.g.tok(q - 1), k::AND | k::ANDAND)
                {
                    self.temp(e)
                } else {
                    e
                }
            }
            _ if self.t() == k::HASH && self.p == tk + 1 && self.g.tok(tk) == tok(k::IDENT, s::BUILTIN) => {
                self.offset_of()
            }
            _ if self.t() == k::COLON
                && self.g.tok(self.p - 1).kind() == k::IDENT
                && self.g.tok(self.p - 2).kind() == k::LC
                && self.g.tok(self.pat_end(self.p, k::COMMA) - 1) == k::COMMA
                && self.pat_end(self.p, k::COMMA) <= self.pat_end(self.p, k::SEMI) =>
            {
                fail(self.p - 2, "struct literal body without path")
            }
            _ if self.t().kind() == k::STR && self.g.tok(self.p - 1).kind() == k::IDENT => {
                self.err("expected one of `!`, `.`, `::`, `;` or an operator, found a string")
            }
            _ => self.not_found(
                tk,
                if self.t().kind() == k::LC && !self.nostruct {
                    "struct, variant or union type"
                } else if self.t().kind() != k::LP {
                    "value"
                } else if self.g.name(self.last_name(tk)).starts_with(char::is_uppercase) {
                    "function, tuple struct or tuple variant"
                } else {
                    "function"
                },
            ),
        }
    }
}

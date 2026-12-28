//! Which method a name behind a dot is. What is then called is for call.rs.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn method(&mut self, e: E, name: u32) -> E {
        let nt = self.p - 1;
        let mut e = e.typed(self.sh(e.ty()));
        let (e0, plain) = (e, std::mem::take(&mut self.plain));
        if self.telling && !plain {
            self.calls_told.push(nomethod::Called { name: nt, on: e0.ty() });
        }
        if !plain && self.g.marks_of(name) & ODD != 0 {
            return self.probe(e0, name, nt);
        }
        let mut refs = 0;
        loop {
            let ty = e.ty();
            let own = if mods(ty) == 0 {
                match self.adt_of(ty) {
                    Some(a) => self.g.adts[a].ty,
                    _ if self.on() => self.own_prim(ty, name),
                    _ => Ty::NONE,
                }
            } else if self.on() && self.der(ty).0 > MUTREF {
                let i = self.der(ty).1;
                if i.is_local() && self.is_var(i) && !self.learn(i) {
                    fail(nt, "type annotations needed");
                }
                self.own_prim(ty, name)
            } else {
                Ty::NONE
            };
            {
                if own != Ty::NONE {
                    let mut x = self.assoc(own, name);
                    // One of another crate was alone when that was made, but a trait since then may have its name.
                    if dk(x) == d::CANDS
                        || dk(x) == d::FN && di(x) < self.g.base.fns.row() && !plain && self.in_traits(name)
                    {
                        if !plain && self.in_traits(name) {
                            x = self.at_once(x, e0.ty(), ty, name, nt);
                            if x.is_none() {
                                return self.probe(e0, name, nt);
                            }
                        } else {
                            x = self.pick(x, ty, nt);
                        }
                    }
                    if dk(x) == d::FN {
                        if !self.g.sigs.peek() {
                            crate::ceval::early_sig(self.g, FnId::of(x));
                        }
                        if !plain && self.in_traits(name) && self.unstable(FnId::of(x)) {
                            return self.probe(e0, name, nt);
                        }
                        let f = &self.g.fns[FnId::of(x)];
                        if !self.g.open(f.vis) && f.vis != self.module {
                            if !self.usable(x) {
                                if !plain && self.in_traits(name) {
                                    return self.probe(e0, name, nt);
                                }
                                if let Some(x) = self.over_deref(e) {
                                    return self.method_behind(x, name, e0, nt);
                                }
                                self.private(x, name, nt);
                            }
                            self.see_sig(FnId::of(x), nt);
                        }
                        if !f.has_self {
                            // rustc looks on, in what the type derefs to.
                            if !plain && self.in_traits(name) {
                                return self.probe(e0, name, nt);
                            }
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                            self.no_method(e0, name, nt);
                        }
                        if f.inl & crate::collect::NEWFN != 0 {
                            self.using(x, nt);
                        }
                        // One for other arguments of the type, as in `impl A<u8>`, hides nothing.
                        if f.self_ty != ty
                            && (mods(f.self_ty) != 0 || !self.g.canon(f.self_ty))
                            && !self.may_be(f.self_ty, ty)
                        {
                            if !plain && self.in_traits(name) {
                                return self.probe(e0, name, nt);
                            }
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                        }
                        // Nor is it there if the impl's bounds do not hold.
                        if (f.nib != 0 || self.telling) && !self.reaches(f, ty) {
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                            if !self.lacks(&[ty], name).is_empty() {
                                self.no_method(e0, name, nt);
                            }
                        }
                        if f.np != 0 && self.g.hasj(f.ret) && self.asks(f.ret) && !self.returns(f, ty) {
                            if let Some(x) = self.over_deref(e) {
                                return self.method_behind(x, name, e0, nt);
                            }
                            if self.may_be(f.self_ty, ty) {
                                self.no_method(e0, name, nt);
                            }
                        }
                        if self.ltat != 0 {
                            self.lifes_given(f, true);
                        }
                        let mut pt = self.g.first_param(f);
                        let gv = if f.np != 0 {
                            let (gv, ok) = self.callee_args(f, ty);
                            if !ok {
                                self.uncover_for(f.self_ty, ty);
                                self.no_method(e0, name, nt);
                            }
                            self.bind_targs(nt, f, gv);
                            pt = self.inst(pt, gv);
                            gv
                        } else {
                            self.no_targs(nt);
                            if !self.unify(f.self_ty, ty) {
                                self.uncover_for(f.self_ty, ty);
                                self.no_method(e0, name, nt);
                            }
                            0
                        };
                        let base = self.args.len();
                        let by = self.g.by(f);
                        if self.tl_on {
                            self.tl_recv(by, e0, e);
                        }
                        if by != 0 {
                            if nt == self.smut {
                                self.static_lent(nt - 2, by == MUTREF);
                            }
                            let e = if by == MUTREF { self.own(e) } else { self.fixed(e) };
                            if self.pk {
                                self.aligned(e);
                            }
                            let v = self.addr_of(e);
                            if self.cmode {
                                self.brief(e, v, by == MUTREF);
                            }
                            if self.incl {
                                self.note_ref(v, by, e.ty());
                            }
                            let v = if self.cmode && by == REF {
                                self.not_written(v, e.ty())
                            } else {
                                v
                            };
                            self.push_arg(E::new(pt, v));
                        } else if self.cls(pt) == Cls::Agg {
                            let d = self.memlocal(pt);
                            self.put(d, e);
                            self.push_mem(d.p, pt);
                        } else {
                            let e = self.rv(e);
                            self.push_arg(e);
                        }
                        return self.call(FnId::of(x), base, 1, ND, gv, Ty::NONE);
                    }
                    break;
                }
            }
            if mods(ty) == 0 {
                if !plain && self.in_traits(name) && !(name == s::LEN && self.array_len(ty)) {
                    return self.probe(e0, name, nt);
                }
                let end = self.p + self.t().payload();
                if is_int(ty) {
                    self.mwant = Ty::NONE;
                    if is_wide(ty) && matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG) {
                        let e = self.wread(e);
                        let v = self.wide_method(ty, name, e);
                        return self.close(end, v);
                    }
                    let o = match name {
                        s::WADD => op::WADD,
                        s::WSUB => op::WSUB,
                        s::WMUL => op::WMUL,
                        s::WNEG => op::WNEG,
                        _ => break,
                    };
                    let a = self.s(e);
                    let t0 = self.pos();
                    let v = if o == op::WNEG {
                        let z = self.imm(0);
                        self.p += 1;
                        self.bin(op::WSUB, ty, z, a)
                    } else {
                        let b = self.arg1(ty);
                        let b = self.s(b);
                        self.hz(a, t0);
                        self.bin(o, ty, a, b)
                    };
                    return self.close(end, E::new(ty, S(v)));
                }
                match self.lk(ty) {
                    Lt::Array(el, n)
                        if self.on() && {
                            let sl = self.mkslice(el);
                            self.own_prim(sl, name) != Ty::NONE
                        } =>
                    {
                        let v = self.addr_of(e);
                        let S(p) = v else { self.err("unsized value") };
                        if self.incl {
                            self.note_all(p, 0, ty);
                        }
                        let ty = self.mkslice(el);
                        e = E::new(ty, F(p, self.len_val(n)));
                        continue;
                    }
                    _ => break,
                }
            }
            let (kd, inner) = self.der(ty);
            if kd > MUTREF {
                if !plain && self.in_traits(name) {
                    return self.probe(e0, name, nt);
                }
                self.learn(inner);
                if self.is_var(inner) {
                    fail(nt, "type annotations needed");
                }
                break;
            }
            refs += 1;
            if refs > 3 && refs > self.g.limit() {
                fail(nt, format!("reached the recursion limit while auto-dereferencing `{}`", self.tn(inner)));
            }
            e = self.deref(e);
        }
        if self.learn(e.ty()) {
            return self.method(e0, name);
        }
        if plain || !self.in_traits(name) {
            if let Some(x) = self.over_deref(e) {
                return self.method_behind(x, name, e0, nt);
            }
        }
        if !plain && self.in_traits(name) {
            return self.probe(e0, name, nt);
        }
        self.untold(e.ty(), nt);
        self.no_method(e0, name, nt)
    }
    /// Is there an impl of `Deref` for `adt`, with whatever arguments?
    #[cold]
    pub(super) fn derefs(&self, adt: &Adt) -> bool {
        let (g, deref) = (self.g, self.lang_tr(La::DEREF));
        g.impls_of(deref)
            .into_iter()
            .map(|i| &g.timpls[i])
            .any(|im| !im.args.is_local() && g.adt(g.trargs(im.tr, &im.args)[0]).is_some_and(|x| x.tok == adt.tok))
    }
    /// If struct or enum `ty` has no `name` with any arguments, rustc writes it with its parameters: `S<T>`.
    #[cold]
    pub(super) fn unapplied(&self, ty: Ty, name: u32) -> Option<String> {
        let (g, a) = (self.g, self.adt_of(ty)?);
        let a = &g.adts[a];
        if a.gt == 0 && a.lt == 0 || g.names.get(Owner::of_type(a.ty), name).val.is_some() {
            return None;
        }
        let derefs = self.derefs(a);
        let path = g.trimmed_path(a.ty.def());
        (!derefs).then(|| format!("{path}<{}>", crate::wording::param_names(g, a.gt | a.lt).join(", ")))
    }
    /// Method `name` of `x`, which `e` derefs to and which has none itself.
    #[inline(never)]
    fn method_behind(&mut self, x: E, name: u32, e: E, tk: u32) -> E {
        guard(|| self.method(x, name)).unwrap_or_else(|error| self.none_behind(e, name, tk, error))
    }
    /// What `e` derefs to gave `error`: if that is that it has no method `name`, that is told of `e`.
    #[cold]
    fn none_behind(&mut self, e: E, name: u32, tk: u32, error: CompileError) -> ! {
        if error.tok == tk && (error.has_code("E0599") || error.has_code("E0689")) {
            self.no_method(e, name, tk);
        }
        error.raise()
    }
    /// The one candidate `x` of type `ty`, if no method of a trait can come before it when it is called for a value of
    /// type `t`: then `probe` need not look. Else 0. Its name is that of a method of a trait too, perhaps of one of
    /// core of which the program knows nothing.
    pub(super) fn at_once(&mut self, x: Def, t: Ty, ty: Ty, name: u32, nt: u32) -> Def {
        let g = self.g;
        if dk(x) == d::CANDS && g.cands[di(x)].next != 0 || g.ready.peek() < 3 || self.dynamic(ty) {
            return Def::NONE;
        }
        let x = if dk(x) == d::CANDS {
            self.pick(x, ty, nt)
        } else {
            if !g.sigs.peek() && dk(x) == d::FN {
                crate::ceval::early_sig(g, FnId::of(x));
            }
            x
        };
        if dk(x) != d::FN {
            return Def::NONE;
        }
        let f = &g.fns[FnId::of(x)];
        if !f.has_self || g.odd_self(f) || !self.reaches(f, ty) {
            return Def::NONE;
        }
        let by = g.by(f);
        let c = self.sh(t);
        let kd = if mods(c) == 0 {
            0
        } else {
            let (kd, i) = self.der(c);
            if kd > MUTREF {
                return Def::NONE;
            }
            if self.sh(i) != ty {
                return Def::NONE;
            }
            kd
        };
        if by == kd {
            return x;
        }
        if kd != 0 {
            return Def::NONE;
        }
        // Methods that take less than this one come first.
        if g.crowded(name) {
            return Def::NONE;
        }
        let mut l = self.named_here(name);
        while let Some((_, m)) = l.next(g) {
            if dk(m) != d::FN {
                continue;
            }
            let f = &g.fns[FnId::of(m)];
            if f.has_self {
                let rm = mods(g.first_param(f));
                if rm == 0 || rm != by && by == MUTREF {
                    return Def::NONE;
                }
            }
        }
        x
    }
    /// Is `len` of the array type `ty` the one of slices? The traits of core have no such method for arrays.
    fn array_len(&self, ty: Ty) -> bool {
        let g = self.g;
        if !self.env.is_empty() || !matches!(self.lk(ty), Lt::Array(..)) {
            return false;
        }
        let mut l = self.named_here(s::LEN);
        while let Some((tr, _)) = l.next(g) {
            if !g.in_core(g.traits[tr].module) {
                return false;
            }
        }
        true
    }
    /// Has a trait that this code could name an item `name`?
    #[inline]
    pub(super) fn in_traits(&self, name: u32) -> bool {
        self.g.in_traits(name) || self.g.tsym.row(name as usize).get() != 0 && self.of_lib()
    }
    /// Method lookup when a trait has a method of this name: SPEC 6.6 with 11.3.
    #[inline(never)]
    pub(super) fn probe(&mut self, e0: E, name: u32, nt: u32) -> E {
        let mut e = e0;
        let odd = self.g.marks_of(name) & ODD != 0;
        let mut cp = false;
        if !self.divs.is_empty() {
            let mut t = self.sh(e.ty());
            while mods(t) != 0 {
                t = self.deref_ty(t).1;
                t = self.sh(t);
            }
            self.diverges(t);
        }
        loop {
            self.learn(e.ty());
            let c = self.sh(e.ty());
            e.set_ty(c);
            if self.is_var(c) {
                // The value of what never returns, of which nothing else is known.
                if self.divs.iter().any(|d| self.sh(*d) == c) {
                    self.unify(c, t::NEVER);
                    continue;
                }
                fail(nt, "type annotations needed");
            }
            if self.dynamic(c) {
                self.know_dyn(c);
            }
            if mods(c) != 0 {
                let (kd, i) = self.der(c);
                if self.dynamic(i) {
                    self.know_dyn(i);
                }
                // Before any trait is tried: `x.as_ref().len()` is that of slices, not of `ExactSizeIterator`.
                self.learn(i);
                if kd >= CPTR && self.is_var(i) {
                    fail(nt, "type annotations needed");
                }
            }
            for adj in [0, REF, MUTREF] {
                if cp && adj != 0 {
                    break;
                }
                // The types `Self` may be, each with the kind of receiver that fits this step.
                let mut ways = [(c, adj), (Ty::NONE, 0)];
                if adj != 0 {
                    ways[1] = (self.ptr_to(c, adj), 0);
                } else if mods(c) != 0 {
                    let (kd, i) = self.der(c);
                    if kd <= MUTREF {
                        ways[1] = (self.sh(i), kd);
                    }
                }
                for (x, rm) in ways {
                    if x != Ty::NONE && self.has_inherent(x, name, rm) {
                        if self.dynamic(x) && self.of_object(x, name, rm) {
                            fail(nt, "multiple applicable items in scope");
                        }
                        self.plain = true;
                        if self.tl_on {
                            self.tl_way(e0.ty(), e.ty());
                        }
                        return self.method(e, name);
                    }
                }
                if odd {
                    if let Some((f, x)) = self.odd_method(c, adj, name, nt, true) {
                        if self.tl_on {
                            self.tl_recv(adj, e0, e.typed(c));
                        }
                        let e = self.receiver(e, c, adj);
                        return self.odd_call(f, x, e, nt);
                    }
                }
                let mut hit = None;
                for env in [true, false] {
                    for (x, rm) in ways {
                        if x == Ty::NONE {
                            continue;
                        }
                        let mut l = self.named(name, x);
                        while let Some((tr, m)) = l.next(self.g) {
                            if dk(m) != d::FN || is_fn_trait(tr) && !self.fn_methods() {
                                continue;
                            }
                            if !self.g.sigs.peek() {
                                crate::ceval::early_sig(self.g, FnId::of(m));
                            }
                            let f = &self.g.fns[FnId::of(m)];
                            if !f.has_self
                                || mods(self.g.first_param(f)) != rm
                                || odd && self.g.odd_self(f)
                                || adj | rm == 0 && tr == self.lang_tr(La::INTO_ITER) && self.by_ref_before(x, nt)
                                || !self.applies(tr, x, env)
                            {
                                continue;
                            }
                            if self.passed_over(FnId::of(m), name, x) {
                                continue;
                            }
                            if let Some((old, old_x)) = hit {
                                let o = self.g.fns[old].of_trait().unwrap_or(COPY);
                                if o == tr && !env {
                                    continue;
                                }
                                if self.shadows(tr, o) {
                                    hit = Some((FnId::of(m), x));
                                } else if !self.shadows(o, tr) && self.has_impl(tr, x) {
                                    if !self.has_impl(o, old_x) {
                                        hit = Some((FnId::of(m), x));
                                        continue;
                                    }
                                    fail(nt, "multiple applicable items in scope");
                                }
                                continue;
                            }
                            hit = Some((FnId::of(m), x));
                        }
                    }
                    // What bounds say of a parameter goes before all else, but not what they say of an associated or
                    // opaque type.
                    if hit.is_some_and(|h| {
                        !self.g.is_proj(h.1)
                            && !(h.1.is_local() && mods(h.1) == 0 && matches!(self.lk(h.1), Lt::Opq(..)))
                    }) {
                        break;
                    }
                }
                if hit.is_none() && odd {
                    if let Some((f, x)) = self.odd_method(c, adj, name, nt, false) {
                        if self.tl_on {
                            self.tl_recv(adj, e0, e.typed(c));
                        }
                        let e = self.receiver(e, c, adj);
                        return self.odd_call(f, x, e, nt);
                    }
                    // `*mut T` will do for `*const T`.
                    if adj == 0 && mods(c) != 0 && self.der(c).0 == MPTR {
                        let i = self.der(c).1;
                        let k = self.ptr_to(i, CPTR);
                        if let Some((f, x)) = self
                            .odd_method(k, 0, name, nt, true)
                            .or_else(|| self.odd_method(k, 0, name, nt, false))
                        {
                            let e = self.rv(e).typed(k);
                            return self.odd_call(f, x, e, nt);
                        }
                    }
                }
                let Some((f, x)) = hit else { continue };
                let fun = &self.g.fns[f];
                if fun.inl & crate::collect::NEWFN != 0 {
                    self.using(f.def(), nt);
                }
                if fun.vis != 0 {
                    self.see_sig(f, nt);
                }
                if self.ltat != 0 {
                    self.lifes_given(fun, true);
                }
                let (f0, (f, gv)) = (
                    f,
                    match self.direct(f, x) {
                        Some(f) => (f, 0),
                        None => {
                            let gv = self.fresh_on(x, fun.np as u32);
                            self.bind_targs(nt, fun, gv);
                            (f, gv)
                        }
                    },
                );
                let r = self.receiver(e, c, adj);
                if self.tl_on {
                    self.tl_recv(adj, e0, e.typed(c));
                }
                if nt == self.smut && adj != 0 {
                    self.static_lent(nt - 2, adj == MUTREF);
                }
                let base = self.args.len();
                if self.unsz && adj == 0 && self.sizeless(r.ty()) {
                    self.push_unsized(r, r.ty());
                } else if self.cls(r.ty()) == Cls::Agg {
                    let d = self.memlocal(r.ty());
                    self.put(d, r);
                    self.push_mem(d.p, r.ty());
                } else {
                    let r = self.rv(r);
                    self.push_arg(r);
                }
                let r = self.call(f, base, 1, ND, gv, Ty::NONE);
                if fun.home.as_trait().is_some_and(|tr| is_fn_trait(tr)) && f == f0 {
                    self.fn_tuple(gv, nt);
                }
                return r;
            }
            if mods(c) != 0 {
                let (kd, i) = self.der(c);
                // `*mut T` will do for `*const T`, as it is and not by a reference to it.
                if kd == MPTR {
                    let t = self.ptr_to(i, CPTR);
                    e = self.rv(e).typed(t);
                    cp = true;
                    continue;
                }
                if kd > MUTREF {
                    break;
                }
                e = self.deref(e);
                continue;
            }
            if let Some(x) = self.over_deref(e) {
                e = x;
                continue;
            }
            let Lt::Array(el, n) = self.lk(c) else { break };
            let S(p) = self.addr_of(e) else { break };
            if self.incl {
                self.note_all(p, 0, c);
            }
            e = E::new(self.mkslice(el), F(p, self.len_val(n)));
        }
        self.untold(e0.ty(), nt);
        self.untold(e.ty(), nt);
        self.no_method(e0, name, nt)
    }
    /// Does `.into_iter()` at `tk` not know that `x` is an iterator by value, as that came later: for arrays in 2021,
    /// for boxed slices in 2024?
    #[cold]
    fn by_ref_before(&self, x: Ty, tk: u32) -> bool {
        let ed = self.g.edition_of(tk);
        match self.lk_any(x) {
            Lt::Array(..) => ed < "2021",
            Lt::App(a, s) => {
                self.g.is_lang(a, La::BOX) && ed < "2024" && {
                    let t = self.telem(s, 0);
                    mods(t) == 0 && matches!(self.lk_any(t), Lt::Slice(_))
                }
            }
            _ => false,
        }
    }
    /// The place `e` of type `c`, or if `adj` says so a reference to it.
    #[inline]
    pub(super) fn receiver(&mut self, e: E, c: Ty, adj: u32) -> E {
        if adj == 0 {
            return e;
        }
        let e = if adj == MUTREF { self.own(e) } else { self.fixed(e) };
        if self.pk {
            self.aligned(e);
        }
        let v = self.addr_of(e);
        if self.cmode {
            self.brief(e, v, adj == MUTREF);
        }
        if self.incl {
            self.note_ref(v, adj, e.ty());
        }
        let v = if self.cmode && adj == REF {
            self.not_written(v, e.ty())
        } else {
            v
        };
        E::new(self.ptr_to(c, adj), v)
    }
    /// The fn of an impl that a call of trait fn `f` on known type `x` means, if neither has other parameters: an
    /// ordinary call then.
    #[inline(never)]
    pub(super) fn direct(&self, f: FnId, x: Ty) -> Option<FnId> {
        let g = self.g;
        let fun = &g.fns[f];
        let x = self.sh(x);
        if fun.np != 1
            || fun.nb != 0
            || fun.home.as_trait().is_none_or(|tr| tr < NBT)
            || !self.conc(x)
            || g.ready.peek() < 2
            || !self.targs.is_empty()
            || !self.tq.is_empty()
        {
            return None;
        }
        let s = g.select(fun.home.expect_trait(), x, 0)?;
        let m = g.iitems[(g.timpls[s.im].items + f.behind(g.traits[fun.home.expect_trait()].f0)) as usize].def();
        (m.is_some() && g.fns[FnId::of(m)].np == 0).then(|| FnId::of(m))
    }
    /// What inherent impls of core on type `ty`, which is not nominal, are entered under, if one has `name`.
    pub(crate) fn own_prim(&self, ty: Ty, name: u32) -> Ty {
        if self.g.marks_of(name) & 2 == 0 {
            Ty::NONE
        } else {
            match self.own_prim1(ty, name) {
                o if o != Ty::NONE && self.g.unseen.name && self.unseen(o, name) => Ty::NONE,
                o => o,
            }
        }
    }
    /// Is what `o` has as `name` of a crate that this one, with `#![no_std]`, does not see?
    #[cold]
    pub(super) fn unseen(&self, o: Ty, name: u32) -> bool {
        let (g, u) = (self.g, *self.g.unseen);
        let far = |x: Def| {
            let r = g.crate_of(match dk(x) {
                d::FN => g.fns[FnId::of(x)].module,
                d::CONST => g.consts[ConstId::of(x)].module,
                _ => return false,
            });
            r == u.alloc && !g.allocs.load(std::sync::atomic::Ordering::Relaxed)
                || r == u.std && !g.std.load(std::sync::atomic::Ordering::Relaxed)
        };
        let x = self.assoc(o, name);
        if !g.own(self.p) {
            return false;
        }
        if dk(x) != d::CANDS {
            return far(x);
        }
        let mut c = di(x);
        loop {
            let y = g.cands[c];
            if !far(y.def) {
                return false;
            }
            if y.next == 0 {
                return true;
            }
            c = y.next as usize - 1;
        }
    }
    #[cold]
    #[inline(never)]
    fn own_prim1(&self, ty: Ty, name: u32) -> Ty {
        let o = if mods(ty) != 0 {
            match self.der(ty).0 {
                CPTR => t::PARAM0,
                MPTR => Ty::param(1),
                _ => return Ty::NONE,
            }
        } else if ty.is_prim() {
            ty
        } else {
            match self.lk(ty) {
                Lt::Slice(_) => t::NEVER,
                Lt::Array(..) => t::UNIT,
                Lt::Dyn(d, _, _) => self.g.dyn_owner(d),
                _ => return Ty::NONE,
            }
        };
        if !(is_int(ty) && matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG)) && self.assoc(o, name).is_some() {
            o
        } else {
            Ty::NONE
        }
    }
    /// Is `name` a safe builtin method of `x`?
    pub(super) fn has_builtin(&mut self, x: Ty, name: u32) -> bool {
        if !matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG) {
            return false;
        }
        let x = self.sh(x);
        self.adt_of(x).is_none()
            && !self.is_var(x)
            && (self.has_inherent(x, name, 0) || self.has_inherent(x, name, REF))
    }
    #[inline]
    pub(crate) fn passed_over(&self, f: FnId, name: u32, x: Ty) -> bool {
        f < self.g.base.fns && self.unstable(f) && self.outdone(name, x)
    }
    /// Has a trait in scope a fn `name` that may be used, so that an unstable one of another trait is passed over?
    #[cold]
    pub(super) fn outdone(&self, name: u32, x: Ty) -> bool {
        let mut l = self.named(name, x);
        while let Some((_, m)) = l.next(self.g) {
            if dk(m) == d::FN && !self.unstable(FnId::of(m)) {
                return true;
            }
        }
        false
    }
    #[inline]
    pub(super) fn unstable(&self, f: FnId) -> bool {
        if f >= self.g.base.fns || !self.newfn(f) {
            return false;
        }
        let ask = || crate::collect::is_unstable(self.g, f, self.p);
        // For the program's own code only the fn matters.
        if !self.g.own(self.p) {
            return ask();
        }
        !self.g.in_lib(self.module) && self.asked_once(f.bits(), UNSTABLE, ask)
    }
    /// An unstable fn or constant `x` of the library, where a trait may have an item of that name: that one goes first.
    #[inline]
    pub(super) fn yields_to(&self, x: Def, name: u32) -> bool {
        if dk(x) == d::CONST {
            return self.new_const(x, name);
        }
        dk(x) == d::FN && di(x) < self.g.base.fns.row() && self.in_traits(name) && self.unstable(FnId::of(x))
    }
    #[cold]
    pub(super) fn new_const(&self, x: Def, name: u32) -> bool {
        di(x) < self.g.base.consts.row()
            && self.in_traits(name)
            && !self.g.in_lib(self.module)
            && self.asked_once(x.bits(), NEWITEM, || crate::collect::unstable_item(self.g, x, self.p))
    }
    /// Does type `x` itself have method `name`, taking `self` as `rm` says (0 by value, else kind of reference)?
    pub(super) fn has_inherent(&mut self, x: Ty, name: u32, rm: u32) -> bool {
        if let (0, Some(a)) = (mods(x), self.adt_of(x)) {
            let mut f = self.assoc(self.g.adts[a].ty, name);
            if dk(f) == d::CANDS {
                f = self.pick(f, x, self.p);
            }
            if dk(f) != d::FN {
                return false;
            }
            // Alone, but for other arguments of the type.
            let of = self.g.fns[FnId::of(f)].self_ty;
            if of != x && !self.g.canon(of) && !self.may_be(of, x) {
                return false;
            }
            if !self.g.sigs.peek() {
                crate::ceval::early_sig(self.g, FnId::of(f));
            }
            let i = FnId::of(f);
            let f = &self.g.fns[i];
            if !self.g.canon(f.self_ty) && !self.may_be(f.self_ty, x) {
                return false;
            }
            return f.has_self
                && self.g.by(f) == rm
                && !self.g.odd_self(f)
                && self.g.sees(f.vis & !LEAK, self.module)
                && !self.unstable(i)
                && self.reaches(f, x);
        }
        if self.on() {
            let o = self.own_prim(x, name);
            if o != Ty::NONE {
                let mut f = self.assoc(o, name);
                if dk(f) == d::CANDS {
                    f = self.pick(f, x, self.p);
                }
                if dk(f) == d::FN {
                    if !self.g.sigs.peek() {
                        crate::ceval::early_sig(self.g, FnId::of(f));
                    }
                    let i = FnId::of(f);
                    let f = &self.g.fns[i];
                    // `as_flattened` is there for a `[[T; N]]` only, and a trait may have one for other slices.
                    if !self.may_be(f.self_ty, x) {
                        return false;
                    }
                    let asks = f.np != 0 && self.g.hasj(f.ret) && self.asks(f.ret);
                    return f.has_self
                        && self.g.by(f) == rm
                        && !self.g.odd_self(f)
                        && !self.unstable(i)
                        && (!asks || self.returns(f, x));
                }
            }
        }
        mods(x) == 0 && is_int(x) && rm == 0 && matches!(name, s::WADD | s::WSUB | s::WMUL | s::WNEG)
    }
    /// Both traits are here through `use m::*`, under the same name: is it `a` that has it?
    #[cold]
    #[inline(never)]
    pub(super) fn shadows(&self, a: TraitId, b: TraitId) -> bool {
        if a.min(b) < NBT {
            return false;
        }
        let n = self.g.traits[a].name;
        if a == b || n != self.g.traits[b].name {
            return false;
        }
        // To name it would be ambiguous, but here the first import counts.
        let mut m = self.module;
        loop {
            let r = self.g.lookup(m, n, 0);
            if r.is_some() {
                return r == mkdef(d::TRAIT, a.bits());
            }
            if !self.g.modules[m as usize].block {
                return false;
            }
            m = self.g.modules[m as usize].parent;
        }
    }
    /// May `x` implement trait `tr`, by a bound on it (`env`) or else by an impl of a trait in scope?
    /// Is trait `tr` in scope here, so that its methods can be called?
    pub(crate) fn is_in_scope(&mut self, tr: TraitId) -> bool {
        !((tr > CLONE || self.g.prel.peek() != 0 && self.g.prel_in(self.module) == NONE)
            && Some(tr) != self.own
            && (self.scoped(self.module, SCOPE | tr.bits(), 0).is_none()
                || self.g.modules[self.module as usize].globs != 0 && self.hidden(tr))
            && !self.by_alias(tr)
            && !self.implemented_around(tr))
    }
    pub(super) fn applies(&mut self, tr: TraitId, x: Ty, env: bool) -> bool {
        if env
            && !self
                .env
                .iter()
                .any(|b| b.tr == tr && self.same(self.trself(tr, b.args), x) == Answer::Yes)
        {
            return false;
        }
        // Bounds on a parameter bring its methods with them; those on other types do not.
        if (!env || !x.is_param() && !self.dynamic(x)) && !self.is_in_scope(tr) {
            return false;
        }
        if env {
            return !self.dynamic(x) || self.of_its_trait(tr, x);
        }
        if self.g.traits[tr].np == 1 && self.g.ready.peek() >= 2 && !self.coh {
            let x = self.sh(x);
            if self.conc(x) {
                return self.g.holds(tr.into(), x, 0);
            }
        }
        let (l, m, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        let a = self.fresh_on(x, self.g.traits[tr].np);
        let a = self.trref(tr, a);
        self.fuel = FUEL;
        // Only asked: nothing of it may stay in `pending`.
        let old = std::mem::replace(&mut self.spec, true);
        let r = match self.select(tr, a, 0) {
            Pick::No => false,
            Pick::Impl(i, gv) => self.told_by_bounds(i, gv, 0),
            _ => true,
        };
        self.spec = old;
        self.ltl.truncate(l);
        self.cut_lt(m);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        r
    }
    /// Impl `i` may be the one, with `gv`. Is that so still when `P: Deref<Target = A>` has told what `A` is, of which
    /// another bound asks something? The same then for the impls that those need.
    pub(super) fn told_by_bounds(&mut self, i: TImplId, gv: u32, depth: u32) -> bool {
        let g = self.g;
        let im = g.timpls[i];
        let l = g.bounds.slice(im.b0 as usize, im.nb as usize);
        let mut told = false;
        for b in l.iter().filter(|b| b.tr.as_item().is_some()) {
            let a = self.inst(b.args, gv);
            let (of, is) = self.pair(a);
            let is = self.sh(is);
            if !self.is_var(is) || self.norm(of, false).is_local() {
                continue;
            }
            let t = self.proj(b.tr.expect_item(), of, self.p);
            told |= self.unify(is, t);
        }
        l.iter().all(|b| {
            let a = self.inst(b.args, gv);
            if b.tr.as_operator().is_some() {
                return true;
            }
            if !b.tr.is_trait() || depth == 3 {
                return !told || self.may(b.tr, a, 1);
            }
            match self.select(b.tr.expect_trait(), a, 1) {
                Pick::No => false,
                Pick::Impl(i, gv) => self.told_by_bounds(i, gv, depth + 1),
                _ => true,
            }
        })
    }
    /// Is the item in the body of a fn of an impl of trait `tr`? Then the trait is in scope as in that fn itself,
    /// unless another impl is in between.
    #[cold]
    fn implemented_around(&self, tr: TraitId) -> bool {
        let g = self.g;
        // Whether this item is in an impl or a trait itself.
        let mut within = self.own.or(self.trown).is_some() || self.self_ty != Ty::NONE;
        let mut m = self.module;
        while !within && m != 0 && m != NONE {
            if !g.modules[m as usize].block {
                m = g.modules[m as usize].parent;
                continue;
            }
            let Some(f) = g.fn_around_block(m) else { return false };
            let around = &g.fns[f];
            if around.home.is_impl() {
                return g.timpls[around.home.expect_impl()].tr == tr;
            }
            within = !around.home.is_own() || around.self_ty != Ty::NONE;
            m = around.module;
        }
        false
    }
    /// Trait `tr` is in scope. Does it only come from globs, to a module that has something else of this name, itself
    /// or by an earlier glob?
    #[inline(never)]
    pub(super) fn hidden(&self, tr: TraitId) -> bool {
        let (g, n, mut m) = (self.g, self.g.traits[tr].name, self.module);
        let mut hid = false;
        loop {
            if g.names.get(m, SCOPE | tr.bits()).ty.is_some() {
                return false;
            }
            if g.modules[m as usize].globs != 0
                && g.lookup_globs::<false, false>(m, SCOPE | tr.bits(), 0, m).0 != Def::NONE
            {
                let own = g.names.get(m, n).ty;
                // It may come under another name, or as `_`.
                if own.is_none() {
                    if !g.outrun(m, tr) {
                        return false;
                    }
                } else if own == mkdef(d::TRAIT, tr.bits())
                    || dk(own) == d::IMPORT
                    || g.lookup_globs::<false, false>(m, n, 0, m).0 != mkdef(d::TRAIT, tr.bits())
                {
                    return false;
                }
                hid = true;
            }
            if !g.modules[m as usize].block {
                return hid;
            }
            m = g.modules[m as usize].parent;
        }
    }
    /// Is an alias in scope that stands for trait `tr`, among others?
    #[inline]
    fn by_alias(&self, tr: TraitId) -> bool {
        !self.g.stands.is_empty()
            && self
                .g
                .stands
                .iter()
                .any(|x| x.0 == tr && self.scoped(self.module, SCOPE | x.1.bits(), 0).is_some())
    }
}

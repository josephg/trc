//! Which method a name behind a dot is. What is then called is for call.rs.
use super::*;

impl<'g> Fx<'g> {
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
            Some(r) == u.alloc && !g.allocs.load(std::sync::atomic::Ordering::Relaxed)
                || Some(r) == u.std && !g.std.load(std::sync::atomic::Ordering::Relaxed)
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
        !self.g.in_lib(self.module) && self.asked_once(f.def(), UNSTABLE, ask)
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
                crate::decls::early_sig(self.g, FnId::of(f));
            }
            let i = FnId::of(f);
            let f = &self.g.fns[i];
            if !self.g.canon(f.self_ty) && !self.may_be(f.self_ty, x) {
                return false;
            }
            return f.has_self
                && self.g.by(f) == rm
                && !self.g.odd_self(f)
                && self.g.sees(f.vis.module(), self.module)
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
                        crate::decls::early_sig(self.g, FnId::of(f));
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
    /// May `x` implement trait `tr`, by a bound on it (`env`) or else by an impl of a trait in scope?
    /// Is trait `tr` in scope here, so that its methods can be called?
    pub(crate) fn is_in_scope(&mut self, tr: TraitId) -> bool {
        !((tr > CLONE || self.g.prel.peek().is_some() && self.g.prel_in(self.module).is_none())
            && Some(tr) != self.own
            && (self.scoped(self.module, SCOPE | tr.bits(), 0).is_none()
                || self.g.modules[self.module].globs != 0 && self.hidden(tr))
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
        let l = g.bounds.slice(im.b0, im.nb as usize);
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
        // Whether this item is in an impl or a trait itself.
        let within = self.own.or(self.trown).is_some() || self.self_ty != Ty::NONE;
        !within && self.g.trait_of_impl_around(self.module) == Some(tr)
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
            if g.modules[m].globs != 0 && g.lookup_globs::<false, false>(m, SCOPE | tr.bits(), 0, m).0 != Def::NONE {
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
            if !g.modules[m].block {
                return hid;
            }
            m = g.modules[m].parent;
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

impl G {
    /// The trait of the impl in whose fn `module` is, or a block with its items.
    #[cold]
    pub fn trait_of_impl_around(&self, module: ModId) -> Option<TraitId> {
        let mut m = module;
        while m != ModId::TOP {
            if !self.modules[m].block {
                m = self.modules[m].parent;
                continue;
            }
            let around = &self.fns[self.fn_around_block(m)?];
            if around.home.is_impl() {
                return Some(self.timpls[around.home.expect_impl()].tr);
            }
            if !around.home.is_own() || around.self_ty != Ty::NONE {
                return None;
            }
            m = around.module;
        }
        None
    }
}

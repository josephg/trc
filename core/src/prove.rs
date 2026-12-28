//! Does a type have a trait, by which impl, and what is an associated type then? What cannot be said yet waits and is
//! asked again. No code is made here.
use super::*;

impl<'g> Fx<'g> {
    // ---- associated types
    /// A global type, with its associated types replaced as far as the bounds in scope allow.
    pub fn nz(&mut self, t: Ty) -> Ty {
        if t == Ty::NONE || t.is_local() || !self.g.hasj(t) {
            return t;
        }
        let (gv, lv) = (self.ltl.len(), self.lt.len());
        let n = t::params();
        self.ltl.extend((0..n).map(|i| Ty::param(i)));
        let r = self.inst(t, gv as u32);
        let r = if r.is_local() { self.told_by_waiting(r) } else { r };
        // Bounds that name one another ask for this millions of times.
        if self.lt.len() == lv && self.ltl.len() == gv + n as usize {
            self.ltl.truncate(gv);
        }
        r
    }
    /// `t`, which came from a type without variables. One that is in it now is a parameter of an impl that only its
    /// bounds tell, as `T` in `impl<T, L: Deref<Target = N>, N: Number<Real = T>> Mul for Row<L> { type Output = T; }`.
    /// Some of these wait until another one is known, so they are asked again.
    #[cold]
    pub(super) fn told_by_waiting(&mut self, t: Ty) -> Ty {
        let known = self.norm(t, false);
        // Not while `poll` goes through the list. It may also come back here with the same type, if that is an opaque
        // one with itself in its bounds.
        if !known.is_local() || self.spec || self.pending.is_empty() || self.polls {
            return known;
        }
        self.poll(true);
        self.norm(t, false)
    }
    /// A trait applied to its own parameters.
    pub fn identity(&mut self, tr: TraitId) -> Ty {
        let np = self.g.traits[tr].np;
        if np == 1 {
            t::PARAM0
        } else {
            let l: Vec<Ty> = (0..np).map(|i| Ty::param(i)).collect();
            self.intern_tuple(&l)
        }
    }
    /// Associated type `sym` of the trait of `b` or a supertrait: (item, arguments of its trait).
    pub(super) fn sup_type(&mut self, b: Bound, sym: u32) -> Option<(ATyId, Ty)> {
        let g = self.g;
        if !b.tr.is_trait() {
            return None;
        }
        let e = g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
        if e.is_some() {
            return Some((ATyId::of(e), b.args));
        }
        if g.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
            crate::decls::trait_bounds(g, b.tr.expect_trait());
        }
        let t = &g.traits[b.tr.expect_trait()];
        g.bounds.slice(t.b0 as usize, t.ns as usize).iter().find_map(|s| {
            if !s.tr.is_trait() {
                return None;
            }
            let args = if b.args == Ty::NONE {
                Ty::NONE
            } else {
                self.of_sup(b, s.args)
            };
            self.sup_type(Bound { tr: s.tr, args }, sym)
        })
    }
    /// `args`, of a bound of trait `b`, as they are for `b`.
    fn of_sup(&mut self, b: Bound, args: Ty) -> Ty {
        let g = self.g;
        if !b.args.is_local() {
            return g.subst(args, g.trargs(b.tr.expect_trait(), &b.args));
        }
        let l = if g.traits[b.tr.expect_trait()].np == 1 {
            vec![b.args]
        } else {
            self.elems(b.args)
        };
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        self.inst(args, gv)
    }
    /// Puts what trait aliases stand for in their place, for an object type.
    #[cold]
    #[inline(never)]
    pub(super) fn expand_aliases(&mut self, l: &mut Vec<Bound>, tk: u32) {
        let (g, mut i) = (self.g, 0);
        while i < l.len() {
            let b = l[i];
            if !b.tr.is_trait() || !g.traits[b.tr.expect_trait()].is_alias() {
                i += 1;
                continue;
            }
            if g.traits[b.tr.expect_trait()].state == BoundsAre::Unread {
                crate::decls::trait_bounds(g, b.tr.expect_trait());
            }
            let t = &g.traits[b.tr.expect_trait()];
            let me = |a: &Ty| g.occurs(*a, 0);
            if t.sized
                || g.bounds.slice(t.b0 as usize, t.ns as usize).iter().any(|s| {
                    if !s.tr.is_trait() {
                        me(&g.pair(s.args).1)
                    } else {
                        g.trargs(s.tr.expect_trait(), &s.args)[1..].iter().any(me)
                    }
                })
            {
                fail(tk, format!("the trait alias `{}` is not dyn compatible", g.name(t.name)));
            }
            l.remove(i);
            for (j, s) in g.bounds.slice(t.b0 as usize, t.ns as usize).iter().enumerate() {
                let args = self.of_sup(b, s.args);
                l.insert(i + j, Bound { tr: s.tr, args });
            }
        }
    }
    /// `ty::sym`, a type; `kwself`: `ty` was written `Self`.
    #[inline(never)]
    pub(super) fn assoc_ty(&mut self, ty: Ty, sym: u32, kwself: bool, tk: u32) -> Ty {
        let ty = self.sh(ty);
        // Bounds are read to find it, which are not of this type.
        let saying = self.trees.hush();
        self.trees.wanted = saying.on;
        let r = self.assoc_ty1(ty, sym, kwself, tk);
        self.trees.go_on(saying);
        r
    }
    fn assoc_ty1(&mut self, ty: Ty, sym: u32, kwself: bool, tk: u32) -> Ty {
        let marking = std::mem::take(&mut self.slo.own_args);
        let mut l: Vec<(ATyId, Ty)> = vec![];
        if self.dfl.0 != 0 {
            self.in_default(ty, sym, tk, &mut l);
        }
        if let Some(own) = self.own.filter(|_| kwself) {
            l.extend(self.sup_type(Bound { tr: own.into(), args: self.owna }, sym));
            if !l.is_empty() {
                if let Some(a) = self.adt_of(ty).filter(|a| self.g.adts[*a].is_enum()) {
                    if dk(self.g.names.get(Owner::of_type(self.g.adts[a].ty), sym).val) == d::VARIANT {
                        denied::found(
                            self.g,
                            tk,
                            crate::lint::l::ambiguous_associated_items,
                            "ambiguous associated item: a variant has this name too",
                        );
                    }
                }
            }
        }
        if l.is_empty() {
            if self.inbody {
                for i in 0..self.env.len() {
                    let b = self.env[i];
                    if b.tr.is_trait() && self.trself(b.tr.expect_trait(), b.args) == ty {
                        let e = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
                        if e.is_some() {
                            l.push((ATyId::of(e), b.args));
                        }
                    }
                }
            } else {
                self.anylf = false;
                self.scan(ty, sym, &mut l);
                if self.anylf {
                    self.anylf = false;
                    fail(tk, "cannot use the associated type of a trait with uninferred generic parameters");
                }
            }
        }
        l.sort_unstable();
        l.dedup();
        if l.len() > 1 && self.kb.1 != 0 {
            // Known bounds have what `<A as Tr>::Item` in their arguments is, those from the text the item itself.
            let mut seen = vec![];
            l.retain(|(it, a)| {
                let is = (*it, self.nz_or(*a));
                let new = !seen.contains(&is);
                seen.push(is);
                new
            });
        }
        self.slo.own_args = marking;
        match l[..] {
            [(it, a)] => {
                let a = self.own_args(it, a, tk);
                let r = self.proj(it, a, tk);
                self.slo.projected = Some((it, a));
                if self.trees.wanted {
                    self.trees.is(said::Of::Item { it, args: a });
                }
                self.nominal_ty = false;
                r
            }
            [] => {
                // `<T>::Name`: which trait is meant?
                let before = self.g.tok(tk - 2);
                if matches!(before.kind(), k::GT | k::SHR) && tk < crate::X0 {
                    let start = crate::spans::open_angle(self.g, tk - 2);
                    CompileError::new(start, "ambiguous associated type")
                        .with_code(223)
                        .marking(crate::marks::Extent::UpTo(tk + 1))
                        .raise();
                }
                fail(tk, format!("associated type `{}` not found for `{}`", self.g.name(sym), self.tn(ty)))
            }
            _ => fail(tk, format!("ambiguous associated type `{}` in bounds of `{}`", self.g.name(sym), self.tn(ty))),
        }
    }
    /// `T::sym` in the default of a type parameter: `T` stands for `ty` already, but its bounds are those in the list
    /// that the default is in, or in the `where` behind that.
    #[cold]
    fn in_default(&mut self, ty: Ty, sym: u32, tk: u32, l: &mut Vec<(ATyId, Ty)>) {
        let (g, (gt, _)) = (self.g, self.dfl);
        let end = g.skip_angles(gt);
        if !(gt..end).contains(&tk) || g.tok(tk - 1) != k::PATH || g.tok(tk - 2).kind() != k::IDENT {
            return;
        }
        let wh = if g.tok(end).kind() == k::LP {
            end
        } else {
            g.find_where(end)
        };
        let save = (self.trown, self.kb, self.supq, self.pl, self.wh, self.gat, self.dfl);
        (self.trown, self.kb, self.supq, self.pl, self.wh, self.gat, self.dfl) =
            (None, (0, 0), 0, gt, wh, 0, (0, g.tok(tk - 2).payload()));
        self.scan(ty, sym, l);
        (self.trown, self.kb, self.supq, self.pl, self.wh, self.gat, self.dfl) = save;
    }
    /// The associated type `it` of trait reference `args`.
    pub(super) fn proj(&mut self, it: ATyId, args: Ty, tk: u32) -> Ty {
        let g = self.g;
        // A constant in it was not evaluated: all is read again.
        if self.puts_off.constants() && self.deferred {
            return t::UNIT;
        }
        let a = self.norm(args, false);
        if g.opaque(it) {
            return self.opq(it, a);
        }
        if !self.inbody {
            return if a.is_local() {
                self.newvar(false)
            } else if g.hasp(a) || g.ready.peek() < 2 {
                g.intern(Tk::Proj(it, a))
            } else {
                self.proj_conc(it, a, tk)
            };
        }
        if self.conc(a) && g.ready.peek() >= 2 {
            return self.proj_conc(it, a, tk);
        }
        if let Some(t) = self.try_proj(it, a, tk) {
            return t;
        }
        // Asked before and still open: one variable stands for all of them, so that what one gets to know, the others
        // do.
        let known = self
            .pending
            .iter()
            .rev()
            .filter(|o| o.tr == Asks::item(it))
            .map(|o| self.pair(o.args));
        if let Some((_, t)) = known.into_iter().find(|(x, _)| self.same(*x, a) == Answer::Yes) {
            return t;
        }
        let v = self.newvar(false);
        if !self.spec {
            self.used = true;
            let args = self.tuple(&[a, v]);
            let watch = self.open_var(a);
            self.pending
                .push(Ob { tr: Asks::item(it), args, watch, tk: Written::at(tk), tried: 0 });
        }
        v
    }
    fn proj_conc(&mut self, it: ATyId, a: Ty, tk: u32) -> Ty {
        match self.g.try_proj(it, a) {
            Some(t) => {
                if self.g.hasj(t) {
                    self.nz(t)
                } else {
                    t
                }
            }
            None => self.noproj(it, a, tk),
        }
    }
    /// Nothing proves the trait that `it` belongs to.
    fn noproj(&mut self, it: ATyId, a: Ty, tk: u32) -> Ty {
        if self.spec {
            return self.newvar(false);
        }
        if self.missed != 0 && !a.is_local() {
            self.missed = 2;
            return self.g.intern(Tk::Proj(it, a));
        }
        let (whole, tr) = (a, self.g.trait_of(it));
        let a = self.own_split(it, a).0;
        // A bound that never holds may say so where it names a lifetime.
        let named = self
            .env
            .iter()
            .filter(|b| b.tr == Asks::item(it) && !b.args.is_local())
            .map(|b| self.pair(b.args))
            .find(|x| x.0 == whole);
        if let Some((_, value)) = named {
            return value;
        }
        if !a.is_local()
            && (self.env.iter().any(|b| b.tr == tr && b.args == a) || self.granted(tr, a) || self.g.projects(a, DEEP))
        {
            return self.g.intern(Tk::Proj(it, whole));
        }
        // `Self::X` in an impl whose own bounds hold only there: `impl<'a> Tr for W<'a> where &'a [u8]: Archive`.
        if Some(tr) == self.own && a == self.owna {
            return self.g.intern(Tk::Proj(it, whole));
        }
        // What traits say of their associated types is being assumed, one after the other: the bound that gives this
        // one may still wait for its turn (fearless_simd). The trait itself was checked, and `assume_only` puts in what
        // is told later.
        if self.said && !a.is_local() && !self.conc(a) {
            return self.g.intern(Tk::Proj(it, whole));
        }
        self.unproved(tr, a, Written::at(tk))
    }
    /// `T: Shl<i32, Output = T> + Shl<u32, Output = T>`: the result of an operator with a literal on the right is known
    /// before the type of that is.
    #[cold]
    #[inline(never)]
    pub(super) fn flows(&mut self, tr: TraitId, args: Ty) -> Option<(CloKind, Ty, Ty)> {
        let l = self.g.traits[tr].lang.get()?;
        if !matches!(l, La::FUTURE | La::ITERATOR | La::FUSED | La::COROUTINE | La::AITER) {
            return None;
        }
        let me = self.trself(tr, args);
        if mods(me) != 0 || me.is_local() {
            return None;
        }
        let (c, a) = self.g.coro(me)?;
        let (kind, params, ret) = if self.pclos.is_empty() {
            let x = &self.g.clos[c];
            let a = self.g.tuple_of(a);
            (x.kind.peek(), self.g.subst(x.params.peek(), a), self.g.subst(x.ret.peek(), a))
        } else {
            let x = self.clo_of(me);
            (x.kind, x.params, x.ret)
        };
        let of = G::flow_tr(kind);
        if of != l && !(kind == CloKind::Gen && l == La::FUSED) {
            return None;
        }
        Some((
            kind,
            if !kind.is_coroutine() {
                Ty::NONE
            } else {
                self.pair(params).1
            },
            ret,
        ))
    }
    fn agreed(&mut self, it: ATyId, tr: Asks, a: Ty) -> Option<Ty> {
        if ![La::SHL, La::SHR, La::ADD, La::SUB, La::MUL, La::DIV, La::REM, La::BITAND, La::BITOR, La::BITXOR]
            .iter()
            .any(|l| tr == self.lang_tr(*l))
        {
            return None;
        }
        let me = self.pair(a).0;
        if me.is_local() || mods(me) != 0 || !matches!(self.g.itself(me), Some(Tk::Param(_) | Tk::Proj(..))) {
            return None;
        }
        let mut r = None;
        for i in 0..self.env.len() {
            let b = self.env[i];
            if b.tr != tr || self.same(b.args, a) == Answer::No {
                continue;
            }
            let t = self.env.iter().find_map(|c| {
                if c.tr == Asks::item(it) {
                    let (x, t) = self.pair(c.args);
                    (x == b.args).then_some(t)
                } else {
                    None
                }
            })?;
            if t.is_local() || r.is_some_and(|r| r != t) {
                return None;
            }
            r = Some(t);
        }
        r
    }
    /// The operators that trait `tr` stands for, if it does so for what is at `tk`.
    #[cold]
    fn signs_of(&self, tr: TraitId, tk: u32) -> Option<std::ops::Range<u32>> {
        let g = self.g;
        let nth = |l: &[La]| l.iter().position(|x| g.lang_trait(*x) == Some(tr)).map(|i| i as u32);
        if let Some(i) = nth(&SIGNS) {
            Some(k::STAR + i..k::STAR + i + 1)
        } else if let Some(i) = nth(&ASSIGNS) {
            Some(k::MULEQ + i..k::MULEQ + i + 1)
        } else if nth(&[La::EQ]).is_some() {
            Some(k::EQEQ..k::NE + 1)
        } else if nth(&[La::PARTIAL_ORD]).is_some() && crate::spans::in_body(g, tk) {
            Some(k::LT..k::GE + 1)
        } else {
            None
        }
    }
    /// Where the operator of trait `tr` is whose right side ends at `tk`; `tk` if it is none.
    #[cold]
    pub(super) fn sign_at(&self, tr: TraitId, tk: u32) -> u32 {
        let g = self.g;
        let Some(signs) = self.signs_of(tr, tk) else { return tk };
        let (mut q, mut depth) = (tk, 0);
        while q > 1 {
            let t = g.tok(q);
            if matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC) {
                depth += 1;
            } else if crate::mac::opens(t) {
                if depth == 0 {
                    return tk;
                }
                depth -= 1;
            } else if matches!(t.kind(), k::EOF | 63) {
                return tk;
            } else if depth == 0 && q != tk && signs.contains(&t) {
                return q;
            } else if depth == 0 && matches!(t.kind(), k::SEMI | k::COMMA) {
                return tk;
            }
            q -= 1;
        }
        tk
    }
    #[cold]
    pub(super) fn unproved(&self, tr: TraitId, a: Ty, site: Written) -> ! {
        self.uncover_fn(a);
        if let Some(asker) = self.asker {
            self.unsatisfied_impl(asker, (tr, a), site.raised_at());
        }
        let g = self.g;
        // What the compiler makes has no text around it that tells more.
        let Some(tk) = site.token() else {
            if !a.is_local() {
                g.unmet(site, tr, a).raise();
            }
            let others = match self.lk_any(self.sh(a)) {
                Lt::Tuple(from) if g.traits[tr].np > 1 => {
                    (1..from.len()).map(|i| self.tn(self.telem(from, i))).collect()
                }
                _ => vec![],
            };
            g.unmet_error(site, tr, &self.tn(self.trself(tr, a)), &others).raise();
        };
        let tk = self.sign_at(tr, tk);
        let sign = crate::wording::operator(g, g.tok(tk)).filter(|_| {
            let signs = self.signs_of(tr, tk);
            signs.is_some_and(|signs| signs.contains(&g.tok(tk)))
        });
        let of_operand = tk;
        let tk = crate::spans::argument(g, tk, Some(tr.into()));
        if tr == FN || tr == FNMUT {
            self.wrong_kind(tr, self.trself(tr, a), tk);
        }
        let me = self.trself(tr, a);
        let is_derived = self.cur.is_some_and(|f| g.fns[f].derived());
        if tr == self.lang_tr(La::EQ) && sign.is_none() && is_derived && !self.implements_any(tr, me) {
            crate::wording::no_operator(g, tk, tr, "==", &self.tn(me), &[]).raise();
        }
        let index = |i: usize| match self.lk_any(self.sh(a)) {
            Lt::Tuple(from) if from.len() == 2 => Some(self.telem(from, i as u32)),
            _ => None,
        };
        let is_index = tr == self.lang_tr(La::INDEX) || g.name(g.traits[tr].name) == "SliceIndex";
        let bracket = if is_index {
            crate::spans::bracket_around(g, tk)
        } else {
            None
        };
        let is_text = |ty: Ty| {
            self.adt_of(ty).is_some_and(|x| {
                let x = &g.adts[x];
                g.in_lib(x.module) && matches!(g.name(x.name), "String" | "Vec")
            })
        };
        if let (Some(open), Some(by)) = (bracket, index(1)) {
            if tr == self.lang_tr(La::INDEX) && (is_text(me) || self.sh(me) == t::STR) {
                self.wrong_index(me, by, open + 1);
            }
            if g.name(g.traits[tr].name) == "SliceIndex" && g.in_lib(g.traits[tr].module) {
                self.wrong_index(by, me, open + 1);
            }
        }
        self.stricter(tr.into(), me, tk);
        self.not_changeable(tr, me, a, tk);
        self.wrong_arguments(tr.into(), a, tk);
        let operator = g.tok(tk - 1);
        if tr == self.lang_tr(La::NOT) && operator == k::BANG || tr == self.lang_tr(La::NEG) && operator == k::MINUS {
            self.no_unary(me, tk);
        }
        let operand = crate::spans::sign_before(g, of_operand);
        if tr == self.lang_tr(La::NOT) || tr == self.lang_tr(La::NEG) {
            if let Some(operand) = operand {
                self.no_unary(me, operand);
            }
        }
        if let (true, Some(added)) = (tr == self.lang_tr(La::ADD) || tr == self.lang_tr(La::ADD_A), index(1)) {
            if is_text(me) && self.tn(me) == "String" && g.tok(tk).kind() != k::IDENT {
                self.not_added(added, tk);
            }
        }
        if sign.is_none() {
            // A number of which no more is known has the type that it would get in the end.
            let settled = self.norm(a, true);
            let env: Vec<Bound> = self.env.iter().filter(|b| !b.args.is_local()).copied().collect();
            if !settled.is_local() && (!a.is_local() || g.lacks_within(tr, settled, &env)) {
                g.unmet_for(Written::at(tk), tr, settled, self.steps_of_proofs(), &env).raise();
            }
        }
        // The arguments of the trait, but not one that is `Self` by default.
        let others: Vec<Ty> = match self.lk_any(self.sh(a)) {
            Lt::Tuple(s) if g.traits[tr].np > 1 => (1..s.len()).map(|i| self.telem(s, i)).collect(),
            _ => vec![],
        };
        let others: Vec<String> = others.into_iter().map(|t| self.tn(t)).filter(|t| *t != self.tn(me)).collect();
        let tk = if sign.as_ref().is_some_and(|sign| sign.ends_with('=')) && matches!(g.tok(tk), k::MULEQ..=k::OREQ) {
            crate::attr::start_of(g, tk)
        } else {
            tk
        };
        // What is compared with a number must be the same, and with a `T: PartialEq`.
        let compares = tr == self.lang_tr(La::EQ) || tr == self.lang_tr(La::PARTIAL_ORD);
        // A type that can be compared with itself alone tells what the other one has to be.
        let compares_with_itself = || {
            let head = self.adt_of(self.sh(me)).map(|a| g.adts[a].ty)?;
            let mut impls = g.impls_for(tr, self.head(head), || None);
            impls.next(g)?;
            impls.next(g).is_none().then_some(())
        };
        let is_lent = |sign: u32| matches!(g.tok(crate::spans::left_operand(g, sign)), k::AND | k::ANDAND);
        if let (true, Some(_), [_]) = (compares, &sign, &others[..]) {
            if !is_lent(tk) && !self.tn(me).starts_with("Pin<") && compares_with_itself().is_some() {
                let right = match self.lk_any(self.sh(a)) {
                    Lt::Tuple(from) => self.telem(from, 1),
                    _ => me,
                };
                let mut e = self.unlike(0, me, right);
                e.tok = tk + 1;
                e.raise();
            }
        }
        if let (true, Some(_), [other]) =
            (compares && !me.is_local() && (self.prim(me) || self.says(tr.into(), me)), &sign, &others[..])
        {
            let mut e = match index(1) {
                Some(right) => self.unlike(0, me, right),
                None => mismatched(tk + 1, format!("expected `{}`, found `{other}`", self.tn(me))),
            };
            e.tok = tk + 1;
            e.raise();
        }
        if let (true, Some(_), Some(right)) = (compares, &sign, index(1)) {
            if let Some(e) = self.compares_reference(tk, tr, me, right) {
                self.with_impls(e).raise();
            }
        }
        if let Some(sign) = sign.filter(|_| !self.implements_any(tr, me)) {
            let e = crate::wording::no_operator(g, tk, tr, &sign, &self.tn(me), &others);
            let is_own = self.adt_of(self.sh(me)).is_some_and(|a| g.own(g.adts[a].tok));
            if compares && !is_own {
                self.with_missing_impl(e, tr, me).raise();
            }
            e.raise();
        }
        // `Vec<u8> == Vec<&str>`: it is `u8` that can't be compared.
        let settled = self.norm(a, true);
        if compares && !settled.is_local() {
            let env: Vec<Bound> = self.env.iter().filter(|b| !b.args.is_local()).copied().collect();
            if g.lacks_within(tr, settled, &env) {
                g.unmet_for(Written::at(tk), tr, settled, vec![], &env).raise();
            }
        }
        let e = self.with_impls(g.unmet_error(Written::at(tk), tr, &self.tn(me), &others));
        let known = self.norm(me, false);
        if !known.is_local() {
            e.about(known).raise()
        } else {
            e.raise()
        }
    }
    /// Fails if the fn whose parameters are at `sig` is that of an impl and asks more of `me` than that of the trait.
    #[cold]
    pub(super) fn stricter(&self, tr: Asks, me: Ty, sig: u32) {
        let g = self.g;
        let Some(f) = g.own_fns().map(|i| &g.fns[i]).find(|f| f.sig == sig) else {
            return;
        };
        let bounds = g.bounds.slice(f.b0 as usize, f.nb as usize);
        if f.sig == 0 || f.self_ty == Ty::NONE || !bounds.iter().any(|b| b.tr == tr) {
            return;
        }
        let real = if tr.is_trait() {
            tr
        } else {
            g.trait_of(tr.expect_item()).into()
        };
        if let Some(at) = crate::spans::own_bound(g, sig, g.traits[real.expect_trait()].name, &self.tn(me)) {
            CompileError::new(at, "impl has stricter requirements than trait")
                .with_code(276)
                .raise();
        }
    }
    /// Fails if trait `tr`, one of `Fn`, `FnMut` and `FnOnce`, does not hold as the parameters are of other types.
    #[cold]
    fn wrong_arguments(&self, tr: Asks, a: Ty, tk: u32) {
        if !matches!(tr.as_trait(), Some(FN | FNMUT | FNONCE)) {
            return;
        }
        let g = self.g;
        let me = self.sh(self.trself(tr.expect_trait(), a));
        let what = match self.tn(me).as_str() {
            name if name.starts_with("{closure") => "closure",
            name if name.starts_with("fn") => "function",
            _ => return,
        };
        // A closure is told of at what it is given to, one in a variable where that is.
        let mut at = tk;
        if what == "closure" && g.tok(tk).kind() != k::IDENT {
            let mut p = tk - 1;
            while !matches!(g.tok(p).kind(), k::LP | k::SEMI | k::LC | k::EOF) {
                p = if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC | k::NTC) {
                    crate::attr::open_of(g, p)
                } else {
                    p
                } - 1;
            }
            if g.tok(p).kind() == k::LP && g.tok(p - 1).kind() == k::IDENT {
                at = if g.tok(p - 2) == k::DOT {
                    p - 1
                } else {
                    crate::spans::path_start(g, p - 1)
                };
            }
        }
        CompileError::new(at, format!("type mismatch in {what} arguments"))
            .with_code(631)
            .raise()
    }
    /// Has the parameter `ty` a bound with trait `tr`?
    #[cold]
    pub(super) fn says(&self, tr: Asks, ty: Ty) -> bool {
        let g = self.g;
        if self.cur.is_none() {
            return false;
        }
        let f = &g.fns[self.cur.unwrap()];
        let bounds = g.bounds.slice(f.b0 as usize, f.nb as usize);
        bounds
            .iter()
            .any(|b| b.tr == tr && !b.args.is_local() && g.trargs(tr.expect_trait(), &b.args)[0] == ty)
    }
    /// Is there an impl of `tr` for types like `ty`, for any arguments of the trait?
    #[cold]
    pub(super) fn implements_any(&self, tr: TraitId, ty: Ty) -> bool {
        let g = self.g;
        let ty = self.sh(ty);
        let head = |t: Ty| g.adt(t).map_or(t, |a| a.ty);
        let own = self.adt_of(ty).map_or(ty, |a| g.adts[a].ty);
        let number = matches!(self.lk_any(ty), Lt::IntVar | Lt::FloatVar) && mods(ty) == 0;
        let list = |t: Ty| mods(t) == 0 && !t.is_local() && matches!(g.itself(t), Some(Tk::Array(..) | Tk::Slice(_)));
        number
            || self.says(tr.into(), ty)
            || g.impls_of(tr).into_iter().map(|i| &g.timpls[i]).any(|im| {
                !im.neg && !im.args.is_local() && {
                    let of = g.trargs(tr, &im.args)[0];
                    let (kind, inner) = if is_ptr(of) { g.deref(of) } else { (0, of) };
                    let (own_kind, own_inner) = if mods(ty) != 0 { self.der(ty) } else { (0, own) };
                    // `impl<T: ..> Tr for T` is for few, as fn pointers; `for &T` is for those whose `T` has it.
                    kind == own_kind
                        && if matches!(g.kind(inner), Tk::Param(_)) {
                            kind > MUTREF || kind != 0 && self.implements_any(tr, own_inner)
                        } else {
                            list(inner) && (list(own_inner) || matches!(self.lk_any(own_inner), Lt::Array(..)))
                                || self.is_tuple_like(inner, own_inner)
                                || head(inner) == self.adt_of(own_inner).map_or(own_inner, |a| g.adts[a].ty)
                        }
                        && self.parts_implement(tr, im, inner, if mods(ty) != 0 { own_inner } else { ty })
                }
            })
    }
    /// Fails if `ty`, a field of a type that derives `PartialEq`, can be compared with nothing: rustc finds that in the
    /// `==` that the derive makes. In an enum references are compared.
    #[cold]
    pub fn compared_by_derive(&self, ty: Ty, is_enum: bool, tk: u32) {
        let tr = self.lang_tr(La::EQ);
        if !self.implements_any(tr, ty) {
            let name = format!("{}{}", if is_enum { "&" } else { "" }, self.tn(ty));
            let e = crate::wording::no_operator(self.g, tk, tr, "==", &name, &[]).unlabelled();
            self.with_missing_impl(e, tr, ty).raise();
        }
    }
    /// `e`, that `ty` can't be compared, with the type of this program that lacks `tr`: `ty`, or what is in that.
    #[cold]
    fn with_missing_impl(&self, e: CompileError, tr: TraitId, ty: Ty) -> CompileError {
        let (g, ty) = (self.g, self.norm(ty, true));
        if ty.is_local() {
            return e;
        }
        let goal = g.innermost(tr, g.intern_tuple(&[ty, ty]), &[]).goal;
        match g
            .adt(g.trargs(goal.tr, &goal.args)[0])
            .filter(|of| of.is_written() && g.own(of.tok))
        {
            Some(of) => crate::fx::operands::with_missing_impl(g, e, tr, of, ""),
            None => e,
        }
    }
    /// `own` is like the type `of` that impl `im` of `tr` is for. Do its parts have an impl of the trait where that one
    /// asks for it?
    fn parts_implement(&self, tr: TraitId, im: &TImpl, of: Ty, own: Ty) -> bool {
        let g = self.g;
        let parts_of_impl: Vec<Ty> = match g.kind(of) {
            Tk::Tuple(parts) | Tk::App(_, parts) => g.list(parts).to_vec(),
            Tk::Array(part, _) | Tk::Slice(part) => vec![part],
            _ => return true,
        };
        let parts: Vec<Ty> = match self.lk_any(own) {
            Lt::Tuple(parts) | Lt::App(_, parts) => self.telems(parts).collect(),
            Lt::Array(part, _) | Lt::Slice(part) => vec![part],
            _ => return true,
        };
        let bounds = g.bounds.slice(im.b0 as usize, im.nb as usize);
        let asks = |part: Ty| bounds.iter().any(|b| b.tr == tr && g.bself(b) == part);
        let mut both = parts_of_impl.into_iter().zip(parts);
        both.all(|(part, own)| {
            // `impl PartialEq<ByteStr> for Vec<u8>` is for none but that.
            let is_other = !g.hasp(part) && !own.is_local() && part != own;
            !is_other && (!asks(part) || self.implements_any(tr, own))
        })
    }
    /// Is `own` a tuple of as many as the type `of` of an impl is?
    fn is_tuple_like(&self, of: Ty, own: Ty) -> bool {
        match (self.g.kind(of), self.lk_any(own)) {
            (Tk::Tuple(of), Lt::Tuple(own)) => of.len() == own.len(),
            _ => false,
        }
    }
    /// What bounds of the impl say that its parameter `t` is, without settling it: `I: Iterator<Item = &T>`.
    #[cold]
    pub(super) fn said_of(&mut self, im: &TImpl, gv: u32, t: Ty, tk: u32) -> Option<Ty> {
        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
            if b.tr.as_item().is_none() {
                continue;
            }
            let a = self.inst(b.args, gv);
            let (x, mut w) = self.pair(a);
            let x = self.norm(x, false);
            let Some(mut y) = self.try_proj(b.tr.expect_item(), x, tk) else {
                continue;
            };
            loop {
                let ((k, i), (l, j)) = (self.deref_ty(w), self.deref_ty(y));
                if k == 0 || k != l {
                    break;
                }
                (w, y) = (i, j);
            }
            if self.sh(w) == self.sh(t) && self.sh(y) != self.sh(t) {
                return Some(self.norm(y, false));
            }
        }
        None
    }
    /// `None`: inference must get further first.
    pub(super) fn try_proj(&mut self, it: ATyId, a: Ty, tk: u32) -> Option<Ty> {
        let g = self.g;
        let tr = g.trait_of(it);
        if self.projd > 256 {
            fail(tk, format!("overflow evaluating the requirement `{}`", g.brname(tr.into(), a)));
        }
        if !self.spec {
            self.fuel = FUEL;
        }
        // What was left open counts only while nothing is decided: whoever decides asks again, and that settles its
        // variable.
        if !self.spec || self.projd == 0 {
            while let Some(k) = self.loose.1.pop() {
                self.projs.remove(&k);
            }
        }
        let mut a = a;
        let (ta, own) = self.own_split(it, a);
        // Deep in others, as in `a.chain(b).chain(c)`: each asks twice for what is in it.
        let key = if self.projd != 0 && own.is_none() {
            let (mut k, mut top) = (vec![it.bits()], 0);
            // what a parameter is depends on the bounds, of which more may come
            let ok = self.spell(a, &mut k, &mut top);

            if top & PARAMS != 0 {
                k.push(self.env.len() as u32);
            }
            ok.then_some((k, top))
        } else {
            None
        };
        if let Some((k, t)) = key.as_ref().and_then(|k| Some((&k.0, self.projs.get(&k.0)?.0))) {
            // What depends on an open one is open, too.
            if self.loose.1.contains(k) {
                self.loose.0 += 1;
            }
            self.turned_up(t);
            return Some(t);
        }
        self.projd += 1;
        let p = self.select(tr, ta, self.projd);
        let key = if matches!(p, Pick::No) { None } else { key };
        let loose = self.loose.0;
        let r = match p {
            Pick::Builtin if it == OUTPUT => {
                let (f, l) = self.pair(a);
                let (_, p, r) = self.callable(f).unwrap();
                if !self.spec {
                    self.unify(p, l);
                }
                Some(r)
            }
            Pick::Builtin if let Some(l) = g.innate(tr) => self.innate_type(l, it, ta),
            Pick::Builtin if let Some((kind, r, ret)) = self.flows(tr, a) => {
                if kind.is_coroutine() {
                    let l = self.pair(a).1;
                    if !self.spec {
                        self.unify(r, l);
                    }
                }
                Some(if !kind.is_coroutine() {
                    ret
                } else {
                    let (y, r) = self.pair(ret);
                    if it == g.traits[tr].t0 {
                        y
                    } else {
                        r
                    }
                })
            }
            Pick::No | Pick::Builtin => Some(self.noproj(it, a, tk)),
            Pick::Maybe => {
                if own.is_none() {
                    self.agreed(it, tr.into(), a)
                } else {
                    None
                }
            }
            Pick::Env(i) => {
                if !self.spec {
                    let b = self.env[i].args;
                    self.unify(b, ta);
                    a = self.norm(a, false);
                }
                if own.is_some()
                    && a.is_local()
                    && !self.norm(ta, false).is_local()
                    && !self
                        .env
                        .iter()
                        .any(|b| b.tr == Asks::item(it) && self.same(self.pair(b.args).0, a) != Answer::No)
                {
                    Some(self.rigid(it, a))
                } else if a.is_local() {
                    self.bound_to(it, |s, x| s.same(x, a) == Answer::Yes)
                } else {
                    let hit = self.bound_to(it, |s, x| x == a || x.is_local() && s.same(x, a) == Answer::Yes);
                    Some(hit.unwrap_or_else(|| self.opaque(it, a)))
                }
            }
            Pick::Impl(i, gv) => {
                let im = g.timpls[i];
                if !self.spec {
                    let t = self.inst(im.args, gv);
                    if !self.unify(t, ta) {
                        self.unproved(tr, ta, Written::at(tk));
                    }
                }
                let k = g.iitem(it.def(), tr);
                let mut v = g.iitems[(im.items + k) as usize];
                let (mut im, mut gv) = (im, gv);
                if im.dfl | im.par.is_some() {
                    if let Some(p) = im.par.get().filter(|_| v.is_none()) {
                        let (p, w) = g.climb(p, k);
                        (im, v, gv) = (g.timpls[p], w, self.ltl.len() as u32);
                        self.room.ltl.resize(self.room.ltl.len() + im.np as usize, Ty::NONE);
                        let old = self.mrlx.replace(im.rlx);
                        self.mat(im.args, ta, gv);
                        self.mrlx = old;
                        for i in gv..gv + im.np {
                            if self.ltl[i as usize] == Ty::NONE {
                                let v = self.newvar(false);
                                self.ltl[i as usize] = v;
                            }
                        }
                    }
                    // Another impl may say otherwise for some of the types.
                    if g.is_default(&im, k) {
                        self.projd -= 1;
                        let a = self.norm(a, false);
                        return if a.is_local() {
                            None
                        } else if self.conc(a) {
                            g.try_proj(it, a)
                        } else {
                            Some(self.opaque(it, a))
                        };
                    }
                }
                if v.is_none() {
                    if g.skips(&im, k) {
                        fail(tk, "the size for values of type `Self` cannot be known at compilation time");
                    }
                    g.no_type(it, &im)
                }
                let gw = if let Some(o) = own {
                    self.with_own(gv, im.np, o)
                } else {
                    gv
                };
                // A parameter that only a bound of the impl settles; first if the type is one of what it stands for.
                let settle = |f: &mut Self| {
                    for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
                        if !b.tr.is_trait() {
                            let a = f.inst(b.args, gv);
                            f.oblige(b.tr, a, Written::at(tk));
                        }
                    }
                };
                let first = !self.spec
                    && g.hasj(v.ty())
                    && (gv..gv + im.np).any(|i| {
                        let t = self.ltl[i as usize];
                        self.norm(t, false).is_local()
                    });
                if first {
                    settle(self);
                }
                let mut t = self.inst(v.ty(), gw);
                if !first && self.norm(t, false).is_local() {
                    if !self.spec {
                        settle(self);
                    } else if self.is_var(t) {
                        t = self.said_of(&im, gv, t, tk).unwrap_or(t);
                    }
                }
                // Only a bound could settle it, and nobody has asked for that yet.
                if self.spec
                    && key.is_some()
                    && ((gv..gv + im.np).any(|i| {
                        let v = self.ltl[i as usize];
                        self.is_var(v) && self.occurs(self.sh(v), t) && !self.occurs(self.sh(v), ta)
                    }) || self.has_new(t, ta))
                {
                    self.loose.0 += 1;
                }
                Some(self.norm(t, false))
            }
        };
        self.projd -= 1;
        if let (Some(k), Some(t)) = (key, r) {
            let t = self.norm(t, false);
            let (k, mut top) = k;
            let had = top & PARAMS;
            if self.spell(t, &mut vec![], &mut top) && top & PARAMS == had {
                (self.projt, self.projp) = (self.projt.max(top & !PARAMS), self.projp || top & PARAMS != 0);
                self.used = true;
                if self.spec && self.loose.0 != loose {
                    self.loose.1.push(k.clone());
                }
                self.projs.insert(k, (t, top));
            }
        }
        if let Some(t) = r {
            self.turned_up(t);
        }
        r
    }
    /// What bounds in scope say that associated type `it` is. Those that are written go before what a trait says of its
    /// associated types.
    #[inline]
    fn bound_to(&self, it: ATyId, f: impl Fn(&Self, Ty) -> bool) -> Option<Ty> {
        let mut r = None;
        for (i, b) in self.env.iter().enumerate() {
            if b.tr != Asks::item(it) {
                continue;
            }
            let (x, t) = self.pair(b.args);
            if r.is_some() && self.saids.binary_search(&(i as u32)).is_ok() || !f(self, x) {
                continue;
            }
            if !self.saids.binary_search(&(i as u32)).is_ok() {
                return Some(t);
            }
            r = Some(t);
        }
        r
    }
    /// `G::innate_type` for associated type `it` of a type that is not known all through. `None`: not yet.
    #[cold]
    pub(super) fn innate_type(&mut self, la: La, it: ATyId, a: Ty) -> Option<Ty> {
        if self.conc(a) {
            return Some(self.g.innate_type(la, a));
        }
        let t = self.sh(a);
        if self.is_var(t) {
            return None;
        }
        let e = if mods(t) != 0 {
            t::U8
        } else if la == La::DISCR {
            if let Some(d) = self.adt_of(t) {
                let d = &self.g.adts[d];
                return Some(if !d.is_enum() {
                    t::U8
                } else if d.int_type().is_none() {
                    t::ISIZE
                } else {
                    d.int_type().unwrap()
                });
            }
            t
        } else {
            let mut e = self.end_var(t);
            while mods(e) == 0 && !e.is_local() && !e.is_prim() && self.g.tail(e) == OPEN_TAIL {
                e = self.g.tail_type(e);
            }
            e
        };
        if self.is_var(e) {
            return None;
        }
        if self.is_param(e) && (la == La::DISCR || self.may_open(e) || self.g.open_proj(e)) {
            let a = self.norm(e, false);
            return Some(self.opaque(it, a));
        }
        if la == La::DISCR {
            return Some(t::U8);
        }
        if e == t::STR || !self.unsized_(e) {
            return Some(if e == t::STR { t::USIZE } else { t::UNIT });
        }
        if self.dynamic(e) {
            let m = self.g.lang_adt(La::DYNMETA);
            if m.row() == 0 {
                self.err("unsupported: the metadata of a trait object: core has no `DynMetadata`");
            }
            return Some(self.apply(self.p, self.g.adts[m].ty, &[e]));
        }
        Some(t::USIZE)
    }
    /// An associated type that only an instance knows. What its trait says of it is assumed when it first turns up, but
    /// not for one that only another bound names: each of ndarray's `Dimension` brings ten more, and those ten each.
    pub(super) fn opaque(&mut self, it: ATyId, a: Ty) -> Ty {
        let t = self.g.intern(Tk::Proj(it, a));
        if !self.implying {
            self.know_proj(t);
        } else if !self.unasked.contains(&t) {
            self.unasked.push(t);
        }
        t
    }
    /// Something is asked about type `t`: if only a bound has named it until now, its own come into `env`.
    #[inline]
    pub(crate) fn ask_about(&mut self, t: Ty) {
        if !self.unasked.is_empty() && !t.is_local() && self.g.hasj(t) {
            self.know_unasked(t);
        }
    }
    #[cold]
    fn know_unasked(&mut self, t: Ty) {
        if !self.unasked.contains(&t) || self.seenp.contains(&t) {
            return;
        }
        // Whether `t` is known does not depend on what its bounds name.
        let missed = self.missed;
        self.know_proj(t);
        self.missed = missed;
    }
    /// An associated type is `t`. Where code meets it, not a bound, all may be asked about it and what is in it.
    #[inline]
    fn turned_up(&mut self, t: Ty) {
        if !self.implying && !self.unasked.is_empty() && !t.is_local() && self.g.hasj(t) {
            self.know_parts(t);
        }
    }
    #[cold]
    fn know_parts(&mut self, t: Ty) {
        for i in 0..self.unasked.len() {
            let x = self.unasked[i];
            if self.g.names_proj(t, &|part| part == x) {
                self.know_unasked(x);
            }
        }
    }
    /// Assumes what its trait says of the opaque associated type `t`.
    fn know_proj(&mut self, t: Ty) {
        let g = self.g;
        let Tk::Proj(it, a) = g.kind(t) else {
            return;
        };
        if (self.seenp.len() < 40 || self.nest < 2)
            && !self.seenp.contains(&t)
            && !g.projects(t, if self.said { DEEP } else { 64 })
        {
            self.seenp.push(t);
            self.nest += 1;
            let implying = std::mem::replace(&mut self.implying, true);
            let x = &g.atys[it];
            let (a, o) = g.own_split(it, a);
            let l = if o == t::UNIT {
                g.trargs(x.of.peek().expect_trait(), &a).to_vec()
            } else {
                [g.trargs(x.of.peek().expect_trait(), &a), g.tuple_of(o)].concat()
            };
            let old = std::mem::replace(&mut self.said, true);
            // First what its associated types are: supertraits may name them, and so on without end if they are not
            // known.
            for bind in [true, false] {
                for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    if (!b.tr.is_trait()) == bind {
                        let args = g.subst(b.args, &l);
                        self.assume(Bound { tr: b.tr, args });
                    }
                }
            }
            self.said = old;
            self.implying = implying;
            self.nest -= 1;
        }
    }
    /// The same, asked by itself.
    #[cold]
    pub(crate) fn may_implement(&mut self, tr: TraitId, args: Ty) -> bool {
        self.fuel = FUEL;
        self.may(tr.into(), args, 0)
    }
    /// Can `args: tr` be ruled out? Used on bounds of impls that are only considered.
    pub(super) fn may(&mut self, tr: Asks, args: Ty, depth: u32) -> bool {
        if tr.is_trait() {
            // Deep down the same questions come again and again, as with the numbers of typenum: what is known is
            // remembered.
            if depth > 2 && !self.coh && self.g.ready.peek() >= 2 {
                let a = self.norm(args, false);
                if self.conc(a) {
                    return self.g.holds(tr, a, 0)
                        || self.env.iter().any(|b| b.tr == tr && self.same(b.args, a) == Answer::Yes);
                }
            }
            if matches!(self.select(tr.expect_trait(), args, depth), Pick::No) {
                return false;
            }
            let t = self.g.traits[tr.expect_trait()];
            if !self.coh || t.ns == 0 {
                return true;
            }
            // An impl elsewhere would need those of the supertraits too.
            let args = self.sh(args);
            let gv = self.ltl.len() as u32;
            if t.np == 1 {
                self.ltl.push(args);
            } else {
                for i in 0..t.np {
                    let Lt::Tuple(s) = self.lk(args) else { unreachable!() };
                    let a = self.telem(s, i);
                    self.ltl.push(a);
                }
            }
            return self.g.bounds.slice(t.b0 as usize, t.ns as usize).iter().all(|b| {
                let a = self.inst(b.args, gv);
                self.may(b.tr, a, depth + 1)
            });
        }
        let (a, t) = self.pair(args);
        let a = self.norm(a, false);
        match self.try_proj(tr.expect_item(), a, self.p) {
            Some(x) => self.same(x, t) != Answer::No,
            None => true,
        }
    }
    pub(super) fn pair(&self, args: Ty) -> (Ty, Ty) {
        let args = self.sh(args);
        let Lt::Tuple(s) = self.lk(args) else { unreachable!() };
        (self.telem(s, 0), self.telem(s, 1))
    }
    /// Does a type contain itself? Nothing is of such a type.
    pub(super) fn endless(&self, t: Ty, depth: u32) -> bool {
        if depth > 40 {
            return true;
        }
        let t = self.sh(t);
        if !t.is_local() {
            return false;
        }
        if mods(t) != 0 {
            return self.endless(t.base(), depth + 1);
        }
        match self.lk(t) {
            Lt::Array(e, _)
            | Lt::Slice(e)
            | Lt::FnDef(_, e)
            | Lt::FnPtr(e, _)
            | Lt::Ptr(e)
            | Lt::Opq(_, e)
            | Lt::Dyn(_, e, _) => self.endless(e, depth + 1),
            Lt::Tuple(s) | Lt::App(_, s) => (0..s.len()).any(|i| self.endless(self.telem(s, i), depth + 1)),
            _ => false,
        }
    }
    /// Could both impls apply to one type?
    pub fn conflict(&mut self, a: &TImpl, b: &TImpl) -> bool {
        self.exact = true;
        let r = self.conflict1(a, b);
        self.exact = false;
        r
    }
    /// Is each type of impl `t` one of impl `p`, whichever lifetimes they bind?
    pub fn holds_all_of(&mut self, p: &TImpl, t: &TImpl) -> bool {
        self.reset();
        self.used = true;
        self.inbody = true;
        self.p = t.tok;
        let x = self.fresh(p.np);
        let s = self.inst(p.args, x);
        self.unify(s, t.args)
    }
    /// Are they only for different types because these bind other lifetimes?
    pub fn near(&mut self, a: &TImpl, b: &TImpl) -> bool {
        (self.g.marked(a.args) || self.g.marked(b.args)) && self.conflict1(a, b)
    }
    fn conflict1(&mut self, a: &TImpl, b: &TImpl) -> bool {
        self.reset();
        self.used = true;
        self.inbody = true;
        self.spec = true;
        self.coh = true;
        self.fuel = FUEL;
        self.p = a.tok;
        if self.g.aliased.load(std::sync::atomic::Ordering::Relaxed) {
            self.any_alias();
        }
        let (x, y) = (self.fresh(a.np), self.fresh(b.np));
        let (s, t) = (self.inst(a.args, x), self.inst(b.args, y));
        self.unify(s, t)
            && ![(a, x), (b, y)].iter().any(|(m, gv)| {
                (0..m.np).any(|i| {
                    let t = self.ltl[(gv + i) as usize];
                    (i > 63 || m.rlx >> i & 1 == 0) && self.unsized_(t) || self.endless(t, 0)
                })
            })
            && self.may_all_hold(&[(a, x), (b, y)])
            && {
                // Auto traits came last: they look into types that the other bounds may rule out.
                let l = [(a, x), (b, y)]
                    .iter()
                    .flat_map(|(m, gv)| {
                        self.g
                            .bounds
                            .slice(m.b0 as usize, m.nb as usize)
                            .iter()
                            .map(|b| (b.tr, b.args, *gv))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                let l = if self.hid.is_empty() {
                    l
                } else {
                    [l, self.alias_bounds().into_iter().map(|(tr, a)| (tr, a, NONE)).collect()].concat()
                };
                // With associated types in the heads the bounds are asked once more: only then it may be known what
                // these are, and with that what a parameter is.
                self.together(l.clone())
                    && (!(self.g.hasj(a.args) || self.g.hasj(b.args))
                        || self.still_same(a.args, x, b.args, y) && self.together(l))
            }
    }
    /// May each bound of these impls hold, whose parameters are from the given place on in `ltl`? Auto traits come
    /// last, as they look into types that the other bounds may rule out.
    fn may_all_hold(&mut self, impls: &[(&TImpl, u32); 2]) -> bool {
        // One bound may have no end while another one says no at once. So each gets a little first, and only those for
        // which that was not enough are asked again.
        const LITTLE: u32 = 200;
        let g = self.g;
        for auto in [false, true] {
            let mut hard = vec![];
            for (m, gv) in impls {
                for b in g.bounds.slice(m.b0 as usize, m.nb as usize) {
                    if g.is_auto(b.tr) != auto {
                        continue;
                    }
                    self.fuel = LITTLE;
                    let args = self.inst(b.args, *gv);
                    if !self.may(b.tr, args, 1) {
                        return false;
                    }
                    if self.fuel == 0 {
                        hard.push((b.tr, args));
                    }
                }
            }
            self.fuel = FUEL;
            if !hard.into_iter().all(|(tr, args)| self.may(tr, args, 1)) {
                return false;
            }
        }
        true
    }
    /// Are `a` and `b` the same now that more is known? They may be if one has no end.
    #[cold]
    fn still_same(&mut self, a: Ty, x: u32, b: Ty, y: u32) -> bool {
        guard(|| {
            let (s, t) = (self.inst(a, x), self.inst(b, y));
            self.unify(s, t)
        })
        .unwrap_or(true)
    }
    /// With `with_negative_coherence`: does a negative impl deny a bound of one of two impls, or what follows from it,
    /// for all types that both are for?
    #[cold]
    #[inline(never)]
    pub fn denied(&mut self, a: &TImpl, b: &TImpl) -> bool {
        let (g, a_, b_) = (self.g, a, b);
        if !g.feat(crate::mac::NEGCO) {
            return false;
        }
        self.reset();
        self.used = true;
        self.inbody = true;
        self.spec = true;
        self.fuel = FUEL;
        self.p = a.tok;
        let (x, y) = (self.fresh(a.np), self.fresh(b.np));
        let (s, t) = (self.inst(a.args, x), self.inst(b.args, y));
        if !self.unify(s, t) {
            return false;
        }
        // What is open is any type: a parameter, of which nothing is known.
        for (k, gv) in (x..x + a.np).chain(y..y + b.np).enumerate() {
            let t = self.ltl[gv as usize];
            if self.is_var(t) {
                self.unify(t, Ty::param(k as u32));
            }
        }
        // The bounds of an impl and what follows from them.
        let mut all = |m: &TImpl, gv: u32| {
            let mut l: Vec<Bound> = vec![];
            for b in g.bounds.slice(m.b0 as usize, m.nb as usize) {
                if b.tr.is_trait() {
                    let a = self.inst(b.args, gv);
                    let a = self.norm(a, false);
                    if !a.is_local() {
                        l.push(Bound { tr: b.tr, args: a });
                    }
                }
            }
            let mut i = 0;
            while i < l.len() && i < 1000 {
                let Bound { tr, args } = l[i];
                let (t, up) = (g.traits[tr.expect_trait()], g.trargs(tr.expect_trait(), &args).to_vec());
                for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
                    if b.tr.is_trait() {
                        let n = Bound { tr: b.tr, args: g.subst(b.args, &up) };
                        if !l.contains(&n) {
                            l.push(n);
                        }
                    }
                }
                i += 1;
            }
            l
        };
        let (l, m) = (all(a, x), all(b, y));
        let r = [(&l, &m), (&m, &l)].into_iter().any(|(env, l)| {
            self.cut_env(0);
            self.env.extend(env.iter().copied());
            l.iter().any(|b| {
                g.impls_of(b.tr.expect_trait()).into_iter().any(|j| {
                    let m = g.timpls[j];
                    m.neg
                        && self.is_for(&m, b.args, 0)
                        && !(g.head_lifes(m.tok) & 6 != 0 && (g.head_lifes(a_.tok) | g.head_lifes(b_.tok)) & 2 == 0)
                })
            })
        });
        r
    }
    /// The last word on a conflict: may all of these bounds hold together? Where one impl alone can prove a bound, its
    /// types are those of the impl.
    #[cold]
    #[inline(never)]
    pub(super) fn together(&mut self, mut todo: Vec<(Asks, Ty, u32)>) -> bool {
        for _ in 0..200 {
            let (mut on, mut left) = (false, vec![]);
            for (tr, raw, gv0) in todo {
                // An associated type in it may be known by now.
                let args = if gv0 == NONE { raw } else { self.inst(raw, gv0) };
                if !tr.is_trait() {
                    let (a, t) = self.pair(args);
                    let a = self.norm(a, false);
                    if let Some((im, gv, x)) = self.left_to_bounds(tr.expect_item(), a) {
                        if !self.unify(x, t) {
                            return false;
                        }
                        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
                            left.push((b.tr, b.args, gv));
                        }
                        on = true;
                        continue;
                    }
                    match self.try_proj(tr.expect_item(), a, self.p) {
                        Some(x) => {
                            if !self.unify(x, t) {
                                return false;
                            }
                            on = true;
                        }
                        None => left.push((tr, raw, gv0)),
                    }
                    continue;
                }
                let asked = tr.expect_trait();
                match self.select(asked, args, 1) {
                    Pick::No => return false,
                    Pick::Impl(i, gv) if self.knowable(asked, args) => {
                        let im = self.g.timpls[i];
                        let t = self.inst(im.args, gv);
                        if !self.unify(t, args) {
                            return false;
                        }
                        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
                            left.push((b.tr, b.args, gv));
                        }
                        on = true;
                    }
                    Pick::Maybe if gv0 != NONE && self.only_one(asked, raw, args) => {
                        on = true;
                        left.push((tr, raw, gv0));
                    }
                    Pick::Maybe | Pick::Impl(..) => left.push((tr, raw, gv0)),
                    _ => {}
                }
            }
            if !on || left.is_empty() {
                return true;
            }
            todo = left;
        }
        true
    }
    /// Finds a waiting bound for which only one impl is left if each is asked for all its bounds together, and gives it
    /// the types of that. Was there one?
    #[cold]
    #[inline(never)]
    pub(crate) fn settle_impls(&mut self) -> bool {
        for i in 0..self.pending.len() {
            let Ob { tr, args, tk, .. } = self.pending[i];
            if !tr.is_trait() || self.env.iter().any(|b| b.tr == tr && self.same(b.args, args) != Answer::No) {
                continue;
            }
            let me = self.trself(tr.expect_trait(), args);
            // For a type that nobody knows no impl is chosen, as with rustc, even if there is only one. Nor for an open
            // number, whose impls are those of many types: `head` names one of them.
            if self.is_var(me) || self.open_number(me) {
                continue;
            }
            let fit = self.fitting(tr.expect_trait(), args, Some(tk));
            if let [im] = fit[..] {
                if self.told_by_only(&im, args) {
                    return true;
                }
            }
        }
        false
    }
    /// Is `t` a number of which only that is known, or whether it is a float?
    pub(crate) fn open_number(&self, t: Ty) -> bool {
        let t = self.sh(t);
        t.is_local() && mods(t) == 0 && matches!(self.lk(t), Lt::IntVar | Lt::FloatVar)
    }
    /// `im` is the only impl that `args` may mean: takes its types. Is more known now?
    #[cold]
    pub(super) fn told_by_only(&mut self, im: &TImpl, args: Ty) -> bool {
        let note = self.note_links();
        let gv = self.ltl.len() as u32;
        self.told_by(im, args);
        self.items_told(im, args, gv);
        self.end_note(&note)
    }
    /// The bounds that wait for an associated type of `args`, for which only `im` is left, with its parameters from
    /// `gv` on: they get what `im` says.
    #[cold]
    fn items_told(&mut self, im: &TImpl, args: Ty, gv: u32) {
        let g = self.g;
        for i in 0..self.pending.len() {
            let Ob { tr, args: a, .. } = self.pending[i];
            if tr.as_item().is_none() {
                continue;
            }
            let it = tr.expect_item();
            if !g.atys[it].of.peek().is_trait(im.tr) {
                continue;
            }
            let (a, t) = self.pair(a);
            let (ta, own) = self.own_split(it, a);
            if own.is_some() || self.same(ta, args) != Answer::Yes {
                continue;
            }
            let v = g.iitems[(im.items + g.iitem(it.def(), im.tr)) as usize];
            if v.is_none() || g.is_default(im, g.iitem(it.def(), im.tr)) {
                continue;
            }
            let x = self.inst(v.ty(), gv);
            self.unify(x, t);
        }
    }
    /// Makes `args` a type that `im` is for. Do all its bounds hold then, once those on associated types and on
    /// parameters of an `Fn` have said what they can?
    #[cold]
    pub(super) fn told_by(&mut self, im: &TImpl, args: Ty) -> bool {
        let old = std::mem::replace(&mut self.spec, true);
        let ok = self
            .told_by_head(im, args)
            .is_some_and(|gv| self.items_say(im, gv) && self.may_hold(im, gv));
        self.spec = old;
        ok
    }
    /// The parameters of `im`, from where on in `ltl`, if it is for `args`.
    pub(crate) fn told_by_head(&mut self, im: &TImpl, args: Ty) -> Option<u32> {
        let gv = self.ltl.len() as u32;
        for _ in 0..im.np {
            let v = self.newvar(false);
            self.ltl.push(v);
        }
        let head = self.inst(im.args, gv);
        self.fuel = FUEL;
        self.unify(head, args).then_some(gv)
    }
    /// Takes what the bounds of `im` on associated types say. Do they fit?
    pub(crate) fn items_say(&mut self, im: &TImpl, gv: u32) -> bool {
        let bounds = self.g.bounds.slice(im.b0 as usize, im.nb as usize);
        bounds.iter().filter(|b| b.tr.as_item().is_some()).all(|b| {
            let a = self.inst(b.args, gv);
            let (a, t) = self.pair(a);
            let a = self.norm(a, false);
            if b.tr == Asks::item(OUTPUT) {
                let (f, l) = self.pair(a);
                return match self.callable(f) {
                    Some((_, p, r)) => self.unify(p, l) && self.unify(r, t),
                    None => true,
                };
            }
            match self.try_proj(b.tr.expect_item(), a, self.p) {
                Some(r) => self.unify(r, t),
                None => true,
            }
        })
    }
    pub(crate) fn may_hold(&mut self, im: &TImpl, gv: u32) -> bool {
        let bounds = self.g.bounds.slice(im.b0 as usize, im.nb as usize);
        bounds.iter().all(|b| {
            let a = self.inst(b.args, gv);
            self.may(b.tr, a, 0)
        })
    }
    /// Is each type that impl `a` is for also one of impl `b`?
    #[cold]
    pub fn specializes(&mut self, a: &TImpl, b: &TImpl) -> bool {
        self.enter_wf(a.b0, a.nb, None, a.tok);
        self.spec = true;
        self.fuel = FUEL;
        let t = self.nz(a.args);
        self.is_for(b, t, a.rlx)
    }
    /// What `min_specialization` asks of impl `a`, which specializes one or is for a trait that others may specialize
    /// on: whether it applies must not depend on lifetimes, which are not known when one is chosen. See rustc's
    /// `impl_wf_check/min_specialization.rs`.
    #[cold]
    pub fn applies_always(&mut self, a: &TImpl) {
        let g = self.g;
        self.enter_wf(a.b0, a.nb, None, a.tok);
        self.spec = true;
        self.fuel = FUEL;
        let args = self.nz(a.args);
        let b = a.par.get().map(|p| g.timpls[p]);
        let t = g.traits[a.tr];
        // The arguments of the impl above, but for those that an associated type of others tells.
        let mut up = g.trargs(a.tr, &args).to_vec();
        let (mut has, mut tells) = (vec![], false);
        if let Some(b) = &b {
            if (0..t.nf + t.nc + t.nt).all(|k| g.iitems[(a.items + k) as usize].is_none()) {
                fail(a.tok, "specialization impl does not specialize any associated items");
            }
            let gv = self.ltl.len() as u32;
            if !self.is_for(b, args, a.rlx) {
                return;
            }
            up = (gv..gv + b.np).map(|i| self.norm(self.ltl[i as usize], false)).collect();
            if up.iter().any(|t| t.is_local()) {
                return;
            }
            let l = g.bounds.slice(b.b0 as usize, b.nb as usize);
            has = l.iter().map(|x| Bound { tr: x.tr, args: g.subst(x.args, &up) }).collect();
            let (mut free, mut told) = (vec![], vec![]);
            for x in l.iter().filter(|x| !x.tr.is_trait()) {
                let (x, y) = g.pair(x.args);
                g.params_in(x, &mut free);
                let mut l = vec![];
                g.params_in(y, &mut l);
                told.extend(l.into_iter().filter(|p| !free.contains(p)));
            }
            for i in 0..up.len() {
                if told.contains(&(i as u32)) {
                    up[i] = t::UNIT;
                }
            }
            tells = !told.is_empty();
        }
        let mut l = vec![];
        for t in &up {
            g.params_in(*t, &mut l);
        }
        l.sort_unstable();
        if let Some(w) = l.windows(2).find(|w| w[0] == w[1]) {
            fail(a.tok, format!("specializing impl repeats parameter `{}`", g.tyname(Ty::param(w[0]))));
        }
        self.lifes_once(a, b.as_ref(), tells);
        let clause = |s: &mut Self, l: &[Bound]| {
            let mut l: Vec<Bound> = l.iter().map(|b| Bound { tr: b.tr, args: s.nz(b.args) }).collect();
            g.supers(&mut l);
            l
        };
        let own = clause(self, g.bounds.slice(a.b0 as usize, a.nb as usize));
        // What the types in the head need holds too.
        let mut l = g.trargs(a.tr, &args).to_vec();
        while let Some(t) = l.pop() {
            let t = t.base();
            if let Some(Tk::App(d, ..)) = g.itself(t) {
                let x = &g.adts[d];
                for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    has.push(Bound { tr: b.tr, args: g.subst(b.args, g.app_list(t)) });
                }
            }
            l.extend(g.parts_of(t));
        }
        has.extend(
            own.iter()
                .filter(|b| b.tr.is_trait() && g.traits[b.tr.expect_trait()].is_always()),
        );
        let has = clause(self, &has);
        // Constants are always `Copy`.
        let (mut q, mut vals) = (a.tok, vec![]);
        while g.tok(q) != kw(s::IMPL) {
            q -= 1;
        }
        if matches!(g.tok(q + 1), k::LT) {
            let mut i = 0;
            g.generics(q + 1, |_, at| {
                if g.tok(at - 1) == kw(s::CONST) {
                    vals.push(Ty::param(i));
                }
                i += 1;
            });
        }
        for b in own {
            if (b.tr == COPY || b.tr == CLONE) && vals.contains(&b.args) {
                continue;
            }
            let mut l = vec![];
            g.params_in(b.args, &mut l);
            if l.is_empty() || has.contains(&b) || b.tr.is_trait() && g.traits[b.tr.expect_trait()].is_mark() {
                continue;
            }
            if !b.tr.is_trait() {
                let (x, y) = g.pair(b.args);
                fail(
                    a.tok,
                    format!(
                        "cannot specialize on associated type `{} == {}`",
                        g.tyname(g.intern(Tk::Proj(b.tr.expect_item(), x))),
                        g.tyname(y)
                    ),
                );
            }
            fail(a.tok, format!("cannot specialize on trait `{}`", g.name(g.traits[b.tr.expect_trait()].name)));
        }
    }
    /// Types say nothing of lifetimes, so this looks at the text of the head: `'static`, or one twice, where the impl
    /// above does not have it. `tells`: an associated type tells parameters of that one, as in `I: Iterator<Item = &'a
    /// T>`; that may include the lifetime.
    fn lifes_once(&self, a: &TImpl, b: Option<&TImpl>, tells: bool) {
        let g = self.g;
        // An associated type in the bounds of `b` that tells a lifetime: the arguments of its trait do not count, since
        // they follow from the type.
        let told = b.is_some_and(|b| {
            let (mut q, mut eq) = (b.tok, false);
            loop {
                match g.tok(q).kind() {
                    k::LC | k::SEMI | k::EOF => return false,
                    k::EQ => eq = true,
                    k::COMMA => eq = false,
                    k::LIFE if eq => return true,
                    _ => {}
                }
                q += 1;
            }
        });
        let of = |im: &TImpl, told: bool| {
            let (mut q, mut own) = (im.tok, vec![]);
            while !matches!(g.tok(q), x if x == kw(s::IMPL)) {
                q -= 1;
                if g.tok(q).kind() == k::LIFE && matches!(g.tok(q - 1), k::LT | k::COMMA) {
                    own.push(g.tok(q));
                }
            }
            let (mut q, mut stat, mut twice, mut seen) = (im.tok, false, None, vec![]);
            if told {
                while g.tok(q) != kw(s::FOR) || g.tok(q + 1) == k::LT {
                    q += 1;
                }
            }
            while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) && g.tok(q) != kw(s::WHERE) {
                let t = g.tok(q);
                if t.kind() == k::LIFE {
                    if g.name(t.payload()).trim_start_matches('\'') == "static" {
                        stat = true;
                    }
                    if own.contains(&t) {
                        if seen.contains(&t) {
                            twice = Some(t);
                        }
                        seen.push(t);
                    }
                }
                q += 1;
            }
            (stat, twice)
        };
        let ((s, t), (s0, t0)) = (of(a, told), b.map_or((false, None), |b| of(b, told)));
        if s && !s0 {
            fail(a.tok, "cannot specialize on `'static` lifetime");
        }
        if let (Some(t), None, false) = (t, t0, tells) {
            fail(
                a.tok,
                format!("specializing impl repeats parameter `'{}`", g.name(t.payload()).trim_start_matches('\'')),
            );
        }
    }
    /// Is `b` an impl for `t`, without variables?
    #[cold]
    pub(super) fn is_for(&mut self, b: &TImpl, t: Ty, rlx: u64) -> bool {
        let gv = self.ltl.len() as u32;
        self.room.ltl.resize(self.room.ltl.len() + b.np as usize, Ty::NONE);
        let old = self.mrlx.replace(b.rlx);
        let fits = self.mat(b.args, t, gv) != Answer::No;
        self.mrlx = old;
        if !fits {
            return false;
        }
        if rlx != 0 && (0..b.np.min(64)).any(|i| b.rlx >> i & 1 == 0 && self.open_in(self.ltl[(gv + i) as usize], rlx))
        {
            return false;
        }
        for i in gv..gv + b.np {
            if self.ltl[i as usize] == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i as usize] = v;
            }
        }
        let l = self.g.bounds.slice(b.b0 as usize, b.nb as usize);
        // Associated types first, they say what the parameters are that are only in bounds.
        for x in l.iter().filter(|x| !x.tr.is_trait()) {
            let y = self.inst(x.args, gv);
            let (y, t) = self.pair(y);
            let y = self.norm(y, false);
            if let Some(u) = self.try_proj(x.tr.expect_item(), y, self.p) {
                if !self.unify(u, t) {
                    return false;
                }
            }
        }
        l.iter().filter(|x| x.tr.is_trait()).all(|x| {
            let y = self.inst(x.args, gv);
            self.may(x.tr, y, 1)
        })
    }
    /// Takes into scope the bound of trait `tr` in itself, and `l`. In a crate where all fns have `T: ComplexField` a
    /// thousand bounds follow from that one, so what came of a long list is kept for the next place that says the same
    /// with the same bounds in scope before.
    pub(super) fn gather(&mut self, tr: Option<TraitId>, l: &[Bound]) {
        use std::sync::atomic::Ordering;
        const LONG: usize = 64;
        let g = self.g;
        let steady = self.inbody && !self.spec && !self.said;
        let key = |env: &[Bound], saids: &[u32]| {
            let own = [tr.map_or(NONE, TraitId::bits), l.len() as u32];
            let bounds = l.iter().chain(env).flat_map(|b| [b.tr.bits(), b.args.bits()]);
            own.into_iter().chain(bounds).chain(saids.iter().copied()).collect::<Vec<u32>>()
        };
        // Most lists are short, and a key takes time: without a long one so far only what begins a scope is kept, and
        // that has its key made when it turns out to be long.
        let mut before = None;
        if steady && g.gathers.load(Ordering::Relaxed) {
            let key = key(&self.env, &self.saids);
            let known = g.gathered.read().unwrap().get(&key).cloned();
            if let Some(known) = known {
                self.env.clone_from(&known.0);
                self.saids.clone_from(&known.1);
                self.used = true;
                return;
            }
            before = Some(key);
        } else if steady && self.env.is_empty() {
            before = Some(vec![]);
        }
        let open = (self.lt.len(), self.pending.len());
        if let Some(tr) = tr {
            self.assume_self(tr);
        }
        self.assume_anew(l);
        let Some(mut before) = before.filter(|_| self.env.len() > LONG) else {
            return;
        };
        // Nothing may be left to find out, as that belongs to this fn.
        if open != (self.lt.len(), self.pending.len()) || self.env.iter().any(|b| b.args.is_local()) {
            return;
        }
        let all = std::sync::Arc::new((self.env.clone(), self.saids.clone()));
        if before.is_empty() {
            before = key(&[], &[]);
        }
        g.gathered.write().unwrap().insert(before, all);
        g.gathers.store(true, Ordering::Relaxed);
    }
    /// Has fn `f` a bound that never holds, as `where &'a mut (): Clone`? Then nobody can call it, and its body is not
    /// read.
    pub(super) fn vain(&mut self, f: &Func) -> bool {
        let g = self.g;
        g.bounds.slice(f.b0 as usize, f.nb as usize).iter().any(|b| {
            if !b.tr.is_trait() || b.args.is_local() {
                return false;
            }
            if b.tr == self.lang_tr(La::TSIZED) {
                return self.never_sized(b.args);
            }
            g.plain(b.args) && !g.hasj(b.args) && !g.holds(b.tr, b.args, 0)
        })
    }
    fn never_sized(&self, t: Ty) -> bool {
        mods(t) == 0 && matches!(self.g.itself(t), Some(Tk::Dyn(..) | Tk::Slice(_))) || t == t::STR
    }
    /// The body of fn `f`, that nobody can call, is of no use, but its types have to fit and its names to exist. With
    /// what it asks for beyond that a wrong error could come: the bound that never holds is taken for granted.
    #[cold]
    pub(super) fn misfit(&self, f: FnId) {
        let mut fx = Fx::new(self.g);
        fx.trial = true;
        if let Err(e) = crate::glob::guard(|| fx.func(f)) {
            let of_bounds = ["E0271", "E0277", "E0282", "E0283"].iter().any(|code| e.has_code(code));
            // An associated type that is left as it is written may be what is wanted: only that bound tells which it
            // is.
            let of_open_type = e.texts().any(|text| text.contains("associated type"));
            let of_no_code = |text: &str| {
                text.starts_with("cannot find macro `") || text.starts_with("in expressions, `_` can only")
            };
            if !of_bounds && !of_open_type && (e.code().is_some() || of_no_code(&e.msg)) {
                std::panic::resume_unwind(Box::new(e));
            }
            // It may be that this is no Rust at all.
            if e.code().is_none() {
                if let Some(e) = crate::mac::syntax::first(self.g) {
                    std::panic::resume_unwind(Box::new(e));
                }
            }
        }
    }
    /// What proves `args: tr`? Binds no inference variable; an impl's arguments are left in `ltl`.
    pub(super) fn select(&mut self, tr: TraitId, args: Ty, depth: u32) -> Pick {
        let r = self.select_any(tr, args, depth);
        if matches!(r, Pick::No) && self.g.traits[tr].is(La::UNSIZE) {
            if let Some(l) = self.tail_pair(args) {
                return self.select(tr, l, depth + 1);
            }
        }
        // `derive(PartialEq)` implements it.
        if matches!(r, Pick::No)
            && self.g.traits[tr].is(La::STRUCTEQ)
            && self.adt_of(args).is_some_and(|a| self.g.adts[a].der & 1 != 0)
        {
            return Pick::Builtin;
        }
        if matches!(r, Pick::No) && self.g.traits[tr].is(La::TRIVIAL) {
            return self.trivially_cloned(tr, args, depth);
        }
        if matches!(r, Pick::No) && self.g.traits[tr].is(La::TRANSMUTE) {
            let a = self.norm(args, false);
            return if self.conc(a) && self.g.transmutes(a) {
                Pick::Builtin
            } else if a.is_local() {
                Pick::Maybe
            } else {
                r
            };
        }
        if self.coh && matches!(r, Pick::No) && !self.knowable(tr, args) {
            return Pick::Maybe;
        }
        r
    }
    /// `G::trivially_cloned` for a type in this body, for which there is no impl.
    #[cold]
    pub(super) fn trivially_cloned(&mut self, tr: TraitId, t: Ty, depth: u32) -> Pick {
        let g = self.g;
        let t = self.sh(t);
        if mods(t) != 0 {
            return Pick::No;
        }
        let parts: Vec<Ty> = match self.lk_any(t) {
            Lt::FnDef(..) | Lt::FnPtr(_, _) => vec![],
            Lt::Tuple(s) => self.telems(s).collect(),
            _ if t == t::UNIT || self.adt_of(t).is_some_and(|a| g.derives_a_copy(a)) => vec![],
            _ if t.is_local() || g.coro(t).is_some() => return Pick::No,
            _ => match g.tys[t] {
                Tk::Closure(..) if !self.pclos.is_empty() => self.clo_of(t).caps.clone(),
                Tk::Closure(c, a) => {
                    let (c, a) = (&g.clos[c], g.tuple_of(a));
                    let captured = g.list(c.caps.peek());
                    captured.iter().map(|t| g.subst(*t, a)).collect()
                }
                _ => return Pick::No,
            },
        };
        let mut all = Pick::Builtin;
        for part in parts {
            match self.select(tr, part, depth + 1) {
                Pick::No => return Pick::No,
                Pick::Maybe => all = Pick::Maybe,
                Pick::Builtin | Pick::Env(_) | Pick::Impl(..) => {}
            }
        }
        all
    }
    /// `S<.. T ..>: Unsize<S<.. U ..>>`, where the last field ends in that parameter, follows from `T: Unsize<U>`.
    #[cold]
    fn tail_pair(&mut self, args: Ty) -> Option<Ty> {
        let (a, b) = self.pair(args);
        let (a, b) = (self.sh(a), self.sh(b));
        if (mods(a) | mods(b)) != 0 {
            return None;
        }
        let (Lt::App(d, s), Lt::App(e, z)) = (self.lk_any(a), self.lk_any(b)) else {
            return None;
        };
        let i = self.g.adts[d].tail.param_number();
        if d != e || i >= s.len() || self.g.adts[d].is_enum() {
            return None;
        }
        for j in 0..s.len() {
            if j != i && self.same(self.telem(s, j), self.telem(z, j)) != Answer::Yes {
                return None;
            }
        }
        let l = [self.telem(s, i), self.telem(z, i)];
        Some(self.tuple(&l))
    }
    /// May another crate not add an impl for `args: tr`? As in rustc, one that uses this crate could for a type of its
    /// own, also behind references; and one that this crate uses could for its traits, `Copy` and `Clone` among them,
    /// and types that are not this crate's.
    pub(super) fn knowable(&self, tr: TraitId, args: Ty) -> bool {
        let peel = |mut t: Ty| loop {
            let (k, i) = self.deref_ty(t);
            t = if k != 0 && k <= MUTREF {
                i
            } else {
                let u = self.sh(t);
                match self.lk_any(u) {
                    Lt::App(a, s) if self.g.funda(a) && a < self.g.base.adts => self.telem(s, 0),
                    _ => return u,
                }
            };
        };
        let own = |t: Ty| {
            let t = peel(t);
            self.adt_of(t).is_some_and(|a| a >= self.g.base.adts)
                || matches!(self.lk_any(t), Lt::Dyn(d, _, _)
                    if self.g.shape(d).0.is_some_and(|tr| tr >= self.g.base.traits))
        };
        if tr <= CLONE {
            return own(args);
        }
        if tr <= FN || self.g.fn_ptr_trait(tr) || self.g.innate(tr).is_some() {
            return true;
        } // no other impls can come up: they are `#[fundamental]`
          // `dyn A: Unsize<dyn B>` holds without an impl.
        if self.g.traits[tr].is(La::UNSIZE) {
            return false;
        }
        // The crate of the trait may add one unless a type of this crate is there.
        let old = tr < self.g.base.traits;
        if self.g.traits[tr].np == 1 {
            return if old { own(args) } else { !self.is_var(peel(args)) };
        }
        let a = self.sh(args);
        let Lt::Tuple(s) = self.lk(a) else { unreachable!() };
        (0..s.len()).all(|i| !self.is_var(peel(self.telem(s, i))))
            && (!old || (0..s.len()).any(|i| own(self.telem(s, i))))
    }
    fn select_any(&mut self, tr: TraitId, args: Ty, depth: u32) -> Pick {
        let g = self.g;
        let me = self.trself(tr, args);
        if self.is_var(me) {
            return Pick::Maybe;
        }
        let opq = self.opqs && matches!(self.lk_any(me), Lt::Opq(..));
        if opq {
            self.know(me);
        }
        if self.dynamic(me) {
            self.know_dyn(me);
        }
        self.ask_about(me);
        let (mut n, mut hit) = (0, Pick::No);
        for i in 0..self.env.len() {
            if self.env[i].tr == tr {
                match self.same(self.env[i].args, args) {
                    Answer::No => {}
                    Answer::Yes => return Pick::Env(i),
                    // What is known of an opaque type is not known of the same fn's with other arguments.
                    Answer::Maybe if opq && self.same(self.trself(tr, self.env[i].args), me) != Answer::Yes => {}
                    // The same opaque type may be there twice, once with a variable that was solved since.
                    _ => {
                        if !matches!(hit, Pick::Env(j) if self.same(self.env[j].args, self.env[i].args) == Answer::Yes)
                        {
                            n += 1;
                            hit = Pick::Env(i);
                        }
                    }
                }
            }
        }
        if n > 1 && !self.saids.is_empty() {
            if let Some(i) = self.asked(tr, args) {
                return Pick::Env(i);
            }
        }
        if n != 0 {
            return if n == 1 { hit } else { Pick::Maybe };
        }
        if g.traits[tr].lang.is_some() && mods(me) == 0 && !me.is_local() {
            if let Some((kind, r, _)) = self.flows(tr, args) {
                return if kind.is_coroutine() && {
                    let l = self.pair(args).1;
                    self.same(r, l) == Answer::No
                } {
                    Pick::No
                } else {
                    Pick::Builtin
                };
            }
        }
        if tr <= FN && !(tr <= CLONE && g.hc.peek() && self.by_hand(tr, me)) {
            return if tr <= CLONE {
                match self.builtin(tr, me) {
                    Answer::No => Pick::No,
                    Answer::Maybe => Pick::Maybe,
                    _ => Pick::Builtin,
                }
            } else {
                match self.fn_sel(tr, me, args) {
                    Pick::No if self.may_impl_fn(me) => self.select_impl(tr.into(), args, me, depth),
                    p => p,
                }
            };
        }
        if g.is_auto(tr) {
            match self.auto(tr, args) {
                Answer::No => return Pick::No,
                Answer::Maybe => return Pick::Maybe,
                _ => {}
            }
            let left = LEFT.take();
            if left.is_empty() {
                return Pick::Builtin;
            }
            if left != [(tr, self.norm(args, false))] {
                return Pick::Maybe;
            }
        }
        // With much open at each step (`U336: Sub<?N>` of typenum) there is no end to it in time: then what was only
        // asked is not ruled out.
        if self.fuel == 0 && self.spec && depth > 0 && depth <= g.deep() {
            let a = self.norm(args, false);
            return if self.conc(a) && g.ready.peek() >= 2 && !self.coh && !g.holds(tr.into(), a, 0) {
                Pick::No
            } else {
                Pick::Maybe
            };
        }
        if depth > g.deep() || self.fuel == 0 {
            let a = self.norm(args, false);
            self.err(format!("overflow evaluating the requirement `{}`", g.brname(tr.into(), a)));
        }
        self.fuel -= 1;
        // A goal that comes up again while it is being tried says nothing new.
        if let Some(k) = self.goals.iter().position(|x| {
            x.0 == tr
                && if !args.is_local() {
                    x.1 == args
                } else {
                    self.alike(x.1, args, &mut vec![])
                }
        }) {
            return if self.goals[k..].iter().all(|x| g.coind(x.0)) {
                Pick::Builtin
            } else if !args.is_local() {
                Pick::No
            } else {
                Pick::Maybe
            };
        }
        self.goals.push((tr, args));
        let r = self.select_impl(tr.into(), args, me, depth);
        self.goals.pop();
        r
    }
    /// Are two types equal but for the names of variables? `m` pairs those seen.
    pub(super) fn alike(&self, a: Ty, b: Ty, m: &mut Vec<(Ty, Ty)>) -> bool {
        let (a, b) = (self.sh(a), self.sh(b));
        if !Ty::any_local([a, b]) {
            return a == b;
        }
        if mods(a) != 0 && mods(b) != 0 {
            let ((ka, ia), (kb, ib)) = (self.der(a), self.der(b));
            return ka == kb && self.alike(ia, ib, m);
        }
        if mods(a) | mods(b) != 0 {
            return false;
        }
        let mut list = |s: Elems, u: Elems| (0..s.len()).all(|i| self.alike(self.telem(s, i), self.telem(u, i), m));
        match (self.lk(a), self.lk(b)) {
            (Lt::Var, Lt::Var) | (Lt::IntVar, Lt::IntVar) | (Lt::FloatVar, Lt::FloatVar) => {
                for x in m.iter() {
                    if x.0 == a || x.1 == b {
                        return *x == (a, b);
                    }
                }
                m.push((a, b));
                true
            }
            (Lt::Array(x, n), Lt::Array(y, k)) => {
                (n == k || n.ty().zip(k.ty()).is_some_and(|(n, k)| self.alike(n, k, m))) && self.alike(x, y, m)
            }
            (Lt::Slice(x), Lt::Slice(y)) | (Lt::FnPtr(x, _), Lt::FnPtr(y, _)) => self.alike(x, y, m),
            (Lt::FnDef(f, x), Lt::FnDef(h, y)) => f == h && self.alike(x, y, m),
            (Lt::Opq(f, x), Lt::Opq(h, y)) => f == h && self.alike(x, y, m),
            (Lt::Dyn(f, x, _), Lt::Dyn(h, y, _)) => f == h && self.alike(x, y, m),
            (Lt::App(d, s), Lt::App(e, u)) => d == e && list(s, u),
            (Lt::Tuple(s), Lt::Tuple(u)) => s.len() == u.len() && list(s, u),
            _ => false,
        }
    }
    /// `G::head` of `t`; of a variable for numbers the first of their types.
    pub(super) fn head(&self, t: Ty) -> u32 {
        let g = self.g;
        if mods(t) != 0 {
            g.head(t::UNIT.with_pointer(mods(t))) // what it leads to says nothing more
        } else if !t.is_local() {
            g.head(t)
        } else {
            match self.lk(t) {
                Lt::App(a, ..) => g.adts[a].ty.bits(),
                Lt::Tuple(l) => 1 << 24 | l.len(),
                Lt::Array(..) => 1 << 25,
                Lt::Slice(_) => 1 << 25 | 1,
                Lt::FnPtr(_, _) => 1 << 25 | 9,
                Lt::FnDef(..) => 1 << 25 | 10,
                Lt::Dyn(..) => 1 << 25 | 11,
                Lt::Opq(..) => ANY,
                Lt::FloatVar => t::F32.bits(),
                _ => t::I128.bits(),
            }
        }
    }
    /// The items of traits called `name`: all, or if they are very many those that type `x` may have.
    #[inline]
    pub(super) fn named(&self, name: u32, x: Ty) -> Named {
        if self.g.crowded(name) {
            self.named_for(name, x)
        } else {
            self.named_here(name)
        }
    }
    /// Those that this code can name, and maybe others.
    #[inline]
    pub(super) fn named_here(&self, name: u32) -> Named {
        if self.of_lib() {
            self.g.named(name)
        } else {
            self.g.named_outside(name)
        }
    }
    #[cold]
    #[inline(never)]
    pub(super) fn named_for(&self, name: u32, x: Ty) -> Named {
        let g = self.g;
        let x = self.sh(x);
        let l = if g.is_dyn(x) && g.plain(x) {
            g.dyn_bounds(x)
        } else {
            &[]
        };
        // Variables and opaque types may have more than is known here, and before all impls are read one might be
        // missed.
        if g.ready.peek() < 3
            || self.coh
            || mods(x) == 0
                && matches!(self.lk(x), Lt::Var | Lt::IntVar | Lt::FloatVar | Lt::Opq(..) | Lt::Dyn(..))
                && l.is_empty()
        {
            return g.named(name);
        }
        g.named_for(name, self.head(x), self.env.iter().chain(l))
    }
    /// `G::second`, if that is known.
    #[cold]
    pub(super) fn second(&self, tr: TraitId, args: Ty) -> Option<u32> {
        let me = self.trself(tr, args);
        let mut t = if mods(me) != 0 {
            me
        } else if self.g.traits[tr].np > 1 {
            self.pair(args).1
        } else {
            match self.lk(me) {
                Lt::App(_, s) | Lt::Tuple(s) if s.len() != 0 => self.telem(s, 0),
                Lt::Array(e, _) | Lt::Slice(e) => e,
                _ => return Some(ANY),
            }
        };
        loop {
            t = self.sh(t);
            if mods(t) == 0 {
                break;
            }
            t = self.der(t).1;
        }
        (!matches!(self.lk(t), Lt::Var | Lt::IntVar | Lt::FloatVar | Lt::Opq(..))).then(|| self.head(t))
    }
    /// The impl of `tr` for `args`, types without variables, and what its parameters are, also those that only its
    /// bounds tell.
    #[cold]
    pub(crate) fn impl_for(&mut self, tr: Asks, args: Ty) -> Option<(TImplId, Vec<Ty>)> {
        let Pick::Impl(i, gv) = self.select(tr.expect_trait(), args, 0) else {
            return None;
        };
        let g = self.g;
        let im = g.timpls[i];
        for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
            if b.tr.as_item().is_none() {
                continue;
            }
            let l = self.inst(b.args, gv);
            let (of, is) = self.pair(l);
            let t = self.proj(b.tr.expect_item(), of, self.p);
            self.unify(is, t);
        }
        let l: Vec<Ty> = (gv..gv + im.np).map(|i| self.norm(self.ltl[i as usize], true)).collect();
        l.iter().all(|t| *t != Ty::NONE && !t.is_local()).then_some((i, l))
    }
    fn select_impl(&mut self, tr: Asks, args: Ty, me: Ty, depth: u32) -> Pick {
        let g = self.g;
        let (mut n, mut hit) = (0, Pick::No);
        let known = (self.env.len(), self.seenp.len());
        // An integer variable may be any integer type, one of floats either.
        let num = if me.is_local() && mods(me) == 0 {
            match self.lk(me) {
                Lt::IntVar => t::U128.bits(),
                Lt::FloatVar => t::F128.bits(),
                _ => 0,
            }
        } else {
            0
        };
        let h = self.head(me);
        let last = if num != 0 { num } else { h };
        for h in (h..=last).chain((h != ANY).then_some(ANY)) {
            let mut l = g.impls_for(tr.expect_trait(), h, || self.second(tr.expect_trait(), args));
            while let Some((c, im)) = l.next(g) {
                let (gv, lv) = (self.ltl.len() as u32, self.lt.len());
                self.room.ltl.resize(self.room.ltl.len() + im.np as usize, Ty::NONE);
                let old = self.mrlx.replace(im.rlx);
                let mut ok = self.mat(im.args, args, gv) != Answer::No;
                self.mrlx = old;
                if ok {
                    for i in gv..gv + im.np {
                        if self.ltl[i as usize] == Ty::NONE {
                            let v = self.newvar(false);
                            self.ltl[i as usize] = v;
                        }
                    }
                    let asy = self.async_fns(tr);
                    let lend = std::mem::replace(&mut self.lend_ok, asy);
                    let old = std::mem::replace(&mut self.spec, true);
                    ok = g.bounds.slice(im.b0 as usize, im.nb as usize).iter().all(|b| {
                        let a = self.inst(b.args, gv);
                        self.may(b.tr, a, depth + 1)
                    });
                    // `mat` takes `<T as Tr>::A` in the header for anything.
                    if ok && g.hasj(im.args) {
                        let a = self.inst(im.args, gv);
                        ok = self.same(a, args) != Answer::No;
                    }
                    (self.spec, self.lend_ok) = (old, lend);
                }
                if ok && n != 0 {
                    // Of several the one that specializes the others: like rustc even if that settles a variable. With
                    // none it must be proved.
                    let Pick::Impl(p, pgv) = hit else { unreachable!() };
                    if g.traits[tr.expect_trait()].may_overlap() {
                        if self.norm(args, false).is_local() {
                            return Pick::Maybe;
                        }
                        self.ltl.truncate(gv as usize);
                        self.cut_lt(lv);
                        continue;
                    }
                    let down = g.descends(c, p);
                    if !down && !g.descends(p, c) {
                        return Pick::Maybe;
                    }
                    let a = self.norm(args, false);
                    let special = if down { im } else { g.timpls[p] };
                    // Unless what it asks of a variable is still open: `I: TrustedLen`.
                    if a.is_local()
                        && g.bounds.slice(special.b0 as usize, special.nb as usize).iter().any(|b| {
                            b.tr.is_trait() && b.tr != g.lang_tr(La::TSIZED) && {
                                let x = self.inst(b.args, if down { gv } else { pgv });
                                let me = self.trself(b.tr.expect_trait(), x);
                                self.is_var(me)
                            }
                        })
                    {
                        return Pick::Maybe;
                    }
                    let old = std::mem::replace(&mut self.spec, true);
                    let is = a.is_local() || self.is_for(&special, a, 0);
                    self.spec = old;
                    ok = down == is;
                }
                if ok {
                    n = 1;
                    hit = Pick::Impl(c, gv);
                } else {
                    self.ltl.truncate(gv as usize);
                    self.cut_lt(lv);
                    self.cut_env(known.0);
                    self.seenp.truncate(known.1);
                }
            }
        }
        hit
    }
    /// Of several in `env` that may be `args: tr` the only one that is a bound of the fn: it goes before what traits
    /// say of their types.
    #[cold]
    pub(super) fn asked(&self, tr: TraitId, args: Ty) -> Option<usize> {
        let mut l = (0..self.env.len()).filter(|i| {
            self.env[*i].tr == tr
                && self.saids.binary_search(&(*i as u32)).is_err()
                && self.same(self.env[*i].args, args) != Answer::No
        });
        l.next().filter(|_| l.next().is_none())
    }
    /// `G::auto` for a type in this body.
    #[cold]
    #[inline(never)]
    pub(super) fn auto(&self, tr: TraitId, t: Ty) -> Answer {
        // Is it a tuple? Of all others the answer is yes.
        if self.g.innate(tr) == Some(La::TUPLE) {
            let t = self.sh(t);
            if t.is_local() {
                return if mods(t) != 0 {
                    Answer::No
                } else {
                    match self.lk(t) {
                        Lt::Var => Answer::Maybe,
                        Lt::Tuple(..) => Answer::Yes,
                        _ => Answer::No,
                    }
                };
            }
        }
        // Of other types it is known early that they are none.
        if self.g.fn_ptr_trait(tr) && t.is_local() {
            let t = self.sh(t);
            if t.is_local() {
                return if mods(t) != 0 {
                    Answer::No
                } else {
                    match self.lk(t) {
                        Lt::Var => Answer::Maybe,
                        Lt::FnPtr(_, _) => Answer::Yes,
                        _ => Answer::No,
                    }
                };
            }
        }
        let t = self.norm(t, false);
        let list = |l: &[Ty]| l.iter().map(|t| self.norm(*t, false)).collect::<Vec<Ty>>();
        let parts = |t: Ty| {
            if self.pclos.is_empty() {
                None
            } else if let Some(Tk::Closure(c, _)) = self.g.itself(t) {
                self.pclos
                    .binary_search_by_key(&c, |x| x.id)
                    .ok()
                    .map(|i| list(&self.pclos[i].real))
            } else if self.g.plain(t) {
                None
            } else if let Some(x) = self.held.iter().find(|x| x.0 == t) {
                Some(list(&x.1))
            } else {
                self.unheld.borrow_mut().push(t);
                Some(vec![Ty::local(0)])
            }
        };
        LEFT.take();
        self.g.auto(tr, t, &self.env, &parts, &mut vec![])
    }
    /// The same; finds the fields of types with a closure of this body in them, which `G` does not know yet: they may
    /// name what it returns.
    pub(super) fn auto_in(&mut self, tr: TraitId, t: Ty) -> Answer {
        loop {
            self.unheld.get_mut().clear();
            let r = self.auto(tr, t);
            let l = std::mem::take(self.unheld.get_mut());
            if r == Answer::No || l.is_empty() {
                return r;
            }
            for t in l {
                if self.held.iter().any(|x| x.0 == t) {
                    continue;
                }
                let gv = self.app_args(t);
                let g = self.g;
                let a = self.adt_of(t).unwrap();
                crate::ceval::fields(g, a);
                let a = &g.adts[a];
                let vs: Vec<_> = if !a.is_enum() {
                    vec![(a.fields, a.nfields)]
                } else {
                    (a.variants..a.variants + a.nvariants)
                        .map(|v| (g.variants[v as usize].fields, g.variants[v as usize].nfields))
                        .collect()
                };
                let mut f = vec![];
                for (i, n) in vs {
                    for i in i..i + n {
                        f.push(self.inst(g.fields[i as usize].ty, gv));
                    }
                }
                self.held.push((t, f));
            }
        }
    }
    /// Is `tr` derived for `t`, and needs more than that its arguments have it?
    #[inline]
    fn asks_items(&self, tr: TraitId, t: Ty) -> bool {
        self.adt_of(t).is_some_and(|a| {
            let a = &self.g.adts[a];
            a.asks.len() != 0 && a.derive >> tr.bits() & 1 != 0
        })
    }
    /// `G::by_hand` with inference variables.
    pub(super) fn by_hand(&self, tr: TraitId, t: Ty) -> bool {
        let Some(a) = self.adt_of(t) else { return false };
        let d = self.g.adts[a].derive;
        d >> (HAND + tr.bits()) & 1 != 0
            && (d >> tr.bits() & 1 == 0 || {
                let Lt::App(_, s) = self.lk(t) else { return false };
                (0..s.len()).any(|i| {
                    let x = self.sh(self.telem(s, i));
                    x == t::STR || mods(x) == 0 && matches!(self.lk_any(x), Lt::Slice(_) | Lt::Dyn(..))
                })
            })
    }
    /// `G::builtin` with inference variables and parameters.
    pub fn builtin(&self, tr: TraitId, t: Ty) -> Answer {
        let t = self.sh(t);
        if mods(t) != 0 {
            return Answer::sure(self.der(t).0 != MUTREF);
        }
        let by_hand = self.g.hc.peek() && self.by_hand(tr, t);
        if by_hand || self.asks_items(tr, t) {
            let t = self.norm(t, false);
            if t.is_local() {
                return Answer::Maybe;
            }
            if !self.g.unread(t) {
                return Answer::sure(self.g.follows(tr.into(), t, &self.env, 0));
            }
            if by_hand {
                return self.by_closures(tr, t);
            }
            // What a closure that is still being read makes items of is not known yet. Who looks for moves asks again.
        }
        let list = |s: Elems| self.telems(s).map(|x| self.builtin(tr, x)).min().unwrap_or(Answer::Yes);
        match self.lk(t) {
            Lt::Ptr(_) => unreachable!(),
            Lt::Var => Answer::Maybe,
            Lt::IntVar | Lt::FloatVar => Answer::Yes,
            Lt::Slice(_) | Lt::Dyn(..) => Answer::No,
            Lt::Array(e, _) => self.builtin(tr, e),
            Lt::Tuple(s) => list(s),
            Lt::App(d, s) => {
                let a = &self.g.adts[d];
                let r = if a.derive >> tr.bits() & 1 == 0 {
                    Answer::No
                } else if a.repr & crate::attr::PACKED != 0 {
                    (0..s.len())
                        .map(|i| self.builtin(COPY, self.telem(s, i)))
                        .min()
                        .unwrap_or(Answer::Yes)
                } else {
                    list(s)
                };
                if r != Answer::No {
                    r
                } else {
                    Answer::sure(self.env.iter().any(|b| b.tr == tr && self.same(b.args, t) == Answer::Yes))
                }
            }
            Lt::FnDef(..) | Lt::FnPtr(_, _) => Answer::Yes,
            Lt::Opq(..) => Answer::sure(self.env.iter().any(|b| b.tr == tr && self.same(b.args, t) == Answer::Yes)),
            // A future is neither, whatever it holds.
            Lt::Link(_) if self.g.coro(t).is_some() => Answer::No,
            // The body is done, see `finish_closures`.
            Lt::Link(_) if self.pclos.is_empty() && matches!(self.g.itself(t), Some(Tk::Closure(..))) => {
                let Some(Tk::Closure(c, a)) = self.g.itself(t) else {
                    unreachable!()
                };
                let (c, a) = (&self.g.clos[c], self.g.tuple_of(a));
                self.g
                    .list(c.caps.peek())
                    .iter()
                    .map(|t| self.builtin(tr, self.g.subst(*t, a)))
                    .min()
                    .unwrap_or(Answer::Yes)
            }
            Lt::Link(_) if matches!(self.g.itself(t), Some(Tk::Closure(..))) => self
                .clo_of(t)
                .caps
                .iter()
                .map(|c| self.builtin(tr, *c))
                .min()
                .unwrap_or(Answer::Yes),
            Lt::Link(_) => {
                if self.is_param(t) {
                    Answer::sure(self.env.iter().any(|b| b.tr == tr && b.args == t))
                } else {
                    Answer::sure(self.g.builtin(tr, t))
                }
            }
        }
    }
    /// The same for a type with closures of this body in it, whose captures only `pclos` has.
    #[cold]
    fn by_closures(&self, tr: TraitId, t: Ty) -> Answer {
        let g = self.g;
        let (mut l, mut env, mut open) = (vec![], self.env.clone(), false);
        g.closures_in(t, &mut l);
        for (c, a) in l {
            let args = g.intern(Tk::Closure(c, a));
            for tr in [COPY, CLONE] {
                match self.builtin(tr, args) {
                    Answer::No => {}
                    Answer::Maybe => open = true,
                    _ => env.push(Bound { tr: tr.into(), args }),
                }
            }
        }
        if g.follows(tr.into(), t, &env, 0) {
            Answer::Yes
        } else {
            Answer::maybe(open)
        }
    }
    /// Associated type `it` with these arguments is `is` and should have been `wanted`.
    #[cold]
    fn other_result(&self, it: ATyId, args: Ty, wanted: &str, is: &str) -> String {
        let g = self.g;
        let x = &g.atys[it];
        let me = self.sh(self.trself(x.of.peek().expect_trait(), args));
        let mut name = crate::typenames::for_label(g, || self.tn(me));
        if x.of.peek().expect_trait() < g.base.traits {
            match (g.name(g.traits[x.of.peek().expect_trait()].name), g.name(x.name)) {
                ("FnOnce", "Output") => {
                    if let (0, true, Tk::FnDef(f, _)) = (mods(me), !me.is_local(), g.kind(me)) {
                        name = g.name(g.fns[f].name).into();
                    }
                    return format!("expected `{name}` to return `{wanted}`, but it returns `{is}`");
                }
                ("Future", "Output") => {
                    return format!(
                        "expected `{name}` to be a future that resolves to `{wanted}`, but it resolves to `{is}`"
                    );
                }
                ("Iterator", "Item") => {
                    return format!("expected `{name}` to be an iterator that yields `{wanted}`, but it yields `{is}`");
                }
                _ => {}
            }
        }
        format!("type mismatch resolving `{} == {wanted}`", self.projection(it, args))
    }
    /// `<A as Trait>::Name`
    #[cold]
    pub(super) fn projection(&self, it: ATyId, args: Ty) -> String {
        let x = &self.g.atys[it];
        let (of, name) = (self.g.name(self.g.traits[x.of.peek().expect_trait()].name), self.g.name(x.name));
        if !args.is_local() {
            return self.g.tyname(self.g.intern(Tk::Proj(it, args)));
        }
        format!("<{} as {of}>::{name}", self.tn(self.trself(x.of.peek().expect_trait(), args)))
    }
    /// Proves a bound, unifying it with what proves it; false if inference must get further first.
    pub(super) fn prove(&mut self, tr: Asks, args: Ty, site: Written) -> bool {
        let (g, tk) = (self.g, site.raised_at());
        let a = self.norm(args, false);
        let a = if !a.is_local() { self.nz(a) } else { a };
        if !tr.is_trait() {
            if let Some(op) = tr.as_operator() {
                return self.prove_op(op, a, tk);
            }
            let (x, t) = self.pair(a);
            let x = self.norm(x, false);
            let Some(r) = (if self.conc(x) {
                Some(self.proj_conc(tr.expect_item(), x, tk))
            } else {
                self.try_proj(tr.expect_item(), x, tk)
            }) else {
                return false;
            };
            if !self.unify(r, t) {
                self.guessed(args, r);
                let mut unlike = self.unlike(tk, t, r);
                let (t, r) = (self.tn(t), self.tn(r));
                let item = tr.expect_item();
                let other = if self.conc(x) {
                    OtherType::of_concrete(g, item, x, &t)
                } else {
                    OtherType::unplaced(item, &t)
                };
                let resolving = format!("{} == {t}", self.projection(item, x));
                unlike.msg = self.other_result(item, x, &t, &r);
                unlike.with_code(271).with_other_type(other, &resolving).raise();
            }
            return true;
        }
        if g.is_auto(tr) {
            GRANTED.set(false);
            let r = self.auto_in(tr.expect_trait(), a);
            if r == Answer::No {
                self.unproved(tr.expect_trait(), a, site);
            }
            if r == Answer::Yes && GRANTED.get() {
                let env = self
                    .env
                    .iter()
                    .map(|b| Bound { tr: b.tr, args: self.norm(b.args, false) })
                    .filter(|b| !b.args.is_local())
                    .collect();
                g.leaks.lock().unwrap().push((tk, tr, a, env));
            }
            let left = LEFT.take();
            if r != Answer::Yes || left.is_empty() {
                return r == Answer::Yes;
            }
            // An impl asks what a closure of this body takes and returns.
            let me = self.norm(a, false);
            if left.iter().any(|x| tr != x.0 || x.1 != me) || left.len() != 1 {
                for x in left {
                    self.oblige(x.0.into(), x.1, site);
                }
                return true;
            }
        }
        if g.has_dyn() && self.dyn_self(tr, a) {
            self.dyn_items(tr, a, tk);
        }
        if a.is_local() && tr == self.lang_tr(La::UNSIZE) {
            if self.known_unsize(a) {
                return true;
            }
            let (f, o) = self.pair(a);
            if self.is_var(f) || self.is_var(o) {
                return false;
            }
        }
        let p = if self.conc(a) {
            if g.holds(tr, a, 0) || self.env.iter().any(|b| b.tr == tr && self.same(b.args, a) == Answer::Yes) {
                return true;
            }
            Pick::No
        } else {
            self.fuel = FUEL;
            self.select(tr.expect_trait(), a, 0)
        };
        match p {
            // What comes later may tell that it is no object.
            Pick::No => {
                if self.about_object(tr.expect_trait(), args) {
                    return false;
                }
                if !self.dyns.is_empty() {
                    self.closure_of_object(tr.expect_trait(), a);
                }
                self.unproved(tr.expect_trait(), a, site)
            }
            Pick::Maybe => return false,
            Pick::Builtin => {
                if is_fn_trait(tr) {
                    let (f, l) = self.pair(a);
                    let (_, p, _) = self.callable(f).unwrap();
                    if !self.unify(p, l) {
                        self.unproved(tr.expect_trait(), a, site);
                    }
                } else if tr == self.lang_tr(La::COROUTINE) {
                    if let Some((_, r, _)) = self.flows(tr.expect_trait(), a) {
                        let l = self.pair(a).1;
                        if !self.unify(r, l) {
                            self.unproved(tr.expect_trait(), a, site);
                        }
                    }
                }
            }
            Pick::Env(i) => {
                let b = self.env[i].args;
                self.unify(b, a);
                if g.has_dyn() && g.traits[tr.expect_trait()].nt != 0 {
                    self.dyn_types(tr.expect_trait(), a, tk);
                }
            }
            Pick::Impl(i, gv) => {
                let im = g.timpls[i];
                let t = self.inst(im.args, gv);
                if !self.unify(t, a) {
                    self.unproved(tr.expect_trait(), a, site);
                }
                if im.nb == 0 {
                    return true;
                }
                self.used = true;
                self.proofs.push((tr, a));
                self.projd += 1;
                if self.projd > 256 {
                    fail(tk, format!("overflow evaluating the requirement `{}`", g.brname(tr, self.norm(a, false))));
                }
                for b in g.bounds.slice(im.b0 as usize, im.nb as usize) {
                    let a = self.inst(b.args, gv);
                    if (b.tr == FNMUT || b.tr == FN) && self.async_fns(tr) && self.lending(self.pair(a).0) {
                        continue;
                    }
                    if g.coind(b.tr) && self.proofs.iter().any(|x| x.0 == b.tr && self.same(x.1, a) == Answer::Yes) {
                        continue;
                    }
                    // One that needs itself waits: something else may say more of it. A few times.
                    if a.is_local() && self.proofs.iter().any(|x| x.0 == b.tr && self.alike(x.1, a, &mut vec![])) {
                        self.waits += 1;
                        if self.waits > 4096 || self.proofs.iter().any(|x| *x == (b.tr, a)) {
                            fail(tk, "type annotations needed");
                        }
                        let watch = self.open_var(a);
                        self.used = true;
                        self.pending.push(Ob { tr: b.tr, args: a, watch, tk: site, tried: 0 });
                    } else {
                        self.oblige(b.tr, a, site);
                    }
                }
                self.proofs.pop();
                self.projd -= 1;
            }
        }
        true
    }
    /// Most bounds are about a known type, or are literally one of those in scope. Not for those
    /// on associated types.
    #[inline]
    /// Is `a: tr` what a `dyn` type is by itself, and may its associated types say more than that?
    fn dyn_self(&self, tr: Asks, a: Ty) -> bool {
        let g = self.g;
        !a.is_local()
            && tr.is_trait()
            && !g.is_auto(tr)
            && {
                let t = &g.traits[tr.expect_trait()];
                t.nt | t.ns != 0
            }
            && g.virt(tr.expect_trait(), a)
    }
    /// The types that `dyn` names must be what the trait and those above it ask of them.
    #[cold]
    #[inline(never)]
    fn dyn_items(&mut self, tr: Asks, a: Ty, tk: u32) {
        if self.proofs.contains(&(tr, a)) {
            return;
        }
        self.proofs.push((tr, a));
        let g = self.g;
        let mut l = vec![Bound { tr, args: a }];
        g.supers(&mut l);
        for b in l.into_iter().filter(|b| b.tr.is_trait() && !g.is_auto(b.tr)) {
            let t = g.traits[b.tr.expect_trait()];
            let args = g.trargs(b.tr.expect_trait(), &b.args);
            for it in t.t0.run(t.nt) {
                let x = g.atys[it].clone();
                if x.np != 0 || x.sized || x.name == s::IMPL {
                    continue;
                }
                if !x.rlx {
                    let v = self.nz(g.intern(Tk::Proj(it, b.args)));
                    if self.unsized_(v) || self.may_open(v) && !self.env_asks_size(v) {
                        self.no_size(v, tk);
                    }
                }
                for y in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                    let v = self.nz(g.subst(y.args, args));
                    self.oblige(y.tr, v, Written::at(tk));
                }
            }
        }
        self.proofs.pop();
    }
    /// Has `t` a variable that is not one of `of`, from which it was found?
    fn has_new(&self, t: Ty, of: Ty) -> bool {
        let v = self.open_var(t);
        v != NONE && !self.occurs(Ty::local(v), of)
    }
    fn plainly(&self, tr: Asks, a: Ty) -> bool {
        !a.is_local()
            && tr.is_trait()
            && !self.g.hasj(a)
            && if self.g.hasp(a) {
                self.env.iter().any(|b| (b.tr, b.args) == (tr.into(), a))
                    && !(self.g.has_dyn() && self.g.traits[tr.expect_trait()].nt != 0)
            } else {
                self.g.plain(a) && self.g.holds(tr.into(), a, 0) && !(self.g.has_dyn() && self.dyn_self(tr.into(), a))
            }
    }
    pub(super) fn oblige(&mut self, tr: Asks, args: Ty, site: Written) {
        let args = self.sh(args);
        if !self.plainly(tr, args) && !self.prove(tr.into(), args, site) {
            self.used = true;
            let watch = self.open_var(args);
            self.pending.push(Ob { tr: tr.into(), args, watch, tk: site, tried: 0 });
        }
    }
    /// The first unsolved variable in a type.
    fn open_var(&self, t: Ty) -> u32 {
        let t = self.sh(t);
        if !t.is_local() {
            return NONE;
        }
        let t = if mods(t) != 0 { self.sh(t.base()) } else { t };
        if mods(t) != 0 {
            return self.open_var(t);
        }
        match self.lk(t) {
            Lt::Var | Lt::IntVar | Lt::FloatVar => t.local_number(),
            Lt::Array(e, n) => {
                let v = self.open_var(e);
                match n.ty() {
                    Some(n) if v == NONE => self.open_var(n),
                    _ => v,
                }
            }
            Lt::Slice(e) | Lt::FnDef(_, e) | Lt::FnPtr(e, _) | Lt::Ptr(e) | Lt::Opq(_, e) | Lt::Dyn(_, e, _) => {
                self.open_var(e)
            }
            Lt::Tuple(s) | Lt::App(_, s) => (0..s.len())
                .map(|i| self.open_var(self.telem(s, i)))
                .find(|v| *v != NONE)
                .unwrap_or(NONE),
            _ => NONE,
        }
    }
    /// Can what a call of `f` requires tell more than one type?
    pub(super) fn tells(&self, f: &Func) -> bool {
        let two = |tr: Asks| !tr.is_trait() || self.g.traits[tr.expect_trait()].np > 1;
        f.of_trait().is_some_and(|tr| two(tr.into()))
            || self.g.bounds.slice(f.b0 as usize, f.nb as usize).iter().any(|b| two(b.tr))
    }
    /// What a call of `f` requires of its type arguments at `ltl[gv..]`.
    #[inline(never)]
    pub(super) fn oblige_call(&mut self, id: FnId, gv: u32) {
        let (g, site) = (self.g, self.opat.or(Written::before(self.p)));
        let f = &g.fns[id];
        if let Some(tr) = f.of_trait() {
            let a = self.trref(tr, gv);
            self.oblige(tr.into(), a, site);
        }
        // Those of an inherent impl are of the type that the fn is called on.
        self.asker = (f.home.is_own() && f.nib != 0).then_some((id.bits(), gv));
        let mut unmet = vec![];
        for (k, b) in g.bounds.slice(f.b0 as usize, f.nb as usize).iter().enumerate() {
            if k == f.nib as usize {
                self.asker = None;
            }
            let i = b.args.param_number();
            let a = if i < t::NPARAM {
                self.ltl[(gv + i) as usize]
            } else {
                self.inst(b.args, gv)
            };
            if self.telling {
                unmet.extend(guard(|| self.oblige(b.tr, a, site)).err().map(|e| (b.tr, e)));
            } else {
                self.oblige(b.tr, a, site);
            }
        }
        if !unmet.is_empty() {
            self.tell_all_unmet(unmet);
        }
        self.asker = None;
    }
    /// Raises the first of the errors `unmet` of one call, and keeps the others that do not follow from one.
    #[cold]
    fn tell_all_unmet(&mut self, unmet: Vec<(Asks, CompileError)>) -> ! {
        let follows = |i: usize| {
            let of = |i: usize| unmet[i].0;
            let is_super = |j: usize| {
                matches!((of(j).as_trait(), of(i).as_trait()), (Some(j), Some(i))
                if self.g.has_super(j, i, 0))
            };
            (0..unmet.len()).any(|j| j != i && is_super(j))
        };
        let own: Vec<bool> = (0..unmet.len()).map(|i| !follows(i)).collect();
        let mut own = own.into_iter();
        let mut errors = unmet.into_iter().filter(|_| own.next() == Some(true)).map(|x| x.1);
        let first = errors.next().unwrap();
        // Of closures and fns one of the bounds says all; and of what a type is the first does.
        let is_plain = |e: &CompileError| {
            let of_fn = e.msg.contains("closure") || e.msg.contains("signature") || e.msg.contains("Fn");
            e.has_code("E0277") && !of_fn
        };
        if is_plain(&first) {
            self.others.extend(errors.filter(is_plain));
        }
        first.raise()
    }
    /// The same for inherent constant `c`, whose name is before the cursor.
    #[inline(never)]
    pub(super) fn oblige_const(&mut self, c: ConstId, gv: u32) {
        let k = self.g.consts[c].clone();
        self.asker = Some((c.bits() | unsatisfied::IN_CONST, gv));
        let site = Written::before(self.p);
        for b in self.g.bounds.slice(k.b0 as usize, k.nb as usize) {
            let args = self.inst(b.args, gv);
            self.oblige(b.tr, args, site);
        }
        self.asker = None;
    }
    /// The waiting bounds are to be tried again, whatever they wait for.
    #[cold]
    pub(super) fn rewatch(&mut self) {
        for o in &mut self.pending {
            o.watch = NONE;
        }
    }
    /// Retries the waiting bounds whose variable was solved, or `all`, until nothing changes.
    pub(super) fn poll(&mut self, all: bool) {
        let mut i = 0;
        while i < self.pending.len() {
            self.polls = true;
            let o = self.pending[i];
            let waits = !all && o.watch != NONE && !matches!(self.lt.at(o.watch as usize), Lt::Link(_));
            if waits
                || !(if self.telling {
                    self.try_with_others(i)
                } else {
                    self.try_again(i)
                })
            {
                i += 1;
                continue;
            }
            self.pending.remove(i);
            i = 0;
        }
        self.polls = false;
    }
    /// `try_again`; if that is an error, those of the other bounds of the same call are kept too.
    #[cold]
    fn try_with_others(&mut self, i: usize) -> bool {
        let first = match guard(|| self.try_again(i)) {
            Ok(proved) => return proved,
            Err(first) => first,
        };
        let call = self.pending[i].tk;
        let mut unmet = vec![(self.pending[i].tr, first)];
        for ob in self.pending.split_off(i + 1).into_iter().filter(|ob| ob.tk == call) {
            unmet.extend(guard(|| self.prove(ob.tr, ob.args, ob.tk)).err().map(|e| (ob.tr, e)));
        }
        self.tell_all_unmet(unmet)
    }
    /// `prove` for the waiting bound `i`, unless its types are as open as when that was last in vain. A long fn may
    /// have a thousand bounds that wait for its end, and each call in it asks for all of them.
    fn try_again(&mut self, i: usize) -> bool {
        let o = self.pending[i];
        let open = self.openness(o.args);
        if open != 0 && open == o.tried {
            // With DERUST_STRICT, of a sample that is the same in each run: a long fn skips millions.
            if self.g.watched && crate::util::mix(open, o.tk.raised_at() as u64) & 255 == 0 {
                self.check_vain(o);
            }
            return false;
        }
        if self.prove(o.tr, o.args, o.tk) {
            return true;
        }
        // The attempt may have told something of its own types.
        self.pending[i].tried = self.openness(o.args);
        false
    }
    /// Does `o`, which is not tried again, really tell nothing?
    #[cold]
    #[inline(never)]
    fn check_vain(&mut self, o: Ob) {
        let waiting = self.pending.len();
        let note = self.note_links();
        let proved = self.prove(o.tr, o.args, o.tk);
        let told = self.end_note(&note);
        assert!(
            !proved && !told && self.pending.len() == waiting,
            "a waiting bound was not tried although it tells something"
        );
    }
    /// A number for the variables in `t` that are still open: another one once any of them is known better.
    /// 0 if there are none, or if `t` has closures or opaque types, of which more may become known elsewhere.
    pub(super) fn openness(&self, t: Ty) -> u64 {
        let open = self.open_after(t, 1);
        if open == 1 {
            0
        } else {
            open
        }
    }
    /// `h` with the open variables in `t`; 0 stays 0.
    fn open_after(&self, t: Ty, h: u64) -> u64 {
        let mut t = self.sh(t);
        // `NONE` has all the bits of a pointer, too.
        while t != Ty::NONE && mods(t) != 0 {
            t = self.deref_ty(t).1;
        }
        if h == 0 || t == Ty::NONE {
            return h;
        }
        if !t.is_local() {
            return if self.g.hasc(t) || self.g.hasj(t) { 0 } else { h };
        }
        let with = |v: u32| crate::util::mix(h ^ 0x9E37_79B9_7F4A_7C15, v as u64 + 1) | 1;
        match self.lk(t) {
            Lt::Var => with(t.bits()),
            // A number may be asked for as such before it is known which.
            Lt::IntVar => with(t.bits() ^ 1 << 30),
            Lt::FloatVar => with(t.bits() ^ 1 << 29),
            Lt::Array(e, n) => {
                let h = self.open_after(e, h);
                if h != 0 && n.ty().is_some() {
                    crate::util::mix(h ^ 0x243f_6a88_85a3_08d3, n.bits() as u64) | 1
                } else {
                    h
                }
            }
            Lt::Slice(e) | Lt::FnDef(_, e) | Lt::FnPtr(e, _) | Lt::Ptr(e) | Lt::Dyn(_, e, _) => self.open_after(e, h),
            Lt::Tuple(s) | Lt::App(_, s) => self.telems(s).fold(h, |h, x| self.open_after(x, h)),
            Lt::Opq(..) | Lt::Link(_) => 0,
        }
    }
    /// The head of type `t` is needed but unknown: can bounds tell?
    #[inline]
    pub(super) fn learn(&mut self, t: Ty) -> bool {
        t.is_local() && !self.pending.is_empty() && self.is_var(t) && {
            self.poll(true);
            !self.is_var(t) || self.learn_more(t)
        }
    }
    /// End of the body: decides all remaining bounds.
    #[inline(never)]
    pub(super) fn drain(&mut self) {
        self.poll(true);
        // In `s == 0; 2usize + s` the second tells the type for which the first waits.
        if !self.opens.is_empty() {
            self.settle_opens();
            if !self.pending.is_empty() {
                self.poll(true);
            }
        }
        if !self.reps.is_empty() {
            for (n, t, tk) in std::mem::take(&mut self.reps) {
                let n = self.ln(n);
                if Self::ln_open(n) {
                    fail(tk, "type annotations needed: the length of an array");
                }
                if n.or_many() > 1 {
                    self.oblige(COPY.into(), t, Written::at(tk));
                }
            }
        }
        if !self.numeq.is_empty() {
            self.settle_numeq(false);
            self.poll(true);
        }
        if !self.pending.is_empty() && self.lt.iter().any(|x| matches!(x, Lt::FloatVar)) {
            self.single();
        }
        for x in self.lt.all().iter_mut() {
            match x {
                Lt::IntVar => *x = Lt::Link(t::I32),
                Lt::FloatVar => *x = Lt::Link(t::F64),
                _ => {}
            }
        }
        if !self.numeq.is_empty() {
            self.settle_numeq(true);
        }
        if !self.hid.is_empty() {
            self.settle_hid();
        }
        if !self.divs.is_empty() {
            self.fall_to_never();
        }
        self.poll(true);
        if !self.opens.is_empty() {
            self.settle_opens();
        }
        if !self.anys.is_empty() {
            self.settle_anys();
            // What a cast has told an opaque type may be.
            if !self.hid.is_empty() && self.casts.is_empty() {
                self.settle_hid();
            }
        }
        // The body is read again, and then more is known.
        if !self.casts.is_empty() {
            self.try_casts();
            self.casts_stay();
            self.pending.clear();
            self.opens.clear();
            return;
        }
        // An impl may ask for the like of what it is for, with ever new types.
        let mut left = self.pending.len() + self.g.limit() as usize;
        while !self.pending.is_empty()
            && left > 0
            && (self.settle_impls() || self.settle_nearby() || self.settle_last())
        {
            left -= 1;
            self.poll(true);
        }
        if let Some(&Ob { tr, args, tk, .. }) = self.pending.first() {
            if let Some(tr) = tr.as_trait().filter(|tr| self.about_object(*tr, args)) {
                let a = self.norm(args, false);
                self.unproved(tr, a, tk);
            }
            CompileError::on(tk, "type annotations needed").raise();
        }
        if let Some(o) = self.opens.first() {
            fail(o.2, "type annotations needed");
        }
    }
    /// Casts of which nothing said more: each stays what it is, a pointer perhaps of another kind.
    #[cold]
    fn casts_stay(&mut self) {
        for i in 0..self.casts.len() {
            let (to, _, from) = self.casts[i];
            if from == Ty::NONE || !self.norm(to, false).is_local() {
                continue;
            }
            let (to, from) = (self.sh(to), self.sh(from));
            if mods(to) != 0 && mods(from) != 0 {
                let (a, b) = (self.der(to).1, self.der(from).1);
                self.unify(a, b);
            } else {
                self.unify(to, from);
            }
        }
    }
    /// Both sides of an operator have one type, once that of the right one is known.
    #[cold]
    fn settle_opens(&mut self) {
        loop {
            let n = self.opens.len();
            for (r, l, tk) in std::mem::take(&mut self.opens) {
                if self.is_var(r) {
                    self.opens.push((r, l, tk));
                } else {
                    self.must(l, r);
                }
            }
            if self.opens.len() == n {
                return;
            }
        }
    }
    /// Do the bounds of the impl that `x` is of allow type `ty`, as far as that is known?
    #[cold]
    #[inline(never)]
    pub(super) fn rules(&mut self, x: Def, ty: Ty) -> bool {
        if ty == Ty::NONE {
            return true;
        }
        let (g, gv) = (self.g, self.ltl.len());
        let (st, b0, nb) = if dk(x) == d::FN {
            let f = &g.fns[FnId::of(x)];
            (f.self_ty, f.b0, f.nib as u32)
        } else {
            let c = &g.consts[ConstId::of(x)];
            (c.self_ty, c.b0, c.nb)
        };
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        self.mat(st, ty, gv as u32);
        self.mrlx = old;
        let (lv, known) = (self.lt.len(), (self.env.len(), self.seenp.len()));
        for i in gv..self.ltl.len() {
            if self.ltl[i] == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i] = v;
            }
        }
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        let ok = g
            .bounds
            .slice(b0 as usize, nb as usize)
            .iter()
            .filter(|b| b.tr.is_trait())
            .all(|b| {
                let a = self.inst(b.args, gv as u32);
                if a.is_local() {
                    self.may(b.tr, a, 0)
                } else {
                    g.follows(b.tr, a, &self.env, 0)
                }
            });
        self.spec = old;
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        ok
    }
    /// May `ty` be the type `st` of an impl?
    pub(super) fn may_be(&mut self, st: Ty, ty: Ty) -> bool {
        let gv = self.ltl.len() as u32;
        self.room.ltl.resize(self.room.ltl.len() + t::params() as usize, Ty::NONE);
        // Whether the impl says `?Sized` is asked where the call is settled.
        let old = self.mrlx.replace(u64::MAX);
        let ok = self.mat(st, ty, gv) != Answer::No;
        self.mrlx = old;
        self.ltl.truncate(gv as usize);
        ok
    }
    /// The one candidate in list `x` that is defined for type `ty` (`NONE`: not known).
    #[cold]
    pub(super) fn pick(&mut self, x: Def, ty: Ty, tk: u32) -> Def {
        // One that is private here counts only if there is no other.
        let (mut r, mut hid) = (Def::NONE, Def::NONE);
        let mut c = di(x) as u32 + 1;
        while c != 0 {
            let Cand { def, next } = self.g.cands[c as usize - 1];
            let st = if dk(def) == d::FN {
                self.g.fns[FnId::of(def)].self_ty
            } else {
                self.g.consts[ConstId::of(def)].self_ty
            };
            if ty == Ty::NONE || self.may_be(st, ty) {
                if !self.usable(def) {
                    hid = def;
                } else {
                    if r.is_some() && !self.rules(def, ty) {
                        c = next;
                        continue;
                    }
                    if r.is_some() && self.rules(r, ty) {
                        if !self.bounds_allow(def, ty) {
                            c = next;
                            continue;
                        }
                        if self.bounds_allow(r, ty) {
                            match (self.bounds_agree(r, ty), self.bounds_agree(def, ty)) {
                                (true, false) => {
                                    c = next;
                                    continue;
                                }
                                (false, true) => {}
                                _ => fail(tk, "multiple applicable items in scope"),
                            }
                        }
                    }
                    r = def;
                }
            }
            c = next;
        }
        // Nor does one that is not for this type hide it.
        if r.is_none() || hid.is_some() && !self.rules(r, ty) && self.rules(hid, ty) {
            hid
        } else {
            r
        }
    }
    /// Two inherent items of the same name fit `ty`: does the impl of `def` allow that type?
    #[cold]
    fn bounds_allow(&mut self, def: Def, ty: Ty) -> bool {
        self.fn_for(def, ty).is_none_or(|f| self.reaches(&f, ty))
    }
    /// `def` if its bounds can be asked for: it is a fn, and the type is known for which it is wanted.
    fn fn_for(&self, def: Def, ty: Ty) -> Option<Func> {
        (dk(def) == d::FN && ty != Ty::NONE).then(|| self.g.fns[FnId::of(def)])
    }
    /// `bounds_allow` has asked for one bound after the other. Can they all hold at once, if what `Trait<It = U>` says
    /// of a type that is still open counts for the others?
    #[cold]
    fn bounds_agree(&mut self, def: Def, ty: Ty) -> bool {
        let Some(f) = self.fn_for(def, ty) else {
            return true;
        };
        let g = self.g;
        let bounds = g.bounds.slice(f.b0 as usize, f.nib as usize);
        self.fuel = FUEL;
        let below = self.ltl.len();
        let agree = self.tried(|s| {
            let gv = s.fresh(f.np as u32);
            let of = s.inst(f.self_ty, gv);
            s.unify(of, ty)
                && bounds.iter().filter_map(|b| Some((b, b.tr.as_item()?))).all(|(b, item)| {
                    let args = s.inst(b.args, gv);
                    let (from, is) = s.pair(args);
                    let from = s.norm(from, false);
                    match s.try_proj(item, from, s.p) {
                        Some(told) => s.unify(is, told),
                        None => true,
                    }
                })
                && bounds.iter().filter(|b| b.tr.is_trait()).all(|b| {
                    let args = s.inst(b.args, gv);
                    s.may(b.tr, args, 0)
                })
        });
        self.ltl.truncate(below);
        agree
    }
    /// Does the impl of fn `f`, an inherent one that fits `x`, allow for its parameters what stands there? If not, a
    /// trait may have a method of that name.
    #[inline]
    pub(super) fn reaches(&mut self, f: &Func, x: Ty) -> bool {
        if f.np == 0 {
            return true;
        }
        if f.nib == 0 && mods(f.self_ty) == 0 {
            // What a slice or an array holds has a size.
            if matches!(self.g.itself(f.self_ty), Some(Tk::Slice(_) | Tk::Array(..))) {
                return true;
            }
            if self.g.canon(f.self_ty) {
                let Lt::App(_, a) = self.lk(x) else { return true };
                if !(0..a.len()).any(|i| {
                    let t = self.telem(a, i);
                    self.unsized_(t)
                }) {
                    return true;
                }
            }
        }
        let (what, own) = ((f.self_ty, f.np as u32, f.igt), (f.b0, f.nib as u32));
        if x.is_local() {
            return self.reaches1(what, own, x);
        }
        let (key, at) = ((f.igt, x, self.cur.filter(|_| self.g.hasp(x))), (f.igt ^ x.bits()) as usize & 15);
        if self.reached[at] == key {
            return true;
        }
        let ok = self.reaches1(what, own, x);
        if ok {
            self.reached[at] = key;
        }
        ok
    }
    /// Has the inherent impl of `r`, a fn or constant, parameters, so that it may have bounds?
    pub(super) fn asks_more(&self, r: Def) -> bool {
        match dk(r) {
            d::FN => {
                let f = &self.g.fns[FnId::of(r)];
                f.home.is_own() && f.nig != 0
            }
            d::CONST => {
                let c = &self.g.consts[ConstId::of(r)];
                c.home.is_own() && c.np != 0
            }
            _ => false,
        }
    }
    /// `reaches` for `r`, a fn or constant.
    #[cold]
    #[inline(never)]
    pub(super) fn item_reaches(&mut self, r: Def, x: Ty) -> bool {
        if dk(r) == d::FN {
            let f = self.g.fns[FnId::of(r)];
            return self.reaches(&f, x);
        }
        let c = &self.g.consts[ConstId::of(r)];
        self.reaches1((c.self_ty, c.np, c.igt), (c.b0, c.nb), x)
    }
    /// The parameters at `igt` that are `?Sized`.
    #[cold]
    pub(super) fn relaxed_by(&self, igt: u32) -> u64 {
        let (g, mut r, mut s, mut l) = (self.g, 0, 0, vec![]);
        g.generics(igt, |n, _| l.push(n));
        let q = igt & !GC;
        self.relaxed_in(&l, &[(q, 0), (g.find_where(g.skip_angles(q)), u32::MAX)], &mut r, &mut s);
        r & !s
    }
    #[cold]
    #[inline(never)]
    fn reaches1(&mut self, (of, np, igt): (Ty, u32, u32), (b0, nb): (u32, u32), x: Ty) -> bool {
        let g = self.g;
        let (gv, lv, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        self.ltl.resize(gv + t::params() as usize, Ty::NONE);
        let old = self.mrlx.replace(u64::MAX);
        self.mat(of, x, gv as u32);
        self.mrlx = old;
        let mut rlx = None;
        let mut ok = true;
        for i in gv..gv + np as usize {
            let t = self.ltl[i];
            if t == Ty::NONE {
                let v = self.newvar(false);
                self.ltl[i] = v;
                continue;
            }
            if self.unsized_(t)
                && (i - gv > 63 || *rlx.get_or_insert_with(|| self.relaxed_by(igt)) >> (i - gv) & 1 == 0)
            {
                ok = false;
            }
        }
        // Only a trial: nothing waits for what is cut off below.
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        ok = ok
            && g.bounds.slice(b0 as usize, nb as usize).iter().all(|b| {
                let a = self.inst(b.args, gv as u32);
                if !b.tr.is_trait() {
                    self.learn_own(b.tr.expect_item(), a, lv);
                }
                self.may(b.tr, a, 0)
            });
        self.spec = old;
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        ok
    }
    /// `args` of a bound `Trait<it = V>`: is `V` a variable from `lv` on, made only to ask whether an impl fits, then
    /// it becomes what `it` is.
    #[cold]
    pub(super) fn learn_own(&mut self, it: ATyId, args: Ty, lv: usize) {
        let (a, v) = self.pair(args);
        let v = self.sh(v);
        if !self.is_var(v) || (v.local_number() as usize) < lv {
            return;
        }
        let a = self.norm(a, false);
        if let Some(x) = self.try_proj(it, a, self.p) {
            self.unify(v, x);
        }
    }
    /// Does type `t` name an associated type of what a parameter stands for?
    pub(super) fn asks(&self, t: Ty) -> bool {
        let g = self.g;
        g.hasp(t)
            && match g.kind(t) {
                Tk::Proj(it, _) => !g.opaque(it),
                Tk::App(_, a) | Tk::Tuple(a) => g.list(a).iter().any(|i| self.asks(*i)),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.asks(e),
                _ => false,
            }
    }
}

//! What core defines and the language uses: operators on types they are not built in for, `for` over iterators, `?`,
//! ranges as values, and derived impls. All of it is reached only from where the builtin forms would report an error.
//! Design: docs/design/core.md.
use super::*;

impl<'g> Fx<'g> {
    #[inline]
    pub(super) fn on(&self) -> bool {
        self.g.core.peek().0 != 0
    }
    /// May this text call fns of traits in constants? What a library has was checked there, with its features.
    pub(super) fn ctraits(&self) -> bool {
        !self.g.own(self.p) || self.g.feat(crate::mac::CONSTT)
    }
    /// What rustc only allows in constants with one of its features for traits, which its core uses.
    #[inline]
    pub(super) fn gated(&self, what: &str) {
        if self.kctx && !self.past() && !self.g.in_core(self.module) && !self.ctraits() {
            let place = self.const_context();
            CompileError::new(self.p, format!("{what} in {place}")).with_code(15).raise();
        }
    }
    pub(super) fn lang(&self, l: La) -> u32 {
        self.g.lang[l as usize].peek()
    }
    /// The struct or enum that is `l`, where the core is known to have it.
    pub(super) fn lang_adt(&self, l: La) -> AdtId {
        self.g.lang_adt(l)
    }
    /// The trait that is `l`, if the core has it.
    pub(super) fn lang_trait(&self, l: La) -> Option<TraitId> {
        self.g.lang_trait(l)
    }
    /// The same where it does not matter: `COPY` if there is none.
    pub(super) fn lang_tr(&self, l: La) -> TraitId {
        self.g.lang_tr(l)
    }
    /// Is this a type with builtin operators, or not known yet?
    #[inline]
    pub(super) fn prim(&self, t: Ty) -> bool {
        t.is_prim() && t != t::STR && t != t::UNIT || {
            let t = self.sh(t);
            mods(t) == 0
                && (t.is_prim() && t != t::STR && t != t::UNIT
                    || t.is_local()
                        && matches!(self.lt.at(t.local_number() as usize), Lt::Var | Lt::IntVar | Lt::FloatVar))
                || mods(t) == 0 && matches!(self.lk(t), Lt::FnPtr(_, _))
                || mods(t) != 0 && self.der(t).0 > MUTREF
        }
    }
    /// Calls fn `k` of trait `tr` with the arguments queued from `base` on; `tys`: `Self` and the first parameters of
    /// the trait.
    pub(super) fn call_tr(&mut self, tr: TraitId, k: u32, tys: &[Ty], base: usize, dst: Dst, want: Ty) -> E {
        if self.tl_on {
            self.tl.flush();
            self.tl.val = NONE;
        }
        let f = self.g.traits[tr].f0.nth(k);
        let gv = self.ltl.len() as u32;
        self.ltl.extend(tys);
        self.fresh_more(self.g.fns[f].np as u32 - tys.len() as u32);
        if tys.len() == 1 && self.g.traits[tr].np == 1 && tr != self.lang_tr(La::DEREF) {
            if let Some(f) = self.direct(f, tys[0]) {
                return self.call_end(f, base, dst, 0, want);
            }
        }
        self.call_end(f, base, dst, gv, want)
    }
    /// The same for the operator at `at`, which rustc names if there is no impl.
    fn call_op(&mut self, at: u32, tr: TraitId, tys: &[Ty], base: usize) -> E {
        self.for_op(at, |f| f.call_tr(tr, 0, tys, base, ND, Ty::NONE))
    }
    /// `f(self)`, where what is missing for a trait is told at `at`.
    pub(super) fn for_op(&mut self, at: u32, f: impl FnOnce(&mut Self) -> E) -> E {
        self.opat = Written::at(at);
        let e = crate::glob::moved(self.p, || at, || f(self));
        self.opat = Written::NOWHERE;
        e
    }
    /// The same for the operator of the trait `tr` at `at`, which these types may not have at all.
    #[cold]
    fn gated_op(&mut self, at: u32, tr: TraitId, a: Ty, b: Ty) {
        let l = self.tuple(&[a, b]);
        self.fuel = FUEL;
        if !self.may(tr.into(), l, 0) {
            self.unproved(tr, l, Written::at(at));
        }
        self.gated("cannot call non-const operator");
    }
    /// Queues a value.
    pub(super) fn push_val(&mut self, e: E) {
        let e = self.rv(e);
        if self.cls(e.ty()) == Cls::Agg {
            match e.v() {
                M(..) | L(..) => {
                    let e = self.temp(e);
                    if let L(p, _) = e.v() {
                        self.push_mem(p, e.ty());
                    }
                }
                _ => {
                    let d = self.memlocal(e.ty());
                    self.put(d, e);
                    self.push_mem(d.p, e.ty());
                }
            }
        } else {
            self.push_arg(e);
        }
    }
    fn push_ref(&mut self, e: E) {
        let v = self.addr_of(e);
        if self.incl {
            self.note_ref(v, REF, e.ty());
        }
        let ty = self.ptr_to(self.sh(e.ty()), REF);
        self.push_arg(E::new(ty, v));
    }
    /// A left operand must stay what it is while the right one is evaluated.
    #[cold]
    #[inline(never)]
    pub(super) fn over_left(&mut self, l: E) -> E {
        if self.cls(l.ty()) == Cls::Agg && !self.is_var(l.ty()) {
            self.temp(l)
        } else {
            l
        }
    }
    /// That of the binary operator `tk`, from `*` to `|`.
    pub(super) fn trait_of_operator(&self, tk: u32) -> TraitId {
        let all = [La::MUL, La::DIV, La::REM, La::ADD, La::SUB, La::SHL, La::SHR, La::BITAND, La::BITXOR, La::BITOR];
        self.lang_tr(all[(tk - k::STAR) as usize])
    }
    #[cold]
    #[inline(never)]
    pub(super) fn over_bin(&mut self, (tk, at): (u32, u32), l: E, r: E, t0: u32, given: usize) -> E {
        let tr = self.trait_of_operator(tk);
        if self.kctx {
            self.gated_op(at, tr, l.ty(), r.ty());
        }
        if let Some((l, r)) = self.lit_refs(tk, l, r) {
            if self.tl_on {
                self.tl_arith(given, at);
            }
            let e = self.arith(tk, l, r, t0);
            self.by_ref = false;
            return e;
        }
        self.hzv(l.v(), t0);
        if self.tl_on && self.tl.given.len() == given {
            self.tl.given.push(NONE);
        }
        let r = if self.sh(r.ty()) == t::NEVER {
            let t = self.newvar(false);
            self.coerce(r, t).typed(t)
        } else {
            r
        };
        let base = self.args.len();
        let r = self.operand(tr, self.sh(l.ty()), r);
        if self.tl_on {
            self.tl.arg();
        }
        self.push_val(l);
        self.push_val(r);
        let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
        let gv = self.ltl.len() as u32;
        let e = self.call_op(at, tr, &[a, b], base);
        if self.tl_on {
            self.tl_operator(tr, gv, given, at, e.ty());
        }
        // `x << 1` with impls for several integers: the literal will be an `i32`. What is done with the result needs
        // its type now.
        if self.is_var(e.ty())
            && !self.is_var(a)
            && self.g.tok(self.p - 1).kind() == k::INT
            && matches!(r.v(), S(_))
            && b.is_local()
            && matches!(self.lk_any(b), Lt::IntVar)
        {
            let l = self.tuple(&[a, t::I32]);
            self.fuel = FUEL;
            if self.may(tr.into(), l, 0) {
                self.unify(b, t::I32);
                self.poll(true);
            }
        }
        e
    }
    /// The right operand (or index) `r` of an operator with trait `tr` on `l`: if only one impl or bound is for `l`, it
    /// is coerced to what that takes.
    fn operand(&mut self, tr: TraitId, l: Ty, r: E) -> E {
        let b = self.sh(r.ty());
        if mods(b) == 0
            && !matches!(self.lk_any(b), Lt::FnDef(..))
            && !(!b.is_local() && matches!(self.g.itself(b), Some(Tk::Closure(..))))
            || self.is_var(l)
        {
            return r;
        }
        self.operand1(tr, l, r, b)
    }
    #[cold]
    #[inline(never)]
    fn operand1(&mut self, tr: TraitId, l: Ty, r: E, b: Ty) -> E {
        let a = self.tuple(&[l, b]);
        self.fuel = FUEL;
        if self.may(tr.into(), a, 0) {
            if self.tl_on && self.tl.pend.is_some() {
                self.lend_operand(tr, l, b);
            }
            return r;
        }
        let v = self.newvar(false);
        let a = self.tuple(&[l, v]);
        let args = match self.select(tr, a, 0) {
            Pick::Impl(i, gv) => {
                self.by_bounds(i, gv);
                self.inst(self.g.timpls[i].args, gv)
            }
            Pick::Env(i) => self.env[i].args,
            _ => return r,
        };
        let w = self.pair(args).1;
        // A `&mut T` where only a `&T` will do is lent, not moved.
        if self.tl_on {
            let w = self.sh(w);
            self.tl_coerce(w);
        }
        self.coerce(r, w)
    }
    /// The operand, a pointer of type `b`, is what the operator takes. If it could take nothing else on `l`, that is
    /// known before the operand is read, and so this is lent on, not given away or captured.
    #[cold]
    #[inline(never)]
    fn lend_operand(&mut self, tr: TraitId, l: Ty, b: Ty) {
        if mods(b) == 0 || self.tl.own == 0 && self.der(b).0 != MUTREF {
            return;
        }
        let v = self.newvar(false);
        let a = self.tuple(&[l, v]);
        self.fuel = FUEL;
        if matches!(self.select(tr, a, 0), Pick::Impl(..) | Pick::Env(_)) {
            self.tl_coerce(b);
        }
    }
    /// What the bounds of impl `i` say of its open parameters: with `K: Borrow<Q>` and a `K` that is borrowed only as
    /// itself, `Q` is that.
    #[cold]
    fn by_bounds(&mut self, i: TImplId, gv: u32) {
        let im = self.g.timpls[i];
        for b in self.g.bounds.slice(im.b0 as usize, im.nb as usize) {
            if !b.tr.is_trait() {
                continue;
            }
            let a = self.inst(b.args, gv);
            self.fuel = FUEL;
            if let Pick::Impl(j, gv) = self.select(b.tr.expect_trait(), a, 0) {
                let x = self.inst(self.g.timpls[j].args, gv);
                self.unify(a, x);
            }
        }
    }
    /// Numbers of which one is behind a `&`: the operator is builtin (`enforce_builtin_binop_types`), which matters
    /// while the type of a literal is open.
    fn lit_refs(&mut self, tk: u32, l: E, r: E) -> Option<(E, E)> {
        let at = |s: &Self, e: E| {
            let t = s.sh(e.ty());
            let (k, i) = if mods(t) == 0 { (0, t) } else { s.der(t) };
            let i = s.sh(i);
            let n = is_int(i) || i.is_local() && mods(i) == 0 && matches!(s.lk(i), Lt::IntVar);
            (k <= REF && (n || s.is_flo(i))).then_some((k, i, n))
        };
        let ((a, x, n), (b, y, m)) = (at(self, l)?, at(self, r)?);
        let shift = tk == k::SHL || tk == k::SHR;
        if n != m || !n && tk > k::MINUS || !x.is_local() && !y.is_local() && !shift && x != y {
            return None;
        }
        let (l, r) = (self.rv(l), self.rv(r));
        self.by_ref = a != 0 || b != 0;
        Some((if a != 0 { self.deref(l) } else { l }, if b != 0 { self.deref(r) } else { r }))
    }
    /// `place op= r` for types that have it from an impl; the cursor is after the operator. Unlike the builtin ones
    /// this evaluates the place first.
    #[cold]
    #[inline(never)]
    pub(super) fn over_assign(&mut self, tk: u32, pl: E) -> E {
        let given = self.tl.given.len();
        if self.tl_on {
            if self.tl.pend.is_none() && self.tl.val != NONE {
                // A part of a value without a name: `{ a }.0 += b`.
                let (n, at, ty) = (self.tl.val, self.tl.val_tk, self.ptr_to(pl.ty(), MUTREF));
                self.tl.point(n, at, ty);
            }
            self.tl_relent(true, Ty::NONE);
            self.tl.arg();
        }
        self.gated("cannot call non-const operator");
        let at = self.p - 1;
        let o = [
            La::MUL_A,
            La::DIV_A,
            La::REM_A,
            La::ADD_A,
            La::SUB_A,
            La::SHL_A,
            La::SHR_A,
            La::BITAND_A,
            La::BITXOR_A,
            La::BITOR_A,
        ];
        let pl = self.own(pl);
        let v = self.addr_of(pl);
        let t0 = self.pos();
        let st = self.st;
        let r = self.expr(Ty::NONE, ND);
        self.st = st;
        self.hzv(v, t0);
        if let (S(p), 0) = (v, mods(self.sh(pl.ty()))) {
            let at = E::new(pl.ty(), L(p, 0));
            let tb = tk - k::MULEQ + k::STAR;
            if tb == k::SHL
                || tb == k::SHR
                || self.sh(r.ty()).is_local()
                || mods(self.sh(r.ty())) != 0 && self.sh(self.der(self.sh(r.ty())).1).is_local()
            {
                if let Some((l, r)) = self.lit_refs(tb, at, r) {
                    self.tl.given.truncate(given);
                    let x = self.arith(tb, l, r, u32::MAX);
                    self.by_ref = false;
                    self.assign(at, x);
                    return Self::unit();
                }
            }
        }
        let (base, a, tr) = (self.args.len(), self.sh(pl.ty()), self.lang_tr(o[(tk - k::MULEQ) as usize]));
        let r = self.operand(tr, a, r);
        let b = self.sh(r.ty());
        let ty = self.ptr_to(a, REF);
        self.push_arg(E::new(ty, v));
        self.push_val(r);
        if self.tl_on {
            self.tl.arg();
        }
        let gv = self.ltl.len() as u32;
        let e = self.call_op(at, tr, &[a, b], base);
        if self.tl_on {
            // What is wrong with the call is told of all of `a += &a`.
            self.tl_operator(tr, gv, given, crate::spans::operand_start(self.g, at), e.ty());
        }
        Self::unit()
    }
    #[cold]
    #[inline(never)]
    pub(super) fn over_un(&mut self, l: La, e: E) -> E {
        let (base, given, at) = (self.args.len(), self.tl.given.len(), self.st);
        if self.tl_on {
            self.tl.arg();
        }
        self.push_val(e);
        let (t, gv) = (self.sh(e.ty()), self.ltl.len() as u32);
        let e = self.call_tr(self.lang_tr(l), 0, &[t], base, ND, Ty::NONE);
        if self.tl_on {
            self.tl_operator(self.lang_tr(l), gv, given, at, e.ty());
        }
        e
    }
    /// Enums without fields that derive the comparison: registers are compared.
    fn cmp_tag(&self, o: u8, t: Ty) -> bool {
        !t.is_local()
            && mods(t) == 0
            && !t.is_prim()
            && self
                .adt_of(t)
                .is_some_and(|a| self.g.adts[a].der >> if o <= op::NE { 0 } else { 2 } & 1 != 0)
            && self.is_cenum(t)
    }
    /// The value of `e`, which is only looked at: nothing is moved.
    fn glance(&mut self, e: E) -> E {
        if !matches!(e.v(), Var(_) | L(..)) {
            return self.rv(e);
        }
        let e = if self.incl { self.leaf(e) } else { e };
        let e = self.pre0::<false>(e);
        if self.incl {
            if let S(r) = e.v() {
                self.peek_at(Some(r));
            }
        }
        e
    }
    /// `l` was read from `place`: again, if calls or stores have come since `t0`.
    #[cold]
    #[inline(never)]
    fn reread(&mut self, place: E, l: E, t0: u32) -> E {
        if !matches!(place.v(), Var(_) | L(..)) || self.last_side < t0 && self.last_call < t0 {
            return l;
        }
        let l = self.glance(place);
        if self.is_open_ptr(l.ty()) {
            self.unpack(l)
        } else {
            l
        }
    }
    /// What is expected on the right of a comparison by trait `tr` with something of type `lt`: what the one impl for
    /// it says, and `NONE` if there are several.
    fn other(&mut self, tr: TraitId, lt: Ty) -> Ty {
        let (mut t, mut refs) = (lt, 0);
        while mods(t) != 0 && self.der(t).0 <= MUTREF {
            refs += 1;
            t = self.deref_ty(t).1;
            t = self.sh(t);
        }
        // `str` compares with `String` and others too.
        if t == t::STR {
            return Ty::NONE;
        }
        if t.is_prim() || mods(t) != 0 {
            return lt;
        }
        // Arrays compare their elements: `[String::new()] == [""]`.
        if let Lt::Array(e, n) = self.lk_any(t) {
            let e = self.sh(e);
            let r = self.other(tr, e);
            if r == Ty::NONE || r == e {
                return if r == e { lt } else { Ty::NONE };
            }
            let mut r = self.newlt(Lt::Array(r, n));
            for _ in 0..refs {
                r = self.ptr_to(r, REF);
            }
            return r;
        }
        if let Lt::Slice(e) = self.lk_any(t) {
            let e = self.sh(e);
            return if self.other(tr, e) == e { lt } else { Ty::NONE };
        }
        if self.adt_of(t).is_none() && !self.is_param(t) {
            return lt;
        }
        self.fuel = FUEL;
        let v = self.newvar(false);
        let a = self.tuple(&[t, v]);
        let mut r = match self.select(tr, a, 1) {
            Pick::Impl(i, gv) => {
                let t = self.inst(self.g.timpls[i].args, gv);
                self.pair(t).1
            }
            Pick::Env(i) => self.pair(self.env[i].args).1,
            Pick::Builtin | Pick::No => t,
            Pick::Maybe => return Ty::NONE,
        };
        for _ in 0..refs {
            r = self.ptr_to(r, REF);
        }
        r
    }
    /// `e`, of type `ty`, as a place whose address is known. What has no size in some instances stays a pair, which is
    /// an address already.
    pub(super) fn at_place(&mut self, e: E, ty: Ty) -> E {
        if let F(..) = e.v() {
            return e.typed(ty);
        }
        match self.addr_of(e) {
            S(p) => E::new(ty, L(p, 0)),
            v => E::new(ty, v),
        }
    }
    /// A comparison with a left operand that is not builtin; the cursor is after the operator.
    #[cold]
    #[inline(never)]
    pub(super) fn over_cmp(&mut self, tk: u32, l: E) -> E {
        let left = if self.tl_on {
            self.tl_left(true)
        } else {
            Default::default()
        };
        self.gated("cannot call non-const operator");
        let (st, at) = (self.st, self.p - 1);
        let o = (tk - k::EQEQ) as u8 + op::EQ;
        let lt = self.sh(l.ty());
        let tag = self.cmp_tag(o, lt);
        let place = l;
        let mut l = if tag {
            self.glance(l)
        } else if mods(lt) != 0 {
            self.rv(l)
        } else {
            self.at_place(l, lt)
        };
        let t0 = self.pos();
        // What is on the right need not be the same type.
        let w = if tag {
            lt
        } else {
            let tr = self.lang_tr(if o <= op::NE { La::EQ } else { La::PARTIAL_ORD });
            self.other(tr, lt)
        };
        let r = self.binary(4, w, ND);
        if self.tl_on {
            let tr = self.lang_tr(if o <= op::NE { La::EQ } else { La::PARTIAL_ORD });
            self.tl_compared(tr, &left, at);
            self.tl_operands(left, at);
        }
        self.st = st;
        let r = if w != Ty::NONE && self.sh(r.ty()) == t::NEVER {
            self.coerce(r, w)
        } else {
            r
        };
        // For most types only one impl orders them, and that tells the type on the right: `slice < &vec`.
        let r = if o > op::NE && w != Ty::NONE && !tag && self.refs_differ(w, r.ty()) && !self.ordered(lt, r.ty()) {
            self.coerce(r, w)
        } else {
            r
        };
        // Only of raw pointers does `==` alone take the values; all others are borrowed.
        if tag || mods(lt) != 0 && self.der(lt).0 <= MUTREF {
            l = self.reread(place, l, t0);
        }
        if tag && self.unify(lt, r.ty()) {
            let r = self.glance(r);
            let b = self.s(r);
            let a = self.s(l);
            self.hz(a, t0);
            return E::new(t::BOOL, S(self.bin(o, lt, a, b)));
        }
        // The operands are borrowed as they stand, however far the comparison looks through them.
        if self.incl {
            for e in [place, r] {
                if let L(p, q) = e.v() {
                    let t = self.sh(e.ty());
                    if mods(t) != 0 {
                        self.note_all(p, q, t);
                    }
                }
            }
        }
        self.hzv(l.v(), t0);
        self.binat = at;
        self.for_op(at, |f| f.cmp_places(o, l, r))
    }
    /// Is there an impl that orders what these two references lead to?
    #[cold]
    fn ordered(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.sh(a), self.sh(b));
        if mods(a) == 0 || mods(b) == 0 {
            return false;
        }
        let (a, b) = (self.sh(self.der(a).1), self.sh(self.der(b).1));
        let args = self.tuple(&[a, b]);
        self.fuel = FUEL;
        self.may(self.lang_tr(La::PARTIAL_ORD).into(), args, 0)
    }
    /// Are both references, to something of different types?
    fn refs_differ(&self, w: Ty, f: Ty) -> bool {
        let (w, f) = (self.sh(w), self.sh(f));
        mods(w) != 0
            && mods(f) != 0
            && self.der(w).0 == REF
            && self.der(f).0 <= MUTREF
            && self.sh(self.der(w).1) != self.sh(self.der(f).1)
    }
    /// Compares two places or values, whatever they are.
    pub(super) fn cmp_places(&mut self, o: u8, mut l: E, mut r: E) -> E {
        loop {
            let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
            if mods(a) == 0 || mods(b) == 0 || self.der(a).0 > MUTREF || self.der(b).0 > MUTREF {
                break;
            }
            if self.kctx && !self.of_lib() && self.g.own(self.p) && !self.g.feature("const_cmp") {
                self.err("`PartialEq` is not yet stable as a const trait");
            }
            if self.by_ref_only(a) {
                return self.cmp_call(o, l, r);
            }
            l = self.deref(l);
            r = self.deref(r);
        }
        if r.ty().is_local() {
            if !self.found_types.is_empty() {
                self.told_op(LateAt::Right(self.binat), r.ty());
            }
            if self.compares_late(o, l.ty(), r.ty()) {
                let (l, r) = (self.rv(l), self.rv(r));
                return self.open_op(o, l, r);
            }
        }
        let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
        if mods(a) != 0 && self.der(a).0 > MUTREF && self.cls(a) != Cls::Scalar {
            self.must(a, b);
            return self.fat_cmp(o, l, r);
        }
        if self.prim(a) && self.prim(b) || a == b && self.cmp_tag(o, a) {
            self.must(a, b);
            if !a.is_prim() && !a.is_local() {
                (l, r) = (self.glance(l), self.glance(r));
            }
            if self.wide(a) {
                return E::new(t::BOOL, S(self.wcmp(o, l, r)));
            }
            if self.sh(a) == t::F16 {
                let (x, y) = (self.s(l), self.s(r));
                return E::new(t::BOOL, S(self.half_op(o, x, y)));
            }
            let (x, y) = (self.s(l), self.s(r));
            return E::new(t::BOOL, S(self.bin(o, self.sh(a), x, y)));
        }
        if matches!(o, op::EQ | op::NE) && !self.kctx {
            if let (Some(p), Some(_)) = (self.word_of(a), self.word_of(b)) {
                self.must(a, b);
                let (S(x), S(y)) = (self.addr_of(l), self.addr_of(r)) else {
                    unreachable!()
                };
                let (x, y) = (self.load(p, x, 0), self.load(p, y, 0));
                return E::new(t::BOOL, S(self.bin(o, p, x, y)));
            }
        }
        // `[T; N]`, until core has impls for it.
        if mods(a) == 0 && mods(b) == 0 {
            if let (Lt::Array(x, n), Lt::Array(y, m)) = (self.lk(a), self.lk(b)) {
                if self.same_len(n, m) {
                    let (S(p), S(q)) = (self.addr_of(l), self.addr_of(r)) else {
                        unreachable!()
                    };
                    if self.incl {
                        self.note_all(p, 0, a);
                        self.note_all(q, 0, b);
                    }
                    let n = self.len_val(n);
                    let (x, y) = (self.mkslice(x), self.mkslice(y));
                    return self.cmp_places(o, E::new(x, F(p, n)), E::new(y, F(q, n)));
                }
            }
        }
        self.cmp_call(o, l, r)
    }
    /// Is `a` a reference to a type that cannot be compared itself? Then the impl is for the reference: `impl PartialEq
    /// for &Node`.
    fn by_ref_only(&mut self, a: Ty) -> bool {
        let to = self.sh(self.der(a).1);
        mods(to) == 0 && self.adt_of(to).is_some() && !self.has_lang(La::EQ, to)
    }
    /// Calls the method of `PartialEq` or `PartialOrd` for these two.
    fn cmp_call(&mut self, o: u8, l: E, r: E) -> E {
        let (a, b) = (self.sh(l.ty()), self.sh(r.ty()));
        let base = self.args.len();
        self.push_ref(l);
        self.push_ref(r);
        let (tr, k) = match o {
            op::EQ => (La::EQ, 0),
            op::NE => (La::EQ, 1),
            op::LT => (La::PARTIAL_ORD, 1),
            op::LE => (La::PARTIAL_ORD, 2),
            op::GT => (La::PARTIAL_ORD, 3),
            _ => (La::PARTIAL_ORD, 4),
        };
        let tr = self.lang_tr(tr);
        if self.kctx {
            self.const_cmp(tr, a, b);
        }
        self.call_tr(tr, k, &[a, b], base, ND, Ty::NONE)
    }
    /// Raw pointers with something besides the address: that counts where the address is the same.
    #[cold]
    pub(super) fn fat_cmp(&mut self, o: u8, l: E, r: E) -> E {
        let r = self.rv(r);
        let (F(a, m), F(b, n)) = (self.unpack(l).v(), self.unpack(r).v()) else {
            unreachable!()
        };
        let u = t::USIZE;
        let x = match o {
            op::EQ | op::NE => {
                let x = self.bin(o, u, a, b);
                let y = self.bin(o, u, m, n);
                self.bin(if o == op::EQ { op::AND } else { op::OR }, t::BOOL, x, y)
            }
            _ => {
                let less = if o == op::LE {
                    op::LT
                } else if o == op::GE {
                    op::GT
                } else {
                    o
                };
                let (x, e, y) = (self.bin(less, u, a, b), self.bin(op::EQ, u, a, b), self.bin(o, u, m, n));
                let z = self.bin(op::AND, t::BOOL, e, y);
                self.bin(op::OR, t::BOOL, x, z)
            }
        };
        E::new(t::BOOL, S(x))
    }
    /// Does `t` implement the lang trait by an impl or a bound on it?
    pub(super) fn has_lang(&mut self, l: La, t: Ty) -> bool {
        let Some(tr) = self.lang_trait(l).filter(|_| mods(t) == 0) else {
            return false;
        };
        if t == t::STR && l as u32 == La::INDEX as u32 {
            return true;
        }
        if let Some(a) = self.adt_of(t) {
            return self.g.first_impl(tr, self.g.adts[a].ty.bits()).is_some();
        }
        if matches!(self.lk_any(t), Lt::Opq(..)) {
            self.know(t);
        }
        if let (true, Lt::Dyn(d, ..)) = (self.dynamic(t), self.lk_any(t)) {
            self.know_dyn(t);
            // All objects have one head.
            let (g, mut l) = (self.g, self.g.impls_for(tr, self.head(t), || None));
            while let Some((_, im)) = l.next(g) {
                if matches!(g.kind(g.trargs(tr, &im.args)[0]), Tk::Dyn(e, ..) if e == d) {
                    return true;
                }
            }
            return self
                .env
                .iter()
                .any(|b| b.tr == tr && self.same(self.trself(tr, b.args), t) == Answer::Yes);
        }
        self.env
            .iter()
            .any(|b| b.tr == tr && self.same(self.trself(tr, b.args), t) == Answer::Yes)
            || {
                let h = self.head(t);
                h != ANY && !self.is_var(t) && self.g.impls_for(tr, h, || None).next(self.g).is_some()
            }
    }
    /// Does `t` implement `Index`? Where there is a `Deref` too, only if the bounds of an impl hold.
    fn indexes(&mut self, t: Ty) -> bool {
        if !self.has_lang(La::INDEX, t) {
            return false;
        }
        if self.adt_of(t).is_none() || !self.has_lang(La::DEREF, t) {
            return true;
        }
        let v = self.newvar(false);
        let a = self.tuple(&[t, v]);
        let old = std::mem::replace(&mut self.spec, true);
        self.fuel = FUEL;
        let ok = self.may(self.lang_tr(La::INDEX).into(), a, 0);
        self.spec = old;
        ok
    }
    /// `*e` for a type with `Deref`.
    #[cold]
    #[inline(never)]
    pub(super) fn over_deref(&mut self, e: E) -> Option<E> {
        if !self.tl_on {
            return self.over_deref0(e);
        }
        let (p, val, ext) = (self.tl.pend.take(), (self.tl.val, self.tl.val_tk), self.d.extm);
        self.tl.quiet += 1;
        let r = self.over_deref0(e);
        self.tl.pend = None;
        self.tl.quiet -= 1;
        let Some(r) = r else {
            self.tl.pend = p;
            return None;
        };
        let t = self.sh(e.ty());
        let bx = self.adt_of(t).is_some_and(|a| self.g.is_lang(a, La::BOX));
        self.tl.pend = p;
        if p.is_none() {
            (self.tl.val, self.tl.val_tk) = val;
            let from = self.tl.nodes.len();
            self.tl_held(t);
            // What was promoted is there for ever.
            if self.lent_star == NONE {
                self.room.tl.lasting(self.room.tl.longer.len(), from);
            }
        }
        if !bx {
            self.tl_guard_ends(ext);
        }
        self.tl.go(if bx { trail::El::Deref } else { trail::El::Over }, r.ty());
        Some(r)
    }
    fn over_deref0(&mut self, e: E) -> Option<E> {
        if !self.on() {
            return None;
        }
        let t = self.sh(e.ty());
        if self.adt_of(t).is_some_and(|a| self.g.is_lang(a, La::BOX)) {
            return Some(self.unbox(e, t));
        }
        if !self.has_lang(La::DEREF, t) {
            return None;
        }
        // `deref` may lead to ever new types.
        self.derefs = if self.derefs.0 == self.p {
            (self.p, self.derefs.1 + 1)
        } else {
            (self.p, 0)
        };
        if self.derefs.1 > self.g.limit() {
            self.err("reached the recursion limit while auto-dereferencing");
        }
        let base = self.args.len();
        self.push_ref(e);
        let r = self.call_tr(self.lang_tr(La::DEREF), 0, &[t], base, ND, Ty::NONE);
        let u = self.ufld.0;
        if u != 0
            && (self.p > u || self.t().kind() == k::LB)
            && (u..self.p).all(|q| matches!(self.g.tok(q).kind(), k::DOT | k::IDENT | k::INT | k::FLOAT | k::RP))
            && self.adt_of(t).is_some_and(|a| self.g.is_lang(a, La::MANUALLY))
        {
            let n = self.b.gcalls.len() as u32;
            self.ufld.1.push(n - 1);
        }
        let e = self.deref(r);
        Some(e)
    }
    /// Has the box `t` the allocator that has no size?
    fn plain_box(&self, t: Ty) -> bool {
        let Lt::App(_, a) = self.lk(t) else { unreachable!() };
        let a = self.telem(a, 1);
        let a = self.sh(a);
        self.adt_of(a).is_some_and(|a| self.g.is_lang(a, La::GLOBAL))
    }
    /// The place in the box `e`, of type `t`. It can be moved out of.
    #[cold]
    pub(super) fn unbox(&mut self, e: E, t: Ty) -> E {
        let (p, off) = self.place(e);
        // The pointer is its first field, though not always at the beginning. As a reference, for the sake of closures.
        let Lt::App(d, a) = self.lk(t) else { unreachable!() };
        let i = self.telem(a, 0);
        let (q, qo) = if self.plain_box(t) {
            (p, off)
        } else {
            let r = self.fplace1(t, p, off, self.g.adts[d].fields);
            (r.1, r.2)
        };
        let x = self.ptr_to(i, MUTREF);
        let e = self.pointer_in(E::new(x, L(q, qo)), q);
        if self.incl {
            self.note_unboxed(e.v(), t);
        }
        // Every box needs drop: one without a path is behind a reference or an index. Without `dr` (core by itself)
        // there are no paths to tell.
        if !self.dr || self.path_at(E::new(t, L(p, off))) != NONE {
            if let S(q) | F(q, _) = e.v() {
                self.d.boxes.push(q);
            }
        }
        let r = self.deref(e);
        if self.dr {
            match r.v() {
                L(q, o) => self.note_field((p, off), t, drops::CONTENT, r.ty(), (q, o)),
                F(q, _) => self.d.held = ((p, off), t, q),
                _ => {}
            }
        }
        r
    }
    /// Coerces the reference `e` to `w`, another reference: to what `e` leads to by `*`, any number of times, builtin
    /// or not.
    #[cold]
    #[inline(never)]
    pub(super) fn coerce_ref(&mut self, e: E, w: Ty) -> Option<E> {
        let (kd, to) = self.deref_ty(w);
        let (n, x) = (self.pos(), self.b.extra.len());
        let (mut e, mut steps, mut shared) = (self.deref(e), 0, false);
        loop {
            let t = self.sh(e.ty());
            steps += 1;
            if steps > self.g.limit() {
                let m = format!("reached the recursion limit while auto-dereferencing `{}`", self.tn(t));
                self.err(m);
            }
            if mods(t) != 0 && self.der(t).0 == REF {
                shared = true;
            }
            let next = if mods(t) == 0 {
                self.over_deref(e)
            } else if self.der(t).0 <= MUTREF {
                Some(self.deref(e))
            } else {
                None
            };
            // What was tried in vain leaves no calls.
            let Some(y) = next else {
                self.b.cut(n);
                self.again_due();
                self.b.extra.truncate(x);
                self.last_call = self.last_call.min(n);
                self.last_side = self.last_side.min(n);
                return None;
            };
            e = y;
            self.learn(e.ty());
            if self.same(e.ty(), to) != Answer::No && self.unify(e.ty(), to) {
                break;
            }
        }
        if kd == MUTREF {
            if shared {
                self.err("cannot borrow data in a `&` reference as mutable");
            }
            e = self.own(e);
        }
        let v = self.addr_of(e);
        // What is in a box is reached by a `&mut`; this says how it is used.
        if self.incl {
            self.note_ref(v, kd, e.ty());
        }
        Some(E::new(w, v))
    }
    /// The pointer `e` as another one of the values in `m`, all pointers. If it cannot become what they are, they must
    /// become what it is: that happens on their way out, so their jumps go somewhere else from now on.
    #[inline(never)]
    pub(super) fn lub(&mut self, m: &mut Merge, e: E) -> E {
        let (w, f) = (self.sh(m.ty), self.sh(e.ty()));
        // As rustc: from the second arm on a `&mut` is lent on, not moved.
        if w == f {
            if self.tl_on {
                self.tl_coerce(w);
            }
            return e;
        }
        if self.tl_on {
            self.tl_coerce(w);
            self.tl.flush();
        }
        let e = self.rv(e);
        // As rustc: once an arm has been converted, those before stay as they are. An `if` in an `else` is a merge of
        // its own there.
        let back = std::mem::replace(&mut m.back, false);
        let r = self.coerce_refs(e, w, f);
        if self.tl_on {
            self.tl.pend = None;
        }
        if let Some(e) = r {
            return e;
        }
        if !back {
            self.must(w, f);
        }
        // `if a { &vec } else if b { &[] } else { &vec[1..] }`: the inner `if` alone is a slice.
        let inner = self.g.tok(self.p) == kw(s::ELSE) || self.g.tok(self.p + 1) == kw(s::ELSE);
        let (e, f) = match self.slice_of(f).filter(|_| inner && mods(self.sh(self.der(w).1)) == 0) {
            Some(x) => match self.coerce_refs(e, x, f) {
                Some(e) => (e, x),
                None => (e, f),
            },
            None => (e, f),
        };
        let ty = |s: &Self, t: Ty, v: V| if let F(..) = v { t::USIZE } else { s.sh(t) };
        let keep = |s: &mut Self, e: E| -> (u32, V) {
            let t = ty(s, e.ty(), e.v());
            let (a, b) = (s.newlocal(t, 0), s.newlocal(t::USIZE, 0));
            match e.v() {
                S(r) => {
                    s.set(a, r);
                    (a, S(mk(LOC, a)))
                }
                F(p, n) => {
                    s.set(a, p);
                    s.set(b, n);
                    (a, F(mk(LOC, a), mk(LOC, b)))
                }
                v => (a, v),
            }
        };
        let (_, v) = keep(self, e);
        let (over, out) = (self.label(), self.label());
        if !self.dead {
            self.jmp(over);
        }
        self.bind(m.out);
        let old = E::new(
            w,
            if self.cls(w) == Cls::Fat {
                F(mk(LOC, m.slot), mk(LOC, m.slot + 1))
            } else {
                S(mk(LOC, m.slot))
            },
        );
        // The value read last is that of this arm: what the ones before become stands in the type of the merge.
        let on = std::mem::take(&mut self.tl_on);
        let x = self.coerce_refs(old, f, w);
        self.tl_on = on;
        let Some(x) = x else {
            self.must(w, f);
            return e;
        };
        let x = self.rv(x);
        m.slot = keep(self, x).0;
        if !self.dead {
            self.jmp(out);
        }
        self.bind(over);
        (m.out, m.ty) = (out, f);
        if self.tl_on && m.node != NONE {
            self.tl.nodes[m.node as usize].ty = f;
        }
        for i in m.taken.drain(..) {
            if let Some(e) = self.tl.l.get_mut(i as usize).filter(|e| e.k == trail::K::Use) {
                e.k = trail::K::Look;
            }
        }
        E::new(f, v)
    }
    /// `&[T]` for a `&[T; N]`.
    fn slice_of(&mut self, f: Ty) -> Option<Ty> {
        let (kd, i) = self.der(f);
        let i = self.sh(i);
        let Lt::Array(x, _) = (if mods(i) == 0 { self.lk(i) } else { return None }) else {
            return None;
        };
        let x = self.mkslice(x);
        Some(self.ptr_to(x, kd))
    }
    /// `e[..]` for a type without builtin indexing; the cursor is at `[`.
    #[cold]
    #[inline(never)]
    pub(super) fn over_index(&mut self, mut e: E, st: u32) -> E {
        // A `let` that keeps the value keeps it for each step; the first one, which makes it a temporary, takes the
        // mark.
        let kept = self.d.extm;
        while !self.indexes(self.sh(e.ty())) {
            self.d.extm = kept;
            match self.over_deref(e) {
                Some(x) => {
                    e = self.autoderef(x);
                    if mods(e.ty()) == 0 && matches!(self.lk(e.ty()), Lt::Array(..) | Lt::Slice(_)) {
                        self.d.extm = kept;
                        return self.index(e, st);
                    }
                    self.d.extm = false;
                }
                _ => {
                    if self.is_var(self.deref_ty(e.ty()).1) {
                        self.untold_of(self.p - 1, self.p);
                    }
                    let m = format!("cannot index into a value of type `{}`", self.tn(e.ty()));
                    self.err(m)
                }
            }
        }
        let end = self.p + self.t().payload();
        self.p += 1;
        // Both words, also of what may or may not have a size: `S: Index<..> + ?Sized`.
        let v = if let F(..) = e.v() { e.v() } else { self.addr_of(e) };
        let t0 = self.pos();
        let ns = std::mem::replace(&mut self.nostruct, false);
        let i = self.expr(Ty::NONE, ND);
        self.nostruct = ns;
        if self.p != end {
            self.err("expected `]`");
        }
        self.p += 1;
        self.hzv(v, t0);
        self.st = st;
        self.index_by(E::new(e.ty(), if let S(p) = v { L(p, 0) } else { v }), i)
    }
    /// `e[i]` by `Index`.
    pub(super) fn index_by(&mut self, e: E, i: E) -> E {
        self.gated("cannot call non-const operator");
        let t = self.sh(e.ty());
        let base = self.args.len();
        let i = self.operand(self.lang_tr(La::INDEX), t, i);
        self.push_ref(e);
        self.push_val(i);
        let it = self.sh(i.ty());
        self.tl.by = it;
        let r = self.call_op(self.st, self.lang_tr(La::INDEX), &[t, it], base);
        let e = self.deref(r);
        e
    }
    /// A place found through `Index::index` or `Deref::deref`, the call of which is instruction `i`, is about to be
    /// changed: that takes the other fn. Returns what the place was found in.
    /// `behind`: the change is behind a pointer in that place. That takes the other fn if there is one.
    #[cold]
    #[inline(never)]
    pub(super) fn mutably(&mut self, i: usize, behind: bool) -> Ref {
        let x = self.b.insts[i];
        if x.a & GENF == 0 {
            return NOREF;
        }
        if self.ufld.1.contains(&(x.a & !GENF)) {
            self.err("not automatically applying `DerefMut` on `ManuallyDrop` union field");
        }
        let c = self.b.gcalls[(x.a & !GENF) as usize];
        for (a, b) in [(La::INDEX, La::INDEX_MUT), (La::DEREF, La::DEREF_MUT)] {
            let (a, b) = (self.lang_trait(a), self.g.lang_tr(b));
            if a.is_none_or(|a| c.0 != self.g.traits[a].f0) {
                continue;
            }
            let at = c.1 as usize;
            let args = if self.g.traits[b].np == 1 {
                self.b.gargs[at]
            } else {
                let (t, i) = (self.b.gargs[at], self.b.gargs[at + 1]);
                self.tuple(&[t, i])
            };
            if !behind {
                self.oblige(b.into(), args, Written::at(if self.st != 0 { self.st } else { self.p - 1 }));
            } else if !self.may_implement(b, args) {
                return NOREF;
            }
            if behind && self.tl_on {
                let of = self.trself(b, args);
                self.tl_changed_behind(of);
            }
            self.b.gcalls[(x.a & !GENF) as usize].0 = self.g.traits[b].f0.into();
            let r = self.b.extra[x.b as usize + 2];
            if self.incl {
                self.note_changed(r);
            }
            return r;
        }
        NOREF
    }

    // ------------------------------------------------------------ ranges
    fn applied_lang(&mut self, l: La, args: &[Ty]) -> (Ty, Adt) {
        let a = self.g.lang_adt(l);
        let x = self.g.adts[a];
        (
            if x.np == 0 {
                x.ty
            } else {
                self.apply(self.p - 1, x.ty, args)
            },
            x,
        )
    }
    /// `lo..hi` and the like as a value; the cursor is at the `..`.
    /// `e` becomes the range from `e`.
    #[cold]
    #[inline(never)]
    pub(super) fn range_from(&mut self, e: &mut E, want: Ty) {
        let l = self.given(*e);
        let l = self.rv(l);
        *e = self.range_val(Some(l), want);
    }
    #[cold]
    #[inline(never)]
    pub(super) fn range_val(&mut self, lo: Option<E>, want: Ty) -> E {
        let (incl, tk) = (self.t() == k::DOT2EQ, self.p);
        self.p += 1;
        let mut ty = match lo {
            Some(l) => self.sh(l.ty()),
            _ => self.newvar(false),
        };
        let w = if want != Ty::NONE {
            let w = self.sh(want);
            if let Lt::App(_, s) = self.lk_any(w) {
                self.telem(s, 0)
            } else {
                Ty::NONE
            }
        } else {
            Ty::NONE
        };
        let differs = w != Ty::NONE && lo.is_some() && !self.unify(ty, w);
        let none = self.at_end();
        let kind = match (lo.is_some(), none, incl) {
            (false, true, false) => La::FULL,
            (true, true, false) => La::FROM,
            (false, false, false) => La::TO,
            (true, false, false) => La::RANGE,
            (true, false, true) => La::INCL,
            (false, false, true) => La::TO_INCL,
            _ => self.err("inclusive range with no end"),
        };
        // Bounds that are pointers are coerced, as the fields of any struct.
        if differs && mods(ty) != 0 && mods(self.sh(w)) != 0 && self.adt_of(want) == Some(self.g.lang_adt(kind)) {
            ty = w;
        }
        let (rt, a) = self.applied_lang(kind, &[ty]);
        let d = self.memlocal(rt);
        // Most are of numbers, in which no loan can be.
        let whole = if self.tl_on && !self.holds_none(ty, false) {
            self.tl.flush();
            let first = (self.tl.val, self.tl.val_tk);
            let whole = self.tl_whole(tk, rt);
            self.tl.made(first.0, first.1);
            whole
        } else {
            NONE
        };
        let mut i = 0;
        let mut one = |s: &mut Self, e: E| {
            let e = s.coerce(e, ty);
            s.tl_part(whole, super::trail::El::Field(a.fields + i));
            if s.tl_on {
                s.tl.flush();
            }
            let (_, p, o) = s.fplace(rt, d.p, 0, a.fields + i);
            s.put(Dst { p, off: o }, e);
            i += 1;
        };
        if let Some(l) = lo {
            one(self, l);
        }
        if !none {
            let h = self.binary(1, ty, ND);
            one(self, h);
        }
        if kind == La::INCL {
            let z = self.imm(0);
            let (_, p, o) = self.fplace(rt, d.p, 0, a.fields + 2);
            self.put(Dst { p, off: o }, E::new(t::BOOL, S(z)));
        }
        self.tl_done(whole, tk, rt);
        if whole == NONE && self.tl_on {
            // Else the end of the range would be taken for the range.
            self.tl.flush();
            self.tl.val = NONE;
        }
        E::new(rt, M(d.p, 0))
    }

    // ------------------------------------------------------------ `for`, `?`
    /// `for` over what is not a range of integers: `a` is evaluated, the body follows.
    #[cold]
    #[inline(never)]
    pub(super) fn for_iter(&mut self, label: u32, pat: u32, a: E, tk: u32) -> E {
        let div = self.div;
        let mut a = a;
        let t = self.sh(a.ty());
        if mods(t) != 0 {
            let (kd, i) = self.der(t);
            let i = self.sh(i);
            if mods(i) == 0 {
                if let (Lt::Array(el, _), true) = (self.lk(i), kd <= MUTREF) {
                    let s = self.mkslice(el);
                    let w = self.ptr_to(s, kd);
                    a = self.coerce(a, w);
                }
            }
        }
        if let Some(to) = self.found_type(LateAt::For(tk)) {
            self.unify(a.ty(), to);
        }
        let base = self.args.len();
        self.push_val(a);
        let t = self.sh(a.ty());
        if self.tl_on {
            self.tl.flush();
        }
        let (from, from_tk) = (self.tl.val, self.tl.val_tk);
        let it = self.call_op(tk, self.lang_tr(La::INTO_ITER), &[t], base);
        let ty = self.sh(it.ty());
        if !self.learn(ty) && self.is_var(ty) {
            return self.for_later(label, pat, t, tk, div);
        }
        let ty = self.sh(ty);
        // The iterator is dropped after the loop, also by what leaves it.
        let m0 = self.due();
        let it = if self.nd(ty) {
            let e = self.own_temp(it.typed(ty), false);
            self.place(e).0
        } else {
            match it.v() {
                M(p, 0) => p,
                _ => {
                    let d = self.memlocal(ty);
                    self.put(d, it.typed(ty));
                    d.p
                }
            }
        };
        let head = self.enter_loop(label, t::UNIT, ND, false);
        let mark = self.undo.len();
        let cont = self.cx.last().unwrap().cont;
        self.alias(cont, head);
        let m = self.due();
        let brief = self.tl.brief.len() as u32;
        let base = self.args.len();
        let v = S(it);
        self.push_arg(E::new(self.ptr_to(ty, MUTREF), v));
        let o = self.call_tr(self.lang_tr(La::ITERATOR), 0, &[ty], base, ND, Ty::NONE);
        let opt = self.g.adts[self.lang_adt(La::OPTION)];
        self.learn(o.ty());
        let o = o.typed(self.norm(o.ty(), false));
        let (p, off) = self.place(o);
        let brk = self.cx.last().unwrap().brk;
        let c = self.has(o.ty(), p, off, opt.variants + 1);
        self.br(false, c, brk);
        if self.dr {
            self.is_variant(p, off, o.ty(), opt.variants + 1, 0);
        }
        let (ity, p, off) = self.fplace(o.ty(), p, off, self.g.variants[opt.variants as usize + 1].fields);
        self.learn(ity);
        if self.tl_on {
            self.tl.val = NONE;
            if from != NONE {
                let n = self.tl.root(trail::El::Temp, ity);
                self.tl.put(trail::K::Item, 0, from_tk, n, from);
                self.tl.made(n, from_tk);
            }
            self.tl_scrut(ity, tk, false);
            self.tl_scrut_ends(ity);
        }
        self.for_body(E::new(ity, L(p, off)), pat, (mark, brief), (m0, m), (head, brk), div)
    }
    /// `for` over a value of the type `t`, of which nothing is known so far. The body is read once more with what the
    /// rest of it tells, see `late_cast`.
    #[cold]
    #[inline(never)]
    fn for_later(&mut self, label: u32, pat: u32, t: Ty, tk: u32, div: bool) -> E {
        if !t.is_local() {
            fail(tk, "type annotations needed");
        }
        self.late_types.push(LateType { ty: t, at: LateAt::For(tk), from: None });
        let m0 = self.due();
        let head = self.enter_loop(label, t::UNIT, ND, false);
        let mark = self.undo.len();
        let (cont, brk) = {
            let c = self.cx.last().unwrap();
            (c.cont, c.brk)
        };
        self.alias(cont, head);
        let m = self.due();
        let brief = self.tl.brief.len() as u32;
        let more = self.newlocal(t::BOOL, 0);
        self.br(false, mk(LOC, more), brk);
        let item = self.item_ty(Bound { tr: self.lang_tr(La::INTO_ITER).into(), args: t }, s::ITEM, tk);
        let x = self.poison(item);
        if self.tl_on {
            self.tl.val = NONE;
            self.tl_scrut(item, tk, false);
            self.tl_scrut_ends(item);
        }
        self.for_body(E::new(item, x), pat, (mark, brief), (m0, m), (head, brk), div)
    }
    /// The body of a `for` with `item` for the pattern at `pat`. What is to be dropped begins at `dues`, around the
    /// loop and in it. `mark`: what is bound in it begins there. `brief`: its temporaries; the item is one, if the
    /// pattern leaves it where it is, as `_` does.
    fn for_body(
        &mut self,
        item: E,
        pat: u32,
        (mark, brief): (usize, u32),
        dues: (usize, usize),
        (head, brk): (u32, u32),
        div: bool,
    ) -> E {
        let ity = item.ty();
        let end = std::mem::replace(&mut self.p, pat);
        self.bind_base = mark;
        let b0 = self.pends();
        self.d.top = true;
        let k0 = self.pn.len();
        self.pattern(item, 0, 0);
        self.irrefutable(ity, k0, pat, exh::FOR);
        self.matched(b0);
        self.p = end;
        let e = self.body(t::UNIT, ND);
        self.coerce(e, t::UNIT);
        if self.tl_on {
            self.tl_past(brief, false);
        }
        self.leave(dues.1);
        self.pop_scope(mark);
        if !self.dead {
            self.jmp(head);
        }
        self.exit_loop();
        (self.dead, self.ghost) = (true, false);
        self.bind(brk);
        self.leave(dues.0);
        self.div = div;
        Self::unit()
    }
    /// `e?`; the cursor is after the `?`.
    #[cold]
    #[inline(never)]
    pub(super) fn question(&mut self, e: E) -> E {
        if !self.tl_on {
            return self.question0(e);
        }
        let value = self.tl.pend.is_none();
        self.tl.flush();
        let (n, tk, ty) = (self.tl.val, self.tl.val_tk, self.sh(e.ty()));
        // A value is read here, even if nothing takes what is in it.
        if value && !self.tl.just_made() && self.tl_holds(n) {
            self.tl.put(trail::K::Look, 0, tk, n, NONE);
        }
        self.tl.quiet += 1;
        let r = self.question0(e);
        self.tl.pend = None;
        self.tl.quiet -= 1;
        self.tl.val = NONE;
        // What is in `Some` or `Ok`.
        if let (Some(a), true) = (self.adt_of(ty), n != NONE) {
            let opt = self.g.is_lang(a, La::OPTION);
            if opt || self.g.is_lang(a, La::RESULT) {
                if !opt {
                    self.tl_error_out(n, tk, ty);
                }
                let v = &self.g.variants[(self.g.adts[a].variants + opt as u32) as usize];
                let part = self.tl.step(n, trail::El::Field(v.fields), r.ty());
                self.tl_taken_out(part, tk, r.ty());
            }
        }
        if let Some(i) = self.cx.iter().rposition(|c| c.label >= TRYBIKE) {
            self.room.tl.put(trail::K::May, 0, self.room.p, i as u32, 0);
        }
        r
    }
    fn question0(&mut self, e: E) -> E {
        let tk = self.p - 1;
        if self.in_constant() && self.cx.iter().all(|c| c.label < TRYBIKE) {
            let e = CompileError::new(tk, "return statement outside of function body");
            e.marking(crate::marks::Extent::Token).unlabelled().raise();
        }
        self.gated("`?` is not allowed");
        self.learn(e.ty());
        let ty = self.sh(e.ty());
        let ai = self.adt_of(ty);
        let opt = ai == Some(self.g.lang_adt(La::OPTION));
        if !opt && ai != Some(self.g.lang_adt(La::RESULT)) {
            return self.question_any(tk, e, ty);
        }
        let to = self.cx.iter().rposition(|c| c.label >= TRYBIKE);
        let whole = to.map_or(self.ret, |i| self.cx[i].hint);
        if !self.is_var(whole) && self.adt_of(self.sh(whole)) != ai {
            return self.question_any(tk, e, ty);
        }
        let a = self.g.adts[ai.unwrap()];
        let (p, o) = self.place(e);
        let good = opt as u32;
        let c = self.has(ty, p, o, a.variants + good);
        let ok = self.label();
        self.br(true, c, ok);
        let div = self.div;
        // The other variant.
        // Within a `try` block.
        let rt = if self.is_var(whole) {
            let n = self.fresh(a.np);
            let l: Vec<Ty> = (n..n + a.np).map(|i| self.ltl[i as usize]).collect();
            let t = self.apply(tk, a.ty, &l);
            self.unify(whole, t);
            self.tried.push((t, tk));
            t
        } else {
            self.sh(whole)
        };
        let bad = &self.g.variants[(a.variants + 1 - good) as usize];
        let dst = if to.is_some() { ND } else { self.return_dst() };
        let (d, v) = self.aggdst(rt, dst);
        let mut pay = None;
        if !opt {
            let (et, ep, eo) = self.fplace(ty, p, o, bad.fields);
            let (ft, _, _) = self.fplace(rt, d.p, d.off, bad.fields);
            let (et, ft) = (self.sh(et), self.sh(ft));
            let mut e = E::new(et, L(ep, eo));
            if self.same(et, ft) == Answer::Yes {
                self.unify(et, ft);
            } else if to.is_some_and(|i| self.cx[i].label == TRY) {
                e = self.coerce(e, ft);
            } else {
                let base = self.args.len();
                self.push_val(e);
                e = self.call_tr(self.lang_tr(La::CFROM), 0, &[ft, et], base, ND, Ty::NONE);
            }
            pay = Some(e);
        }
        if let Some(e) = pay {
            let (_, dp, doff) = self.fplace(rt, d.p, d.off, bad.fields);
            self.put(Dst { p: dp, off: doff }, e);
        }
        let vi = a.variants + 1 - good;
        self.tag(mkdef(d::VARIANT, vi), d, rt);
        if let Some(i) = to {
            self.break_with(i, E::new(rt, v), false);
        } else {
            self.tl.rest = NONE;
            self.ret_(E::new(rt, v));
        }
        self.div = div;
        (self.dead, self.ghost) = (true, false);
        self.bind(ok);
        if self.dr {
            self.is_variant(p, o, ty, a.variants + good, 0);
        }
        let (gt, gp, go) = self.fplace(ty, p, o, self.g.variants[(a.variants + good) as usize].fields);
        // As for the `match` that this is, one arm of which returns: nothing says what the value is, then it is `()`.
        // `cls` notes that there is a value whose type is open: it may turn out to be a number, though it is an `M`
        // here.
        let gt = self.sh(gt);
        if self.is_var(gt) {
            self.divs.push(gt);
            self.cls(gt);
        }
        // A value, not a place: moved out of the operand, it lives as long as what it is used in.
        if self.dr && self.nd(gt) {
            self.moved(gp, go, gt);
            return E::new(gt, M(gp, go));
        }
        E::new(gt, L(gp, go))
    }
    /// `FromResidual`, which is what `Try` stands on, and `Residual`, which is what its second type has to be.
    fn residuals(&self, tr: TraitId) -> (TraitId, TraitId) {
        let t = &self.g.traits[tr];
        let on = |b0: u32, nb: u32| {
            self.g
                .bounds
                .slice(b0 as usize, nb as usize)
                .iter()
                .filter_map(|b| b.tr.as_trait())
                .find(|t| *t != self.lang_tr(La::TSIZED))
        };
        let r = self.g.atys[t.t0.nth(1)].clone();
        let (Some(from), Some(res)) = (on(t.b0, t.ns), on(r.b0, r.nb)) else {
            fail(self.p, "the traits of `?` are not those of the core of Rust")
        };
        (from, res)
    }
    /// `e?` by the methods of `Try` and `FromResidual`.
    #[cold]
    #[inline(never)]
    fn question_any(&mut self, tk: u32, e: E, ty: Ty) -> E {
        let tr = self.lang_tr(La::TRY);
        self.fuel = FUEL;
        if self.is_var(ty) {
            fail(tk, "type annotations needed");
        }
        if self.lang_trait(La::TRY).is_none() || !self.may(tr.into(), ty, 0) {
            CompileError::new(tk, "the `?` operator can only be applied to values that implement `Try`")
                .label(format!("the `?` operator cannot be applied to type `{}`", self.tn(ty)))
                .marking(crate::marks::Extent::UpTo(tk + 1))
                .help(format!("the nightly-only, unstable trait `Try` is not implemented for `{}`", self.tn(ty)))
                .raise();
        }
        let (from, res) = self.residuals(tr);
        let base = self.args.len();
        self.push_val(e);
        let flow = self.call_tr(tr, 1, &[ty], base, ND, Ty::NONE);
        let fty = self.sh(flow.ty());
        let a = self.g.adts[self.adt_of(fty).unwrap()];
        let (p, o) = self.place(flow);
        let c = self.has(fty, p, o, a.variants);
        let ok = self.label();
        self.br(true, c, ok);
        let div = self.div;
        let (rty, rp, ro) = self.fplace(fty, p, o, self.g.variants[a.variants as usize + 1].fields);
        let rty = self.sh(rty);
        let to = self.cx.iter().rposition(|c| c.label >= TRYBIKE);
        let whole = to.map_or(self.ret, |i| self.cx[i].hint);
        if self.is_var(whole) {
            let v = self.newvar(false);
            let a = self.tuple(&[rty, v]);
            let t = self.proj(self.g.traits[res].t0, a, tk);
            self.unify(whole, t);
            self.tried.push((t, tk));
        }
        let rt = self.sh(whole);
        let args = self.tuple(&[rt, rty]);
        self.fuel = FUEL;
        if !self.may(from.into(), args, 0) {
            self.wrong_try(tk, ty, rt, to.is_some());
        }
        let base = self.args.len();
        let r = if self.dr && self.nd(rty) {
            self.moved(rp, ro, rty);
            M(rp, ro)
        } else {
            L(rp, ro)
        };
        self.push_val(E::new(rty, r));
        let dst = if to.is_some() { ND } else { self.return_dst() };
        let r = self.call_tr(from, 0, &[rt, rty], base, dst, Ty::NONE);
        if let Some(i) = to {
            self.break_with(i, r, false);
        } else {
            self.tl.rest = NONE;
            self.ret_(r);
        }
        self.div = div;
        (self.dead, self.ghost) = (true, false);
        self.bind(ok);
        if self.dr {
            self.is_variant(p, o, fty, a.variants, 0);
        }
        let (gt, gp, go) = self.fplace(fty, p, o, self.g.variants[a.variants as usize].fields);
        let gt = self.sh(gt);
        if self.is_var(gt) {
            self.divs.push(gt);
            self.cls(gt);
        }
        if self.dr && self.nd(gt) {
            self.moved(gp, go, gt);
            return E::new(gt, M(gp, go));
        }
        E::new(gt, L(gp, go))
    }
    /// The type of what a `try` block with a value of type `t` ends in, and the call that wraps that.
    /// `?` on a value of type `ty` cannot leave what gives a `result`: the fn or, if `block`, a `try` block.
    #[cold]
    pub(super) fn wrong_try(&self, tk: u32, ty: Ty, result: Ty, block: bool) -> ! {
        let kinds = ["Result", "Option", "ControlFlow"];
        let kind = |ty: Ty| {
            let adt = self.adt_of(self.sh(ty)).filter(|a| *a < self.g.base.adts)?;
            kinds.iter().find(|kind| **kind == self.g.name(self.g.adts[adt].name))
        };
        let context = if block { "a `try` block" } else { self.where_it_is() };
        let text = match (kind(result), kind(ty)) {
            (Some(all @ &"Result"), Some(own @ &"Option")) | (Some(all @ &"Option"), Some(own @ &"Result")) => {
                format!(
                    "the `?` operator can only be used on `{all}`s, not `{own}`s, in {context} that returns `{all}`"
                )
            }
            (Some(&"ControlFlow"), Some(&"ControlFlow")) => format!(
                "the `?` operator in {context} that returns `ControlFlow<B, _>` can only be used on other \
                `ControlFlow<B, _>`s (with the same Break type)"
            ),
            (Some(all), _) => {
                format!("the `?` operator can only be used on `{all}`s in {context} that returns `{all}`")
            }
            _ => format!(
                "the `?` operator can only be used in {context} that returns `Result` or `Option` (or another type \
                that implements `FromResidual`)"
            ),
        };
        let e = CompileError::new(tk, text).with_code(277);
        let (kind_of_value, kind_of_result) = (kind(ty).copied(), kind(result).copied());
        self.with_labels(e, question_mark::Wrong { value: ty, result, kind_of_value, kind_of_result, context })
            .raise()
    }
    fn is_async(&self) -> bool {
        self.coro.out != Ty::NONE
    }
    /// Is what is read the value of a constant, and no closure or `async` block in it?
    fn in_constant(&self) -> bool {
        self.cur.is_none() && !self.incl && !self.is_async()
    }
    /// What body this is, as rustc calls it.
    #[cold]
    fn where_it_is(&self) -> &'static str {
        if self.is_async() {
            return if self.cur.is_some_and(|f| self.g.fns[f].asyn) && self.vbase == 0 {
                "an async function"
            } else {
                "an async block"
            };
        }
        if self.incl {
            return "a closure";
        }
        if self.in_constant() {
            return "a constant";
        }
        if self.self_ty != Ty::NONE {
            "a method"
        } else {
            "a function"
        }
    }
    #[cold]
    pub(super) fn try_out(&mut self, t: Ty, tk: u32) -> Option<Ty> {
        self.fuel = FUEL;
        let tr = self.lang_trait(La::TRY).filter(|_| !self.is_var(t))?;
        if !self.may(tr.into(), t, 0) {
            return None;
        }
        Some(self.proj(self.g.traits[tr].t0, t, tk))
    }
    /// The same where only what comes after the block says what `t` is.
    #[cold]
    pub(super) fn try_late(&mut self, t: Ty, e: E, tk: u32) -> E {
        let o = self.proj(self.g.traits[self.lang_tr(La::TRY)].t0, t, tk);
        let e = self.coerce(e, o);
        self.try_wrap(t, e)
    }
    #[cold]
    pub(super) fn try_wrap(&mut self, t: Ty, e: E) -> E {
        let base = self.args.len();
        self.push_val(e);
        self.call_tr(self.lang_tr(La::TRY), 0, &[t], base, ND, Ty::NONE)
    }

    // ------------------------------------------------------------ derives
    /// The body of a derived fn, straight as IR; the parameters are in place.
    pub(super) fn derived(&mut self, f: FnId, ptys: &[Ty], pls: &[V]) {
        let g = self.g;
        let fun = g.fns[f];
        let ty = fun.self_ty;
        let ai = self.adt_of(ty).unwrap();
        let ad = g.adts[ai];
        self.p = fun.sig + 1;
        let tr = g.timpls[fun.home.expect_impl()].tr;
        if g.loud {
            self.st = crate::attr::derive_at(g, fun.sig, g.traits[tr].name);
        }
        let l = LANGS
            .iter()
            .enumerate()
            .position(|(i, _)| self.g.lang[i].peek() == tr.bits() && i >= La::EQ as usize)
            .unwrap() as u32;
        let one = |s: &mut Self, i: usize| {
            let e = s.deref(E::new(ptys[i], pls[i]));
            s.base(e)
        };
        let is = |x: La| l == x as u32;
        if is(La::DEFAULT) {
            let d = self.rdst;
            if ad.is_enum() {
                let v = (ad.variants..ad.variants + ad.nvariants)
                    .find(|v| g.variants[*v as usize].dflt)
                    .unwrap();
                if self.is_cenum(ty) {
                    let c = self.imm(g.disc(v as usize));
                    return self.ret_(E::new(ty, S(c)));
                }
                self.tag(mkdef(d::VARIANT, v), d, ty);
                return self.ret_(E::new(ty, Done));
            }
            if self.cls(ty) != Cls::Agg {
                return self.ret_(E::new(ty, Unit));
            }
            for i in ad.fields..ad.fields + ad.nfields {
                let (ft, p, o) = self.fplace(ty, d.p, d.off, i);
                let base = self.args.len();
                let agg = self.cls(ft) == Cls::Agg;
                let e = self.call_tr(tr, 0, &[ft], base, if agg { Dst { p, off: o } } else { ND }, Ty::NONE);
                self.put(Dst { p, off: o }, e);
            }
            return self.ret_(E::new(ty, Done));
        }
        if is(La::HASH) {
            let (a, am) = one(self, 0);
            let st = self.rv(E::new(ptys[1], pls[1]));
            let h = g.deref(ptys[1]).1;
            let hash = |s: &mut Self, t: Ty, v: V| {
                let base = s.args.len();
                s.push_arg(E::new(s.ptr_to(t, REF), v));
                s.push_arg(st);
                s.call_tr(tr, 0, &[t, h], base, ND, Ty::NONE);
            };
            self.variants(&ad, ty, a, &[], &mut |s, fi| {
                if let (NONE, Some(w)) = (fi, s.wide_disc(ty)) {
                    let e = s.temp(E::new(w, M(a.0, a.1)));
                    let L(p, _) = e.v() else { unreachable!() };
                    hash(s, w, S(p));
                    return;
                }
                if fi == NONE {
                    let (x, tt) = s.disc_at(ty, a.0, a.1);
                    let to = ad.int_type().unwrap_or(t::ISIZE);
                    let c = s.e1(op::CAST, to, x, tt.bits());
                    let e = s.temp(E::new(to, S(c)));
                    let L(p, _) = e.v() else { unreachable!() };
                    hash(s, to, S(p));
                    return;
                }
                let (ft, v) = s.part_at(ty, a.0, a.1, fi, am);
                let v = s.addr_of(E::new(ft, v));
                hash(s, s.sh(ft), v);
            });
            return self.ret_(Self::unit());
        }
        if is(La::DEBUG) {
            let (a, am) = one(self, 0);
            return self.debug(&ad, ty, a, am, E::new(ptys[1], pls[1]));
        }
        let ((a, am), (b, bm)) = (one(self, 0), one(self, 1));
        if is(La::EQ) {
            let no = self.label();
            // Numbers come first. If all are, the order does not show.
            let l = g.fields.slice(ad.f0 as usize, ad.nf as usize);
            let first = if l.len() > 1 && !l.iter().all(|f| f.ty.is_prim()) {
                crate::ceval::scalars(g, &ad)
            } else {
                vec![]
            };
            self.variants(&ad, ty, a, &first, &mut |s, fi| {
                if fi == NONE {
                    let ((x, tt), (y, _)) = (s.disc_at(ty, a.0, a.1), s.disc_at(ty, b.0, b.1));
                    let c = s.bin(op::EQ, tt, x, y);
                    s.br(false, c, no);
                    return;
                }
                let (ft, v) = s.part_at(ty, a.0, a.1, fi, am);
                let (_, w) = s.part_at(ty, b.0, b.1, fi, bm);
                let c = s.cmp_places(op::EQ, E::new(ft, v), E::new(ft, w));
                let c = s.s(c);
                s.br(false, c, no);
            });
            for (l, v) in [(0, 1), (no, 0)] {
                if l != 0 {
                    self.bind(l);
                }
                if !self.dead {
                    let v = S(self.imm(v));
                    self.ret_(E::new(t::BOOL, v));
                }
            }
            return;
        }
        // `Some(Ordering)` or `Ordering`.
        let part = is(La::PARTIAL_ORD);
        let ot = self.g.adts[self.lang_adt(La::ORDERING)].ty;
        let sm = self.g.variants[self.g.adts[self.lang_adt(La::OPTION)].variants as usize + 1].fields;
        let give = |s: &mut Self, v: Ref| {
            if part {
                let (d, rt) = (s.rdst, s.ret);
                let vi = s.g.adts[s.lang_adt(La::OPTION)].variants + 1;
                s.tag(mkdef(d::VARIANT, vi), d, rt);
                let (_, p, o) = s.fplace(rt, d.p, d.off, sm);
                s.put(Dst { p, off: o }, E::new(ot, S(v)));
                s.ret_(E::new(rt, Done));
            } else {
                s.ret_(E::new(ot, S(v)))
            }
        };
        self.variants(&ad, ty, a, &[], &mut |s, fi| {
            if fi == NONE {
                let wide = s.wide_disc(ty);
                let cmp = |s: &mut Self, o: u8| {
                    if let Some(w) = wide {
                        return s.wcmp(o, E::new(w, M(a.0, a.1)), E::new(w, M(b.0, b.1)));
                    }
                    let ((x, tt), (y, _)) = (s.disc_at(ty, a.0, a.1), s.disc_at(ty, b.0, b.1));
                    s.bin(o, tt, x, y)
                };
                let same = s.label();
                let more = s.label();
                let c = cmp(s, op::EQ);
                s.br(true, c, same);
                let c = cmp(s, op::GT);
                s.br(true, c, more);
                let v = s.imm(-1);
                give(s, v);
                s.bind(more);
                let v = s.imm(1);
                give(s, v);
                s.bind(same);
                return;
            }
            let (ft, v) = s.part_at(ty, a.0, a.1, fi, am);
            let (_, w) = s.part_at(ty, b.0, b.1, fi, bm);
            let base = s.args.len();
            s.push_ref(E::new(ft, v));
            s.push_ref(E::new(ft, w));
            let next = s.label();
            if part {
                let e = s.call_tr(tr, 0, &[ft, ft], base, s.rdst, Ty::NONE);
                s.must(s.ret, e.ty());
                let (d, rt) = (s.rdst, s.ret);
                let other = s.label();
                let opt = s.g.adts[s.lang_adt(La::OPTION)];
                let c = s.has(rt, d.p, d.off, opt.variants + 1);
                s.br(false, c, other);
                let (_, p, o) = s.fplace(rt, d.p, d.off, sm);
                let x = s.load(ot, p, o);
                let z = s.imm(0);
                let c = s.bin(op::EQ, ot, x, z);
                s.br(true, c, next);
                s.bind(other);
                s.ret_(E::new(rt, Done));
            } else {
                let e = s.call_tr(tr, 0, &[ft], base, ND, Ty::NONE);
                let x = s.s(e);
                let l = s.newlocal(ot, 0);
                s.set(l, x);
                let z = s.imm(0);
                let c = s.bin(op::EQ, ot, mk(LOC, l), z);
                s.br(true, c, next);
                s.ret_(E::new(ot, S(mk(LOC, l))));
            }
            s.bind(next);
        });
        let z = self.imm(0);
        if !self.dead {
            give(self, z);
        }
    }
    /// The place of a field for what is derived: of a copy, if the type is packed.
    pub(super) fn part_at(&mut self, ty: Ty, p: Ref, off: u32, fi: u32, m: Ref) -> (Ty, V) {
        let (ft, q, o) = self.fplace(ty, p, off, fi);
        if !self.pk || self.g.adts[self.adt_of(ty).unwrap()].repr & crate::attr::PACKED == 0 {
            return (ft, self.part_v(ty, ft, q, o, m));
        }
        let d = self.memlocal(ft);
        self.put(d, E::new(ft, L(q, o)));
        (ft, L(d.p, d.off))
    }
    /// Calls `each` for the fields of a struct; for an enum first for its tag (`NONE`), then for the fields of the
    /// variant it is. `first`: which fields come before the others of their variant, or nothing.
    fn variants(&mut self, ad: &Adt, ty: Ty, a: (Ref, u32), first: &[bool], each: &mut dyn FnMut(&mut Self, u32)) {
        let list = |from: u32, n: u32| {
            let l = from..from + n;
            let on = |i: &u32| first.is_empty() || first[(*i - ad.f0) as usize];
            l.clone().filter(on).chain(l.filter(move |i| !on(i)))
        };
        if !ad.is_enum() {
            for i in list(ad.fields, ad.nfields) {
                each(self, i);
            }
            return;
        }
        if ad.nvariants > 1 {
            each(self, NONE);
        }
        let out = self.label();
        for v in 0..ad.nvariants {
            let x = &self.g.variants[(ad.variants + v) as usize];
            if x.nfields == 0 {
                continue;
            }
            let next = self.label();
            if ad.nvariants > 1 {
                let c = self.has(ty, a.0, a.1, ad.variants + v);
                self.br(false, c, next);
            }
            for i in list(x.fields, x.nfields) {
                each(self, i);
            }
            if !self.dead {
                self.jmp(out);
            }
            self.bind(next);
        }
        self.bind(out);
    }
}

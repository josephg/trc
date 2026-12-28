//! Expressions with operators, by precedence, and assignments. What stands between operators is read by literals.rs and
//! postfix.rs.
use super::*;

impl<'g> Fx<'g> {
    /// `%` of floats: always that of `f64`, for which exact is exact.
    #[cold]
    pub(crate) fn frem(&mut self, ty: Ty, a: Ref, b: Ref) -> Ref {
        let t = self.sh(ty);
        let v = [a, b].map(|x| {
            E::new(
                t::F64,
                S(if t == t::F64 {
                    x
                } else {
                    self.e1(op::CAST, t::F64, x, ty.bits())
                }),
            )
        });
        let r = self.rt(crate::routines::FMOD, &v, t::F64);
        let r = self.s(r);
        if t == t::F64 {
            r
        } else {
            self.e1(op::CAST, ty, r, t::F64.bits())
        }
    }
    pub(super) fn bin(&mut self, o: u8, ty: Ty, a: Ref, b: Ref) -> Ref {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            let mut kd = self.kind(ty);
            if kd == 0 && (op::EQ..=op::GE).contains(&o) {
                kd = 8 | 7;
            }
            if kd != 0 {
                if let Some(v) = fold(o, x, y, kd) {
                    return self.imm(v);
                }
                if self.cmode && !self.dead {
                    if self.nochk() {
                        let y = if matches!(o, op::SHL | op::SHR) {
                            y & ((8 << (kd & 3)) - 1)
                        } else {
                            y
                        };
                        if let Some(v) = fold(crate::cg::wraps(o), x, y, kd) {
                            return self.imm(v);
                        }
                    }
                    if self.prom {
                        self.doubt(o, ty, x, y);
                    }
                    self.fails(|f| crate::ir::unfolded(o, x, y, kd, &f.tn(ty)));
                    return self.imm(0);
                }
            }
            self.doubt(o, ty, x, y);
        } else if o <= op::SHR && (!self.cmode || self.prom && ty.is_local()) {
            self.may_fail(o, ty, a, b);
        }
        if o == op::REM && !self.cmode && self.is_flo(ty) {
            return self.frem(ty, a, b);
        }
        let r = self.e2(o, ty, a, b);
        if o <= op::SHR {
            self.tell(pn::OP);
        }
        r
    }
    /// A left operand in memory: its type must be known here, the other operand does not settle it.
    #[cold]
    pub(super) fn known(&mut self, l: E) -> E {
        if self.wide(l.ty()) {
            return self.wread(l);
        }
        if !self.is_var(l.ty()) {
            return l;
        }
        // Every type that has operators is scalar; which one it is can wait, but not when the value is read.
        if !self.learn(l.ty()) {
            self.narrow_(l.ty());
            return E::new(l.ty(), S(self.s(l)));
        }
        if self.wide(l.ty()) {
            return self.wread(l);
        }
        self.rv(l)
    }
    pub(super) fn arith(&mut self, tk: u32, l: E, r: E, t0: u32) -> E {
        let o = (tk - k::STAR) as u8;
        self.hzv(l.v(), t0);
        if l.ty().is_local() && self.is_var(l.ty())
            || self.is_untold(r.ty()) && self.is_number(l.ty()) && !self.wide(l.ty())
        {
            return self.open_op(o, l, r);
        }
        if o == op::SHL || o == op::SHR {
            if r.ty().is_local() && self.is_var(r.ty()) {
                let v = self.newvar(true);
                self.unify(r.ty(), v);
            }
            self.need_num(l.ty(), false);
            self.need_num(r.ty(), false);
        } else {
            if self.strict && self.is_var(r.ty()) {
                self.room.opens.push((r.ty(), l.ty(), self.room.p - 1));
                let v = self.poison(l.ty());
                return E::new(l.ty(), v);
            }
            self.must_as_left(l.ty(), r.ty(), tk);
            if self.operand_is_no_number(l.ty(), o) {
                self.no_operator_for(l.ty(), tk);
            }
            if !((o == op::AND || o == op::OR || o == op::XOR) && self.sh(l.ty()) == t::BOOL)
                && self.need_num(l.ty(), o <= op::SUB)
            {
                let (a, b) = (self.s(l), self.s(r));
                return E::new(t::F16, S(self.half_op(o, a, b)));
            }
        }
        if !matches!(l.v(), S(_)) && self.wide(l.ty()) {
            return self.warith(o, l, r);
        }
        let (a, b) = (
            self.s(l),
            if (o == op::SHL || o == op::SHR) && self.wide(r.ty()) {
                self.wamount(
                    r,
                    if o == op::SHL {
                        crate::places::pn::SHL
                    } else {
                        crate::places::pn::SHR
                    },
                )
            } else {
                self.s(r)
            },
        );
        if o == op::SHL || o == op::SHR {
            // Shift amounts have their own type: range-check here unless constant.
            if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
                let kd = self.kind(l.ty());
                if kd != 0 {
                    if let Some(v) = fold(o, x, y, kd) {
                        return E::new(l.ty(), S(self.imm(v)));
                    }
                }
            }
        }
        E::new(l.ty(), S(self.bin(o, l.ty(), a, b)))
    }
    /// Full expression, including assignment.
    #[inline]
    pub fn expr(&mut self, want: Ty, dst: Dst) -> E {
        if self.dr {
            self.expr1::<true>(want, dst)
        } else {
            self.expr1::<false>(want, dst)
        }
    }
    /// The cursor is behind the type `ty` of a cast of a `from`, the `as` of which is at `at`.
    fn cast_has_size(&mut self, from: Ty, ty: Ty, at: u32) {
        if self.lacking(ty) && !self.granted(self.lang_tr(La::TSIZED), ty) {
            self.cast_without_size(from, ty, at);
        }
        self.with_size(ty, at + 1);
    }
    #[cold]
    fn cast_without_size(&mut self, from: Ty, ty: Ty, at: u32) -> ! {
        let start = crate::spans::operand_start(self.g, at);
        let text = format!("cast to unsized type: `{}` as `{}`", self.tn(from), self.tn(ty));
        let way = vec![crate::fail::Edit::before(at + 1, "&")];
        CompileError::new(start, text)
            .with_code(620)
            .marking(crate::marks::Extent::UpTo(self.p))
            .remark(crate::fail::Remark {
                level: "help",
                text: "consider casting to a reference instead".into(),
                ways: vec![way],
                applicability: crate::fail::Applicability::MaybeIncorrect,
                ..crate::fail::Remark::default()
            })
            .raise()
    }
    /// The cursor is at the sign of an assignment to `left`, which begins at `start` and is no place.
    #[cold]
    fn no_place(&mut self, left: E, start: u32) -> ! {
        let sign = self.t();
        let is_condition = [s::IF, s::WHILE].iter().any(|word| self.g.tok(start - 1) == kw(*word));
        if sign == k::EQ && is_condition {
            // `if 1 = x`: rustc tells only that it is no condition.
            let end = crate::marks::behind(self.g, self.p + 1, crate::marks::Extent::Expr, "");
            CompileError { tok: start, ..self.unlike(0, t::BOOL, t::UNIT) }
                .marking(crate::marks::Extent::UpTo(end))
                .raise();
        }
        if sign == k::EQ {
            self.not_assignable(start, self.p, 70);
        }
        if !self.prim(left.ty()) && !self.is_var(left.ty()) {
            let at = self.p;
            self.p += 1;
            let found = guard(|| self.over_assign(sign, left)).err();
            self.p = at;
            // Both are told.
            // Of what refers to a number rustc says only how to reach that.
            let of = self.sh(left.ty());
            let refers = mods(of) != 0 || self.implements_any(self.lang_tr(La::DEREF), of);
            if let Some(mut e) = found {
                if refers {
                    e.raise();
                }
                let no_place = guard(|| self.not_assignable(start, at, 67)).err();
                e.more.get_or_insert_default().next.extend(no_place);
                e.raise();
            }
        }
        self.not_assignable(start, self.p, 67)
    }
    /// `DR`: the value of `dr`. The way from here to `primary` is the hottest, and the same without it.
    pub(super) fn expr1<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        let ev0 = if self.tl_on { self.tl.at() as usize } else { usize::MAX };
        let (p0, n0, x0, bs, dead) = (self.p, self.pos(), self.b.extra.len(), self.block_start, self.dead);
        let d0 = if DR {
            (self.due(), self.recs(), self.b.ndrops)
        } else {
            (0, 0, 0)
        };
        let mut e = self.binary1::<DR>(1, want, dst);
        let t = self.t();
        if t.wrapping_sub(k::EQ) > k::OREQ - k::EQ {
            if (t == k::DOT2 || t == k::DOT2EQ) && self.on() {
                if matches!(e.v(), Done) {
                    let m = Mark { p: p0, n: n0, x: x0, bs, dead, due: d0.0, recs: d0.1, drops: d0.2, trail: ev0 };
                    e = self.start_again(&m);
                }
                self.range_from(&mut e, want);
            }
            return e;
        }
        // Assignment. The right side is evaluated before the place, so if parsing the place emitted
        // code, drop that code and parse the place again afterwards.
        if !matches!(e.v(), Var(_) | L(..) | F(..) | Unit)
            || matches!(e.v(), Unit)
                && (matches!(self.lk_any(e.ty()), Lt::FnDef(..)) && !self.names_place(p0)
                    || self.g.tok(self.p - 1).kind() == k::RP && !matches!(self.g.tok(p0).kind(), k::LP | k::STAR))
        {
            self.no_place(e, p0);
        }
        let lty = e.ty();
        let clean = self.pos() == n0;
        self.p += 1;
        let at = self.p;
        if t != k::EQ && self.on() && !self.prim(lty) {
            return self.over_assign(t, e);
        }
        let pl0 = if self.tl_on {
            let p = self.tl.pend.take();
            if clean {
                p
            } else {
                self.tl.cut(ev0 as u32);
                None
            }
        } else {
            None
        };
        let mut path = if DR { self.path_at(e) } else { NONE };
        if !clean && DR {
            self.forget(d0.0);
            self.trim_recs(d0.1);
            self.trim_paths(n0);
            let n = self.b.ndrops - d0.2;
            self.b.ndrops -= n;
            self.b.ncalls -= n;
        }
        if !clean {
            self.whalf.0 = NOREF;
            if !self.raws.is_empty() || !self.unal.is_empty() {
                self.cut_notes(n0);
            }
            self.b.cut(n0);
            self.again_due();
            self.b.extra.truncate(x0);
            self.block_start = bs;
            self.dead = dead;
            self.last_call = self.last_call.min(n0);
            self.last_side = self.last_side.min(n0);
            if self.incl {
                self.trim(n0);
            }
        }
        let agg = self.cls(lty) == Cls::Agg;
        let shift = t == k::SHLEQ || t == k::SHREQ;
        let (t0, hints) = (self.pos(), self.hinted);
        let mut r = self.expr1::<DR>(
            if shift || t != k::EQ && (self.strict || self.on() && self.is_blocklike(self.p)) {
                Ty::NONE
            } else {
                lty
            },
            ND,
        );
        if t != k::EQ && (self.hinted != hints || self.is_var(r.ty())) {
            self.guess = true;
        }
        // What stands in a variable may change while the place on the left is evaluated: by a call, a block or an
        // assignment in there.
        let var = agg
            && !clean
            && self.is_place(r)
            && (p0..at - 1).any(|q| match self.g.tok(q).kind() {
                k::LC | k::NTO | k::EQ..=k::OREQ => true,
                k::LP => {
                    q > p0 && matches!(self.g.tok(q - 1).kind(), k::IDENT | k::KW | k::GT | k::SHR | k::RP | k::RB)
                }
                _ => false,
            });
        if self.incl {
            r = self.lent_on(r, lty);
            self.note_value(r);
        }
        r = self.rv(r);
        if t == k::EQ {
            // Of the same type, too: a reference is lent on there.
            self.assigned_value = if r.ty() != lty { self.p } else { 0 };
            r = self.coerce(r, lty);
            self.assigned_value = 0;
        }
        if self.tl_on {
            self.tl.flush();
        }
        // Only the value says what is there: `*p.cast() = 1u8`.
        let (lty, agg, var) = if lty.is_local() && t == k::EQ {
            let l = self.sh(lty);
            (l, self.cls(l) == Cls::Agg, true)
        } else {
            (lty, agg, var)
        };
        if agg {
            if let M(p, o) = r.v() {
                if !clean && (rk(p) != ADDR || var) {
                    let d = self.memlocal(lty);
                    self.copy(lty, d.p, 0, p, o);
                    r.set_v(M(d.p, 0));
                }
            }
        }
        let t1 = self.pos();
        let pl = if clean {
            let _ = t0;
            e
        } else {
            let m = if DR { self.due() } else { 0 };
            if DR {
                if let M(p, o) = r.v() {
                    self.part(lty, p, o);
                }
            }
            let given = self.tl.val;
            let end = std::mem::replace(&mut self.p, p0);
            let e = self.binary1::<DR>(1, Ty::NONE, ND);
            self.p = end;
            self.tl.val = given;
            if e.ty().is_local() {
                let t = self.sh(e.ty());
                if t.is_local() {
                    self.unify(t, lty);
                }
            }
            if DR {
                self.land(m);
                path = self.path_at(e);
            }
            e
        };
        if self.tl_on {
            if clean {
                self.tl.pend = pl0;
            }
            self.tl.take_as(if t == k::EQ { trail::K::Set } else { trail::K::Change });
        }
        let pl = self.own(pl);
        self.hzv(r.v(), t1);
        if t == k::EQ {
            if DR {
                r = self.drop_old(pl, path, r);
            }
            self.assign(pl, r);
            if DR {
                self.filled(path);
            }
        } else {
            if self.on() && !self.prim(r.ty()) {
                // Not builtin after all: the place comes first. What is there so far is made again in that order.
                self.rewind(&Mark { p: p0, n: n0, x: x0, bs, dead, due: d0.0, recs: d0.1, drops: d0.2, trail: ev0 });
                let e = self.binary1::<DR>(1, Ty::NONE, ND);
                self.p = at;
                self.st = p0;
                return self.over_assign(t, e);
            }
            let cur = self.pre(pl);
            self.st = p0;
            let v = self.arith(t - k::MULEQ + k::STAR, cur, r, u32::MAX);
            self.assign(pl, v);
        }
        Self::unit()
    }
    pub(super) fn assign(&mut self, mut pl: E, r: E) {
        if let (Var(l), M(..) | Done) = (pl.v(), r.v()) {
            let y = &mut self.b.locals[l as usize];
            y.ty = pl.ty();
            y.flags |= MEM;
            pl.set_v(L(mk(ADDR, l), 0));
        }
        match pl.v() {
            Var(l) => {
                let mem = self.b.locals[l as usize].flags & MEM != 0;
                if mem {
                    return self.put(Dst { p: mk(ADDR, l), off: 0 }, r.typed(pl.ty()));
                }
                match self.rv(r).v() {
                    S(v) => self.set(l, v),
                    F(a, b) => {
                        if b == mk(LOC, l) {
                            let z = self.imm(0);
                            let b = self.e2(op::WADD, t::USIZE, b, z);
                            self.set(l, a);
                            self.set(l + 1, b);
                        } else {
                            self.set(l, a);
                            self.set(l + 1, b);
                        }
                    }
                    _ => {}
                }
            }
            L(p, off) => {
                if !self.raws.is_empty() {
                    self.raw_ok(p, pl.ty(), false);
                }
                self.put(Dst { p, off }, r.typed(pl.ty()));
            }
            F(..) => self.has_size(pl),
            _ => {}
        }
    }
    #[inline]
    pub(super) fn binary(&mut self, min: u8, want: Ty, dst: Dst) -> E {
        if self.dr {
            self.binary1::<true>(min, want, dst)
        } else {
            self.binary1::<false>(min, want, dst)
        }
    }
    fn binary1<const DR: bool>(&mut self, min: u8, want: Ty, dst: Dst) -> E {
        let m = if DR {
            (self.due(), self.tl.longer.len(), self.tl.brief.len())
        } else {
            (0, 0, self.tl.brief.len())
        };
        let st = self.p;
        let mut l = self.unary::<DR>(want, dst);
        if let Done = l.v() {
            if self.wide(l.ty()) {
                l.set_v(M(dst.p, dst.off));
            }
        }
        self.binary_since::<DR>(l, min, want, m, st)
    }
    /// `m`, `longer`, `brief`: `due` and how many there were of `Trail::longer` and `Trail::brief` when `l` began;
    /// `st`: where.
    pub(super) fn binary_since<const DR: bool>(
        &mut self,
        mut l: E,
        min: u8,
        want: Ty,
        (m, longer, brief): (usize, usize, usize),
        st: u32,
    ) -> E {
        let mut made = false;
        loop {
            if made && self.tl_on {
                self.tl_made(l.ty());
            }
            let t = self.t();
            if t == kw(s::AS) {
                let at = self.p;
                self.p += 1;
                let from = if self.tl_on { self.tl.here() } else { NONE };
                let ty = self.ty_unsized();
                if !ty.is_prim() && mods(ty) == 0 || ty == t::STR {
                    self.cast_has_size(l.ty(), ty, at);
                }
                if mods(ty) != 0 && l.ty().is_local() {
                    self.address(at, l.ty());
                }
                if self.tl_on && mods(ty) != 0 && self.g.deref(ty).0 > MUTREF {
                    self.tl_made_raw(from, at);
                }
                if self.lnt.is_some() {
                    self.advise_as(at, l.ty(), ty);
                }
                if !ty.is_prim() && l.ty().is_local() && self.untold_object(l.ty(), ty) {
                    l = self.late_cast_of(l, ty);
                    continue;
                }
                l = if ty.is_local() {
                    let from = self.sh(l.ty());
                    let l = self.open_cast(l, ty, want, min);
                    if self.tl_on && mods(ty) != 0 && mods(from) != 0 && self.der(from).0 > MUTREF {
                        self.tl_cast(ty, 0, false);
                    }
                    l
                } else if self.tl_on {
                    self.cast_said(l, ty, at + 1)
                } else if !ty.is_prim() && l.ty().is_local() {
                    self.cast_open(l, ty)
                } else {
                    self.cast(l, ty)
                };
                if matches!(self.t(), k::LT | k::SHL)
                    && !matches!(self.g.tok(self.p - 1).kind(), k::RP | k::RB | k::NTC)
                {
                    self.err("`<` after a cast is parsed as generics");
                }
                continue;
            }
            if t >= 64 {
                return l;
            }
            let pr = PREC[t as usize];
            if pr < min || pr == 0 {
                return l;
            }
            self.p += 1;
            made = true;
            if DR {
                if self.due() > m {
                    self.unextend(m);
                }
                if self.tl.longer.len() > longer {
                    self.tl.not_longer(longer);
                }
                // Nor does the right one's.
                (self.d.ext, self.d.under) = (false, false);
            }
            match pr {
                1 | 2 => {
                    // The rest is for `let_chain_on`.
                    if t == k::ANDAND && self.t() == kw(s::LET) {
                        self.p -= 1;
                        return l;
                    }
                    // Short circuit: keep the result as pending jumps.
                    if self.cmode {
                        l = self.truth(l);
                        if let S(c) = l.v() {
                            if let Some(v) = self.b.cval(c) {
                                let (d, n0, x0, bs, skip) = (
                                    self.dead,
                                    self.pos(),
                                    self.b.extra.len(),
                                    self.block_start,
                                    (v != 0) == (pr == 1),
                                );
                                self.dead |= skip;
                                let r = self.binary1::<DR>(pr + 1, t::BOOL, ND);
                                let r = self.truth(r);
                                self.dead = d;
                                if skip {
                                    self.b.cut(n0);
                                    self.again_due();
                                    self.b.extra.truncate(x0);
                                    self.block_start = bs;
                                    self.whalf.0 = NOREF;
                                    self.last_call = self.last_call.min(n0);
                                    self.last_side = self.last_side.min(n0);
                                } else {
                                    l = r;
                                }
                                continue;
                            }
                        }
                    }
                    if DR && self.due() > m {
                        l = self.rv(l);
                        self.leave(m);
                    }
                    let div = self.div;
                    let lab = if pr == 2 { self.unless(l) } else { self.when(l) };
                    if self.tl_on {
                        // What the left side has made ends with it.
                        if self.tl.brief.len() > brief {
                            self.tl_past(brief as u32, true);
                        }
                        self.room.tl.put(trail::K::Logic, pr as u8, self.room.p, 0, 0);
                    }
                    let old = if DR {
                        (std::mem::replace(&mut self.d.tail, m as u32), self.term(NONE))
                    } else {
                        Default::default()
                    };
                    let b = self.tl.brief.len() as u32;
                    let mut r = self.binary1::<DR>(pr + 1, t::BOOL, ND);
                    if self.tl_on {
                        self.tl_past(b, true);
                    }
                    if DR {
                        (self.d.tail, self.d.term) = old;
                    }
                    if DR && self.due() > m {
                        r = self.rv(r);
                        self.leave(m);
                    }
                    if self.tl_on {
                        self.room.tl.put(trail::K::LogicEnd, 0, self.room.p, 0, 0);
                    }
                    let J(c, l1) = self.boolv(r) else { unreachable!() };
                    let (t, f) = self.jl[l1 as usize];
                    if self.sh(r.ty()) == t::NEVER {
                        (self.dead, self.ghost) = (true, false);
                    }
                    self.div = div;
                    let mine = if pr == 2 { f } else { t };
                    if mine != 0 {
                        self.alias(mine, lab);
                    }
                    l = E::new(
                        t::BOOL,
                        if pr == 2 {
                            self.pend(c, t, lab)
                        } else {
                            self.pend(c, lab, f)
                        },
                    );
                }
                3 => {
                    let at = self.p - 1;
                    // `None::<u8>= x`: the `>` of the `>=` ended the arguments.
                    if self.eqp == at {
                        fail(at, "invalid left-hand side of assignment");
                    }
                    if t == k::LT && self.t() == half::MINUS {
                        fail(at, "unexpected token: `<-`");
                    }
                    if !self.castv.is_empty() {
                        self.told_op(at, l.ty());
                    }
                    if self.on() && !self.prim(l.ty()) {
                        self.st = st;
                        l = self.over_cmp(t, l);
                        continue;
                    }
                    let left = if self.tl_on {
                        self.tl_left(true)
                    } else {
                        Default::default()
                    };
                    // A place is only looked at if the type turns out to have a comparison of its own.
                    let held = matches!(l.v(), L(..)) && self.is_var(l.ty()) && !self.learn(l.ty());
                    if !held {
                        l = self.rv(l);
                    }
                    // One in memory, of a type that is not known yet: what is on the right may tell that it is no
                    // number.
                    let mut open = false;
                    if let M(..) = l.v() {
                        open = self.is_var(l.ty()) && !self.learn(l.ty());
                        if !open {
                            l = self.known(l);
                        }
                    }
                    if self.is_open_ptr(l.ty()) {
                        l = self.unpack(l);
                    }
                    let t0 = self.pos();
                    let r = self.binary1::<DR>(4, l.ty(), ND);
                    if self.tl_on {
                        self.tl_operands(left, at);
                    }
                    if !self.castv.is_empty() {
                        self.told_op(at | RIGHT, r.ty());
                    }
                    let late = r.ty().is_local() && self.compares_late((t - k::EQEQ) as u8 + op::EQ, l.ty(), r.ty());
                    if self.lnt.is_some() {
                        self.limits(t, st, at, l.ty());
                    }
                    // `key == "a"`: a `String` is only looked at, a `&str` is read, so what `key` is has to be known.
                    if held && self.on() && self.is_var(l.ty()) && mods(self.sh(r.ty())) != 0 {
                        let ty = l.ty();
                        self.casts.push((ty, at, Ty::NONE));
                    }
                    if held && (self.prim(r.ty()) || self.is_var(r.ty()) || !self.on() || mods(self.sh(r.ty())) != 0) {
                        l = self.rv(l);
                        open = matches!(l.v(), M(..));
                    }
                    if open && (self.prim(r.ty()) || self.is_var(r.ty()) || !self.on()) {
                        l = self.known(l);
                    }
                    if self.on()
                        && !self.prim(r.ty())
                        && !self.is_var(r.ty())
                        && mods(self.sh(l.ty())) == 0
                        && !matches!(self.lk_any(l.ty()), Lt::FnPtr(_, _))
                    {
                        let y = self.sh(r.ty());
                        let r = if mods(y) != 0 { self.rv(r) } else { self.at_place(r, y) };
                        self.hzv(l.v(), t0);
                        self.binat = at;
                        l = self.for_op(at, |f| f.cmp_places((t - k::EQEQ) as u8 + op::EQ, l, r));
                        continue;
                    }
                    let r = if self.sh(r.ty()) == t::NEVER
                        || !l.ty().is_prim() && {
                            let t = self.sh(l.ty());
                            if mods(t) != 0 {
                                self.der(t).0 >= CPTR
                            } else {
                                matches!(self.lk_any(t), Lt::FnPtr(_, _))
                            }
                        } {
                        self.coerce(r, l.ty())
                    } else {
                        r
                    };
                    if late || l.ty().is_local() && self.is_var(l.ty()) {
                        let r = self.rv(r);
                        self.hzv(l.v(), t0);
                        self.binat = at;
                        l = self.open_op((t - k::EQEQ) as u8 + op::EQ, l, r);
                        continue;
                    }
                    self.must_as_left(l.ty(), r.ty(), t);
                    let ty = self.sh(l.ty());
                    if is_odd(ty) {
                        self.hzv(l.v(), t0);
                        let o = (t - k::EQEQ) as u8 + op::EQ;
                        l = E::new(
                            t::BOOL,
                            S(if ty == t::F16 {
                                let (a, b) = (self.s(l), self.s(r));
                                self.half_op(o, a, b)
                            } else {
                                self.wcmp(o, l, r)
                            }),
                        );
                        if PREC[self.t().kind() as usize] == 3 {
                            self.err("comparison operators cannot be chained");
                        }
                        continue;
                    }
                    if mods(ty) != 0 && self.der(ty).0 > MUTREF && self.cls(ty) != Cls::Scalar {
                        self.hzv(l.v(), t0);
                        if self.kctx && !self.of_lib() {
                            self.err("pointers cannot be reliably compared during const eval");
                        }
                        let o = (t - k::EQEQ) as u8 + op::EQ;
                        l = self.fat_cmp(o, l, r);
                        if PREC[self.t().kind() as usize] == 3 {
                            self.err("comparison operators cannot be chained");
                        }
                        continue;
                    }
                    if mods(ty) != 0 && self.der(ty).0 <= MUTREF
                        || ty != t::NEVER && self.cls(ty) != Cls::Scalar
                        || !ty.is_prim() && !ty.is_local() && mods(ty) == 0
                    {
                        if !matches!(self.lk_any(ty), Lt::FnPtr(_, _)) {
                            let m = format!("type `{}` cannot be compared", self.tn(ty));
                            self.err(m);
                        }
                    }
                    if self.kctx && !self.of_lib() && (mods(ty) != 0 || matches!(self.lk_any(ty), Lt::FnPtr(_, _))) {
                        self.err("pointers cannot be reliably compared during const eval");
                    }
                    self.hzv(l.v(), t0);
                    let (a, b) = (self.s(l), self.s(r));
                    l = E::new(t::BOOL, S(self.bin((t - k::EQEQ) as u8 + op::EQ, ty, a, b)));
                    if PREC[self.t().kind() as usize] == 3 {
                        self.err("comparison operators cannot be chained");
                    }
                }
                _ => {
                    let at = self.p - 1;
                    let left = if self.tl_on {
                        self.tl_left(false)
                    } else {
                        Default::default()
                    };
                    if !self.castv.is_empty() {
                        self.told_op(at, l.ty());
                    }
                    l = self.rv(l);
                    if let M(..) = l.v() {
                        l = self.known(l);
                    }
                    self.learn(l.ty());
                    let waits = l.ty().is_local() && self.refers_to_open(l.ty());
                    if l.ty().is_local() && mods(self.sh(l.ty())) != 0 && !waits {
                        l = self.known_ref(l);
                    }
                    let own = self.on() && !self.prim(l.ty());
                    let given = self.tl.given.len();
                    if own {
                        if self.tl_on {
                            self.tl.arg();
                        }
                        l = self.over_left(l);
                    }
                    // Whatever ends the right side early drops the left one.
                    let m0 = if DR && own {
                        let m = self.due();
                        if let L(p, o) | M(p, o) = l.v() {
                            self.part(l.ty(), p, o);
                            if self.d.term.st != 0 && self.due() > m {
                                self.left(st, pr);
                            }
                        }
                        m
                    } else {
                        usize::MAX
                    };
                    let (t0, hints) = (self.pos(), self.hinted);
                    let r = self.binary1::<DR>(
                        pr + 1,
                        if own || pr == 7 || self.strict || self.on() && self.is_blocklike(self.p) {
                            Ty::NONE
                        } else if self.sh(l.ty()) == t::NEVER {
                            want
                        } else {
                            l.ty()
                        },
                        ND,
                    );
                    if self.hinted != hints || r.ty().is_local() && self.is_var(r.ty()) {
                        self.guess = true;
                    }
                    let r = self.rv(r);
                    if !self.castv.is_empty() {
                        self.told_op(at | RIGHT, r.ty());
                    }
                    if DR && own {
                        self.land(m0);
                    }
                    let own = if waits {
                        l = self.told_by_right(t, l, r.ty());
                        !self.prim(l.ty())
                    } else {
                        own
                    };
                    self.st = st;
                    self.binat = at;
                    l = if own || self.on() && !self.prim(r.ty()) {
                        self.over_bin((t, at), l, r, t0, given)
                    } else {
                        if self.tl_on && waits {
                            self.tl_arith(given, at);
                        } else if self.tl_on {
                            self.tl_operands(left, at);
                        }
                        self.arith(t, l, r, t0)
                    };
                }
            }
        }
    }
    #[cold]
    #[inline(never)]
    pub(super) fn deep(&self) -> ! {
        self.err("nested too deeply")
    }
    pub(super) fn unary<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        if crate::par::here() < self.low {
            self.deep();
        }
        self.tl.val = NONE;
        let t = self.t();
        match t.kind() {
            k::MINUS => {
                self.p += 1;
                if DR {
                    (self.d.ext, self.d.under) = (false, false);
                }
                let tk = self.p;
                let lit = self.under_minus(tk);
                let hint = if self.untold_operand(tk) { Ty::NONE } else { want };
                let e = self.unary::<DR>(hint, ND);
                let e = if self.sh(e.ty()) == t::NEVER {
                    self.coerce(e, want)
                } else {
                    e
                };
                self.as_wanted(e.ty(), want);
                self.st = tk - 1;
                if self.is_var(e.ty()) && !self.learn(e.ty()) {
                    if self.of_never(tk) {
                        return Self::never();
                    }
                    if self.told_late(e.ty(), tk) {
                        return self.over_un(La::NEG, e);
                    }
                }
                if self.on() && !self.prim(e.ty()) {
                    return self.over_un(La::NEG, e);
                }
                self.need_num(e.ty(), true);
                self.negs.push((e.ty(), tk));
                if self.tl_on {
                    self.tl_made(e.ty());
                }
                if self.wide(e.ty()) {
                    let e = self.rv(e);
                    return self.wneg(e, lit);
                }
                let a = self.s(e);
                if let Some(v) = self.b.cval(a) {
                    if is_float(self.sh(e.ty())) {
                        let v = self.fneg(e.ty(), v);
                        return E::new(e.ty(), S(self.imm(v)));
                    }
                    // The literal 2^(n-1) is only legal under a minus sign, so fold without a range check there.
                    let kd = self.kind(e.ty());
                    if self.g.tok(tk).kind() == k::INT
                        || self.g.tok(tk).kind() == k::INTBIG
                        || kd != 0 && v != wrap(1 << 63 >> (64 - (8 << (kd & 3))), kd)
                    {
                        return E::new(e.ty(), S(self.imm(v.wrapping_neg())));
                    }
                    if self.cmode && kd == 0 {
                        return E::new(e.ty(), S(self.imm(-v)));
                    }
                    if !self.cmode {
                        self.doubt(op::SUB, e.ty(), 0, v);
                    }
                }
                if self.sh(e.ty()) == t::F16 {
                    return E::new(t::F16, S(self.half_neg(a)));
                }
                if (rk(a) == LOC || e.ty().is_local()) && !self.cmode {
                    let z = self.imm(0);
                    self.may_fail(op::SUB, e.ty(), z, a);
                }
                let v = self.e1(op::NEG, e.ty(), a, 0);
                self.tell(pn::OP);
                E::new(e.ty(), S(v))
            }
            k::BANG => {
                self.p += 1;
                if DR {
                    (self.d.ext, self.d.under) = (false, false);
                }
                let tk = self.p;
                let hint = if self.untold_operand(tk) { Ty::NONE } else { want };
                let e = self.unary::<DR>(hint, ND);
                let e = self.pre(e);
                self.as_wanted(e.ty(), want);
                if self.tl_on {
                    self.room.tl.not(self.room.p);
                }
                if self.sh(e.ty()) == t::NEVER {
                    return e;
                }
                if self.tl_on && !(self.on() && !self.prim(e.ty())) {
                    self.tl_made(e.ty());
                }
                if self.sh(e.ty()) == t::BOOL {
                    let J(c, l) = self.boolv(e) else { unreachable!() };
                    let (t, f) = self.jl[l as usize];
                    let c = self.not(c);
                    return E::new(t::BOOL, if l == 0 { S(c) } else { self.pend(c, f, t) });
                }
                if self.is_var(e.ty()) && !self.learn(e.ty()) {
                    if self.of_never(tk) {
                        return Self::never();
                    }
                    if self.told_late(e.ty(), tk) {
                        return self.over_un(La::NOT, e);
                    }
                }
                if self.on() && !self.prim(e.ty()) {
                    return self.over_un(La::NOT, e);
                }
                self.need_num(e.ty(), false);
                if self.wide(e.ty()) {
                    return self.wnot(e);
                }
                let a = self.s(e);
                let kd = self.kind(e.ty());
                if let Some(v) = self.b.cval(a) {
                    if kd != 0 {
                        return E::new(e.ty(), S(self.imm(wrap(!v, kd))));
                    }
                }
                E::new(e.ty(), S(self.e1(op::NOT, e.ty(), a, 0)))
            }
            k::STAR => {
                let tk0 = self.p;
                let raw = self.rawp == tk0; // before the operand has others
                self.p += 1;
                let lent = matches!(self.g.tok(tk0 - 1).kind(), k::AND | k::ANDAND);
                self.lent_star = if lent { self.p } else { 0 };
                let under = DR && self.d.under;
                if DR {
                    self.d.ext = false;
                }
                let e = self.unary::<DR>(Ty::NONE, ND);
                let promoted = std::mem::take(&mut self.lent_star) == NONE;
                if self.p == tk0 + 2 || !self.is_place(e) {
                    self.begin(e);
                }
                if self.uasg == self.p {
                    self.risky(UREAD, tk0);
                }
                let mut ty = self.sh(e.ty());
                if mods(ty) == 0 && self.learn(ty) {
                    ty = self.sh(ty);
                }
                if mods(ty) == 0 {
                    self.ufld.0 = 0;
                    if DR {
                        self.d.extm = under;
                    }
                    if promoted || lent && self.tl_on && self.lasting_const(tk0 + 1, ty) {
                        self.lent_star = NONE;
                    }
                    self.st = tk0;
                    let e = self.over_deref(e);
                    self.lent_star = 0;
                    if DR {
                        self.d.extm = false;
                    }
                    if let Some(e) = e {
                        return e;
                    }
                    if self.is_var(ty) && !matches!(self.lk(ty), Lt::IntVar | Lt::FloatVar) {
                        self.untold_of(tk0 + 1, self.p - 1);
                    }
                    let m = format!("type `{}` cannot be dereferenced", self.tn(ty));
                    fail(tk0, m);
                }
                if self.der(ty).0 > MUTREF && !raw {
                    if !self.uns {
                        self.risky("dereference of raw pointer", tk0);
                        self.note_risk(tk0, fallen::Kind::Deref, self.der(ty).1);
                    }
                    self.starred(tk0, ty);
                    if let S(r) = e.v() {
                        if self.b.cval(r) == Some(0) {
                            let t = self.der(ty).1;
                            self.deref_null(tk0, t);
                        }
                    }
                }
                let raw = self.ub && self.der(ty).0 > MUTREF;
                if self.tl_on && self.tl.pend.is_none() {
                    self.tl.temp(tk0, ty);
                }
                let e = if self.incl && self.der(ty).0 > MUTREF {
                    self.raw_value(e)
                } else {
                    e
                };
                let e = self.deref(e);
                if raw {
                    self.note_raw(e, tk0)
                } else {
                    e
                }
            }
            k::AND | k::ANDAND => {
                let amp = self.p;
                self.p += 1;
                // `&raw const place`
                let raw = self.t().kind() == k::IDENT
                    && matches!(self.peek(1), x if x == kw(s::CONST) || x == kw(s::MUT))
                    && t == k::AND
                    && self.g.name(self.t().payload()) == "raw";
                if raw {
                    self.p += 1;
                    if self.eat(kw(s::CONST)) {}
                }
                let m = self.eat(kw(s::MUT));
                if raw {
                    self.rawp = self.raw_from(self.p);
                }
                if m {
                    self.mutp = self.p;
                }
                let kd = if m { MUTREF } else { REF };
                let mut iw = Ty::NONE;
                if want != Ty::NONE {
                    let w = self.sh(want);
                    if mods(w) != 0 {
                        let (_, i) = self.der(w);
                        let i = self.sh(i);
                        iw = if t == k::ANDAND {
                            if mods(i) != 0 {
                                self.der(i).1
                            } else {
                                Ty::NONE
                            }
                        } else {
                            i
                        };
                    }
                }
                if !m && !raw && !self.cmode && self.promotable() {
                    if t == k::ANDAND && !self.unsure {
                        self.p -= 1;
                        return self.promoted2(want);
                    }
                    let q = self.p;
                    if self.tl_on {
                        // The value that was read before is not what is lent.
                        self.tl.flush();
                        self.tl.val = NONE;
                    }
                    let e = self.promoted(iw);
                    let e = if iw != Ty::NONE && self.g.tok(q).kind() == k::LC {
                        self.block_tail(iw, e)
                    } else {
                        e
                    };
                    // What is promoted is no loan of a place that ends.
                    let n = self.tl.here();
                    if self.tl_on {
                        self.tl.lent(trail::K::Ref, amp);
                    }
                    let r = E::new(self.ptr_to(self.sh(e.ty()), REF), self.addr_of(e));
                    if self.tl_on {
                        self.tl.point(n, amp, r.ty());
                    }
                    if t != k::ANDAND {
                        return r;
                    }
                    let v = self.addr_of(r);
                    let r = E::new(self.ptr_to(r.ty(), REF), v);
                    if self.tl_on {
                        // The inner pointer is promoted, too: this one leads to no place that ends.
                        self.tl.flush();
                        let n = self.tl.root(trail::El::Temp, r.ty());
                        self.tl.made(n, amp);
                    }
                    return r;
                }
                let ext = DR && (self.d.ext || self.d.under);
                if DR {
                    self.d.under = ext;
                }
                let q = self.p;
                let e = self.unary::<DR>(iw, ND);
                let e = if iw != Ty::NONE
                    && !raw
                    && matches!(self.g.tok(q), t if t.kind() == k::LC || t == kw(s::MATCH) || t == kw(s::IF)
                        || t == kw(s::UNSAFE))
                    || iw != Ty::NONE && !raw && self.g.tok(self.p - 1) == kw(s::AWAIT)
                {
                    self.block_tail(iw, e)
                } else {
                    e
                };
                let e = if self.sh(e.ty()) == t::NEVER && self.yields(q) {
                    let v = self.newvar(false);
                    self.coerce(e, v)
                } else {
                    e
                };
                let n = if self.tl_on && !raw {
                    self.tl_placed(e.ty())
                } else {
                    NONE
                };
                let place = self.tl.pend.filter(|_| raw).map(|p| p.node);
                if self.tl_on {
                    self.tl_val(e);
                    if self.sh(e.ty()) == t::NEVER {
                        self.tl_ends(t::NEVER);
                    }
                    self.tl.lent(
                        if m {
                            trail::K::Mut
                        } else if raw {
                            trail::K::Look
                        } else {
                            trail::K::Ref
                        },
                        amp,
                    );
                }
                if DR {
                    self.d.extm = ext;
                }
                if raw && !self.raw_place(q) {
                    fail(q, "cannot take address of a temporary");
                }
                let e = if m && self.on() { self.own(e) } else { e };
                if self.pk && !raw {
                    self.aligned(e);
                }
                // A place that is lent is not read.
                if self.cmode && self.g.tok(self.p - 2) == k::DOT {
                    if let Some(i) = self.b.insts.last_mut().filter(|i| i.op == op::TRAP && i.x == 2) {
                        *i = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };
                    }
                }
                if self.cmode
                    && (m || {
                        let t = self.sh(e.ty());
                        t.is_local() || self.g.cells(t)
                    })
                {
                    self.cmut = true;
                }
                if raw && !self.is_place(e) && e.v() != Unit && self.sh(e.ty()) != t::NEVER {
                    self.p = q;
                    self.err("cannot take address of a temporary");
                }
                let v = if raw { self.addr_of0(e) } else { self.addr_of(e) };
                if DR && self.cmode && !raw && !ext && (m || self.d.unit != self.p) {
                    self.brief(e, v, m);
                }
                let v = if self.cmode && !m && !raw {
                    self.not_written(v, e.ty())
                } else {
                    v
                };
                if DR {
                    self.d.extm = false;
                }
                if self.incl {
                    self.note_ref(v, kd, e.ty());
                }
                if m && self.kctx {
                    if let S(a) = v {
                        let t = self.sh(e.ty());
                        if t.is_local() || self.g.needs_drop(t) {
                            self.lents.push(a);
                        }
                    }
                }
                let mut r = E::new(
                    self.ptr_to(
                        self.sh(e.ty()),
                        if raw {
                            if m {
                                CPTR + 1
                            } else {
                                CPTR
                            }
                        } else {
                            kd
                        },
                    ),
                    v,
                );
                if self.tl_on {
                    match place {
                        Some(place) => self.tl_raw_lent(place, amp, r.ty()),
                        None => self.tl.point(if raw { NONE } else { n }, amp, r.ty()),
                    }
                    if !raw && self.tl.passes(n) && !self.lasting(q, m) {
                        if ext {
                            self.tl.lasts(n)
                        } else {
                            self.tl.passing(n)
                        }
                    }
                }
                if t == k::ANDAND {
                    let v = self.addr_of(r);
                    r = E::new(self.ptr_to(r.ty(), REF), v);
                    if self.tl_on {
                        self.tl_twice(amp, r.ty(), ext);
                    }
                }
                r
            }
            // Half of all operands are variables and small numbers: no expected type or destination matters to the
            // first, and nothing to follow it needs a look ahead. The one keyword that is a variable is `self`:
            // `return` is none, also where there is an `r#return`. A name that came later than `G::nsym` has no place
            // in `scope`: that is only in an expansion, behind `fast`.
            k::IDENT | k::KW
                if self.scope.get(t.payload() as usize).is_some_and(|var| *var != 0)
                    && (t.kind() == k::IDENT || t == kw(s::SELF))
                    && !matches!(self.peek(1), n if n == k::PATH || n.kind() == k::LC && !self.nostruct)
                    && self.p < self.fast =>
            {
                self.p += 1;
                let i = self.scope[t.payload() as usize] - 1;
                if self.tl_on {
                    self.tl_var(self.p - 1, i);
                }
                let x = self.vars[i as usize];
                if DR {
                    self.d.extm = self.d.under;
                    (self.d.ext, self.d.under) = (false, false);
                }
                let e = self.postfix::<DR>(x, want, self.p - 1);
                if DR {
                    self.d.extm = false;
                }
                e
            }
            k::INT if !DR => {
                self.p += 1;
                let next = self.t();
                let ty = self.intty(if next == k::DOT || next == kw(s::AS) {
                    Ty::NONE
                } else {
                    want
                });
                let e = self.int(ty, t.payload() as u128, self.p - 1);
                self.postfix::<DR>(e, Ty::NONE, self.p - 1)
            }
            _ => {
                let st = self.p;
                self.st = st;
                if self.tl_on {
                    self.tl.flush();
                }
                // No destination for a number or a pointer: this may be the left side of an operator that makes one of
                // a struct.
                let whole = want;
                let (want, dst) = if dst.p != NOREF || want != Ty::NONE {
                    if self.reshaped(want) || self.lone() {
                        (Ty::NONE, ND)
                    } else if dst.p != NOREF && want != Ty::NONE && self.prim(want) {
                        (want, ND)
                    } else {
                        (want, dst)
                    }
                } else {
                    (want, dst)
                };
                if !DR {
                    let e = self.primary(want, dst);
                    return self.postfix::<DR>(e, whole, st);
                }
                let (ext, under) = (std::mem::take(&mut self.d.ext), std::mem::take(&mut self.d.under));
                if ext || under {
                    let more = !(ext && self.wrapped_path()) && self.more();
                    let t = self.t().kind();
                    (self.d.ext, self.d.under) = (
                        ext && !more
                            && (matches!(
                                t,
                                k::IDENT | k::PATH | k::LT | k::SHL | k::LP | k::LB | k::LC | k::MACID | k::NTO
                            ) || t == k::ODD
                                || t == k::LIFE && self.peek(2).kind() == k::LC
                                || t == k::KW
                                    && !matches!(
                                        self.t().payload(),
                                        s::MOVE | s::LOOP | s::WHILE | s::FOR | s::BREAK | s::RETURN | s::CONTINUE
                                    )),
                        under
                            && matches!(t, k::LP | k::MACID | k::NTO)
                            && (!more || t != k::MACID && self.only_fields(self.p + self.t().payload() + 1)),
                    );
                    if more {
                        self.d.ext = false;
                    }
                }
                let e = self.primary(want, dst);
                if DR {
                    self.d.extm = under;
                }
                let e = self.postfix::<DR>(e, whole, st);
                if DR {
                    self.d.extm = false;
                }
                e
            }
        }
    }
    /// Is there a name of one token, say `None`, before `.`, `?` or an operator?
    #[inline]
    pub(super) fn lone(&self) -> bool {
        self.t().kind() == k::IDENT && {
            let u = self.peek(1);
            u == k::DOT || u == odd::QUEST || u < 64 && PREC[u as usize] >= 3
        }
    }
    /// Where the operand at `q` begins if it is in parentheses or an argument of a macro as a whole.
    #[cold]
    #[inline(never)]
    pub(crate) fn raw_from(&self, mut q: u32) -> u32 {
        loop {
            let t = self.g.tok(q);
            if !matches!(t.kind(), k::LP | k::NTO) {
                return q;
            }
            let n = self.g.tok(q + t.payload() + 1);
            if matches!(n.kind(), k::DOT | k::LB | k::LP) || n == odd::QUEST {
                return q;
            }
            q += 1;
        }
    }
    /// Is the operand of a `&raw`, from `q` to the cursor, a place that has a name, or something behind a pointer?
    #[cold]
    #[inline(never)]
    fn raw_place(&mut self, mut q: u32) -> bool {
        let (g, mut end) = (self.g, self.p);
        while matches!(g.tok(q).kind(), k::LP | k::NTO) && q + g.tok(q).payload() + 1 == end {
            q += 1;
            end -= 1;
        }
        let after = |q: u32| q + g.tok(q).payload() + 1;
        let mut p = match g.tok(q).kind() {
            k::STAR => return true,
            k::MACID if after(q + 2) == end => return true,
            k::LP | k::NTO | k::LB | k::LC => after(q),
            k::LT | k::SHL => g.skip_angles(q),
            _ => q + 1,
        };
        while g.tok(p) == k::PATH {
            p = match g.tok(p + 1).kind() {
                k::LT | k::SHL => g.skip_angles(p + 1),
                _ => p + 2,
            };
        }
        if g.tok(p).kind() == k::NTC {
            p += 1;
        }
        // What begins with a name: is that one of a variable or static?
        let mut named = false;
        let (at, stop, ns) = (self.p, self.stop, self.nostruct);
        if matches!(g.tok(q).kind(), k::IDENT | k::PATH)
            || matches!(g.tok(q), x if x == kw(s::SELF) || x == kw(s::CRATE) || x == kw(s::SUPER))
        {
            let m = self.mark();
            self.p = q;
            named = match self.path() {
                P::Var(_) => true,
                P::Def(_, v) => dk(v) == d::CONST && g.consts[ConstId::of(v)].kind.is_static(),
                P::Mac => {
                    self.rewind(&m);
                    self.p = at;
                    return true;
                }
                _ => false,
            };
            self.rewind(&m);
        }
        if matches!(g.tok(q).kind(), k::LP | k::NTO) {
            self.p = p - 1;
            named = self.raw_place(q + 1);
            self.p = at;
        }
        if g.tok(q).kind() == k::MACID {
            let (a, b, after) = self.mac_ahead(q);
            (self.p, p) = (b, after);
            named = self.raw_place(a);
            self.p = at;
        }
        // Fields and elements of what comes before the first of them.
        let mut parts = vec![];
        while p < end {
            match g.tok(p).kind() {
                k::DOT
                    if matches!(g.tok(p + 1).kind(), k::INT | k::FLOAT)
                        || g.tok(p + 1).kind() == k::IDENT && !matches!(g.tok(p + 2).kind(), k::LP | k::PATH) =>
                {
                    parts.push(p);
                    p += 2;
                }
                k::LB => {
                    parts.push(p);
                    p = after(p);
                }
                _ => {
                    parts.clear();
                    named = false;
                    p = match g.tok(p).kind() {
                        k::DOT => {
                            p += 2;
                            if g.tok(p) == k::PATH {
                                p = g.skip_angles(p + 1);
                            }
                            if g.tok(p).kind() == k::LP {
                                after(p)
                            } else {
                                p
                            }
                        }
                        k::LP | k::LC => after(p),
                        _ if g.tok(p) == odd::QUEST => p + 1,
                        _ => {
                            self.p = at;
                            return false;
                        }
                    };
                }
            }
        }
        let ok = named
            || parts.iter().any(|&x| {
                let m = self.mark();
                (self.p, self.stop) = (q, x);
                let b = if self.dr {
                    self.unary::<true>(Ty::NONE, ND)
                } else {
                    self.unary::<false>(Ty::NONE, ND)
                };
                let t = self.sh(b.ty());
                self.rewind(&m);
                mods(t) != 0
                    || self.on()
                        && self.has_lang(La::DEREF, t)
                        && !(g.tok(x).kind() == k::LB && self.has_lang(La::INDEX, t))
            });
        (self.p, self.stop, self.nostruct) = (at, stop, ns);
        ok
    }
    /// Does a postfix operator follow the primary at the cursor?
    pub(super) fn more(&self) -> bool {
        let q = if matches!(self.t().kind(), k::LP | k::LB | k::LC | k::NTO) {
            self.p + self.t().payload() + 1
        } else if self.is_blocklike(self.p) {
            self.stmt_end(self.p)
        } else {
            return self.reshaped(Ty::NONE);
        };
        // What the end of a block borrows ends with it if an operator takes that.
        let block = self.g.tok(q - 1).kind() == k::RC;
        self.follows(q) || block && PREC[self.g.tok(q) as usize & 63] != 0
    }
    pub(super) fn follows(&self, q: u32) -> bool {
        let u = self.g.tok(q);
        u == k::DOT || u == odd::QUEST || matches!(u.kind(), k::LB | k::LP)
    }
    /// Is all that comes a call of a path in parentheses, `(Some)(&x)`? That extends what it borrows as `Some(&x)`
    /// does. The path is then next, and `Drops::wraps` behind the parentheses.
    fn wrapped_path(&mut self) -> bool {
        let g = self.g;
        if self.t().kind() != k::LP {
            return false;
        }
        let end = self.p + self.t().payload();
        let call = end + 1;
        if g.tok(call).kind() != k::LP
            || self.follows(call + g.tok(call).payload() + 1)
            || !trail::names_tuple(g, self.p + 1, end)
        {
            return false;
        }
        self.p += 1;
        self.d.wraps = call;
        true
    }
    /// Is there a `ref` in the pattern from `q` to `end` that is for a part of the value itself? One behind an `&` is
    /// for what that leads to, and one behind `a @` does not count, as `a` takes the value.
    pub(crate) fn binds_by_ref(&self, mut q: u32, end: u32) -> bool {
        let g = self.g;
        while q < end {
            let t = g.tok(q);
            q += 1;
            if t == kw(s::REF) {
                return true;
            }
            if t.kind() == k::IDENT && g.tok(q) == k::AT {
                q += 1;
            } else if !matches!(t, k::AND | k::ANDAND) {
                continue;
            }
            while matches!(g.tok(q), k::AND | k::ANDAND) || g.tok(q) == kw(s::MUT) {
                q += 1;
            }
            // A name, a path, and what is in brackets behind it.
            while q < end && matches!(g.tok(q).kind(), k::IDENT | k::KW | k::PATH) {
                q += 1;
            }
            if q < end && matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::NTO) {
                q += g.tok(q).payload() + 1;
            }
        }
        false
    }
    /// Is there an `&` or a macro in the statement at `q`?
    pub(super) fn may_borrow(&self, mut q: u32) -> bool {
        // Where the groups end that are open.
        let mut end = q;
        loop {
            let t = self.g.tok(q);
            match t.kind() {
                k::AND | k::ANDAND | k::MACID => return true,
                k::LP | k::LB | k::LC | k::NTO => end = end.max(q + t.payload()),
                k::SEMI if q >= end => return false,
                k::EOF => return false,
                _ => {}
            }
            q += 1;
        }
    }
    /// Is all that follows at `q` fields and indices, up to an operator?
    #[cold]
    pub(super) fn only_fields(&self, mut q: u32) -> bool {
        loop {
            let t = self.g.tok(q);
            if t.kind() == k::LB {
                q += t.payload() + 1;
                continue;
            }
            if t != k::DOT {
                return t.kind() != k::LP && t != odd::QUEST;
            }
            if !matches!(self.g.tok(q + 1).kind(), k::IDENT | k::INT | k::FLOAT)
                || matches!(self.g.tok(q + 2), k::PATH)
                || self.g.tok(q + 2).kind() == k::LP
            {
                return false;
            }
            q += 2;
        }
    }
    /// The position after the closure whose parameters begin at `q` if it has a return type, so that its body is a
    /// block; else 0.
    #[inline(never)]
    pub(crate) fn past_closure(&self, mut q: u32) -> u32 {
        let g = self.g;
        if g.tok(q) == k::OR {
            q += 1;
            while g.tok(q) != k::OR {
                match g.tok(q).kind() {
                    k::LP | k::LB | k::LC | k::NTO => q += g.tok(q).payload(),
                    k::EOF | k::RP | k::RC => return 0,
                    _ => {}
                }
                q += 1;
            }
        }
        if g.tok(q + 1) != k::ARROW {
            return 0;
        }
        q = g.skip_ty(q + 2);
        if g.tok(q).kind() == k::LC {
            q + g.tok(q).payload() + 1
        } else {
            0
        }
    }
    /// Does what follows the primary at the cursor (`.`, `[`, `as`, or an operator that a `bool` or, if it comes from
    /// an impl, anything else cannot come from) change its type? Then neither the expected type nor the destination of
    /// the whole expression applies to it.
    fn reshaped(&self, want: Ty) -> bool {
        let t = self.t();
        let mut q = self.p;
        match t.kind() {
            k::INT | k::INTBIG | k::FLOAT => return matches!(self.g.tok(q + 1), x if x == kw(s::AS) || x == k::DOT),
            k::LP | k::LB | k::LC | k::NTO => q += t.payload() + 1,
            k::MACID => q += self.peek(2).payload() + 3,
            k::LIFE => q = self.stmt_end(q + 2),
            k::OR | k::OROR => {
                q = self.past_closure(q);
                if q == 0 {
                    return false;
                }
            }
            k::KW
                if matches!(t.payload(), s::MOVE | s::ASYNC | s::STATIC) && {
                    q += 1;
                    if self.g.tok(q) == kw(s::MOVE) {
                        q += 1;
                    }
                    matches!(self.g.tok(q), k::OR | k::OROR)
                } =>
            {
                q = self.past_closure(q);
                if q == 0 {
                    return false;
                }
            }
            k::IDENT | k::KW | k::LT | k::SHL | k::PATH => {
                q = self.p;
                if t.kind() == k::KW && matches!(t.payload(), s::IF | s::MATCH | s::UNSAFE | s::LOOP | s::CONST) {
                    q = self.stmt_end(q);
                } else {
                    q = if t == k::LT || t == k::SHL {
                        self.g.skip_angles(q)
                    } else {
                        q + (t != k::PATH) as u32
                    };
                    let q0 = q;
                    while self.g.tok(q) == k::PATH {
                        if matches!(self.g.tok(q + 1), k::LT | k::SHL) {
                            q = self.g.skip_angles(q + 1);
                        } else {
                            q += 2;
                        }
                    }
                    let u = self.g.tok(q);
                    if u == k::BANG {
                        q += self.g.tok(q + 1).payload() + 2;
                    } else if u.kind() == k::LP || u.kind() == k::LC && !self.nostruct {
                        q += u.payload() + 1;
                    } else if q == q0 {
                        return false;
                    } // else maybe a variant
                }
            }
            _ => return false,
        }
        let u = self.g.tok(q);
        // A block must have the type that is expected of it. Before `>` it may be a constant argument.
        let blk = !matches!(u, k::GT | k::SHR)
            && (t.kind() == k::LC
                || matches!(t, x if x == kw(s::IF) || x == kw(s::MATCH) || x == kw(s::UNSAFE) || x == kw(s::LOOP)));
        u == k::DOT
            || u == odd::QUEST
            || u.kind() == k::LB
            || u.kind() == k::LP
            || u == kw(s::AS)
            || matches!(u, k::DOT2 | k::DOT2EQ) && !self.prim(want)
            || u < 64
                && PREC[u as usize] >= 3
                && (want == t::BOOL || want == Ty::NONE || blk && self.on() || {
                    let w = self.sh(want);
                    w == t::BOOL || self.on() && (!self.prim(w) || self.is_var(w))
                })
    }
}

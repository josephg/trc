//! What stands behind an expression: fields, indexes, and the pointers that these go through.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn deref(&mut self, e: E) -> E {
        let (_, inner) = self.deref_ty(e.ty());
        let e = match e.v() {
            F(..) => e,
            L(p, _) => self.pointer_in(e, p),
            _ => self.rv(e),
        };
        match e.v() {
            // As another type than it has: that goes on being a pointer, see `ir::PAST`.
            S(p) if rk(p) == ADDR && self.b.locals[ri(p)].ty != inner && self.der(self.sh(e.ty())).0 > MUTREF => {
                E::new(inner, L(self.e1(op::PADD, t::UNIT, p, 0), 0))
            }
            S(p) => E::new(inner, L(p, 0)),
            F(a, b) => E::new(inner, F(a, b)),
            _ if self.is_open_ptr(e.ty()) => {
                let v = self.unpack(e).v();
                E::new(inner, v)
            }
            _ => E::new(inner, L(self.imm(8), 0)),
        }
    }
    /// Reads the pointer in the place `e` at `p`, to go on to what it leads to.
    #[inline]
    pub(crate) fn pointer_in(&mut self, e: E, p: Ref) -> E {
        if rk(p) == TMP && !self.b.gcalls.is_empty() {
            self.step_through(e, p)
        } else {
            self.rv(e)
        }
    }
    /// The same if there were calls. If the place was found by `Deref` or
    /// `Index`, a change there calls the other fn of these, too.
    #[cold]
    #[inline(never)]
    fn step_through(&mut self, e: E, mut p: Ref) -> E {
        let r = self.rv(e);
        while rk(p) == TMP {
            let i = &self.b.insts[ri(p)];
            match i.op() {
                op::ELEM | op::PADD | op::FIELD => p = i.a,
                op::CALL | op::CALLG => break,
                _ if self.d.through.contains(&p) => break,
                _ => return r,
            }
        }
        if let (TMP, S(q) | F(q, _)) = (rk(p), r.v()) {
            self.d.through.push(q);
        }
        r
    }
    /// Where `e` is, and the metadata of a place without a size, or `NOREF`.
    #[inline]
    pub(super) fn base(&mut self, e: E) -> ((Ref, u32), Ref) {
        if let F(a, m) = e.v() {
            ((a, 0), m)
        } else {
            (self.place(e), NOREF)
        }
    }
    /// The place of a field of type `ty` at `p + o`, of a value with metadata `m`, which is that of its last field.
    #[inline]
    pub(super) fn part_v(&mut self, of: Ty, ty: Ty, p: Ref, o: u32, m: Ref) -> V {
        if self.foreign && (self.lacking(ty) || self.may_lack(ty)) {
            self.thin_v(of);
        }
        if m != NOREF {
            return self.end_v(of, ty, p, o, m);
        }
        L(p, o)
    }
    /// May the last field, of type `ty`, have no size in some instance? Pointers to extern types are thin, so that this
    /// need not be a second body.
    #[cold]
    pub(super) fn may_lack(&mut self, ty: Ty) -> bool {
        let old = self.openp;
        if let Some(f) = self.cur.filter(|_| !self.wide) {
            self.openp = self.relaxed_of(f);
        }
        let r = self.open_base(self.sh(ty));
        self.openp = old;
        r
    }
    /// The last field of a value of type `of` is wanted, which has no size: if it ends in an extern type its place
    /// cannot be told.
    #[cold]
    fn thin_v(&mut self, of: Ty) {
        let of = self.norm(of, false);
        let open = !self.conc(of);
        // The library has none.
        let mut end = if open {
            of
        } else {
            self.g.thin_end(of).unwrap_or(Ty::NONE)
        };
        if open {
            for _ in 0..200 {
                if mods(end) != 0 || end.is_local() || end.is_prim() {
                    break;
                }
                let t = self.g.tail_type(end);
                if t == t::UNIT {
                    break;
                }
                end = t;
            }
        }
        if crate::inside() || end == Ty::NONE || open && self.kctx {
            return;
        }
        if self.cmode || self.kctx {
            self.err(crate::ceval::NO_OFFSET);
        }
        let Some(f) = self.g.core_fn_at("intrinsics_", "no_offset") else {
            self.err("unsupported: the place of an extern type in a struct without the core of Rust")
        };
        let ok = self.label();
        if open {
            let c = self.raw(op::SIZEOF, Mode::NONE, of, intr::THIN as u32, 0);
            self.br(false, c, ok);
        }
        let (gv, base) = (self.ltl.len() as u32, self.args.len());
        self.ltl.push(end);
        self.call_end(f, base, ND, gv, t::UNIT);
        self.bind(ok);
    }
    #[cold]
    fn end_v(&mut self, of: Ty, ty: Ty, p: Ref, o: u32, m: Ref) -> V {
        let t = self.sh(ty);
        if mods(t) == 0 && (self.unsized_(t) || self.wide && self.open_base(t)) {
            let a = self.addr(p, o);
            let pack = if self.pk {
                self.adt_of(of)
                    .map_or(u8::MAX, |a| self.g.field_align(u8::MAX, self.g.adts[a].repr))
            } else {
                u8::MAX
            };
            let a = self.end_at(t, pack, a, m);
            F(a, m)
        } else {
            L(p, o)
        }
    }
    pub(super) fn place(&mut self, e: E) -> (Ref, u32) {
        match e.v() {
            M(..) if self.dr && self.nd(e.ty()) => {
                let e = self.own_temp(e, true);
                self.place(e)
            }
            L(p, o) | M(p, o) => (p, o),
            _ => match self.addr_of(e) {
                S(p) => (p, 0),
                _ => self.err("not a sized place"),
            },
        }
    }
    /// In a constant: a value of type `ty` is made of something else. If there are none, that is an error as it runs.
    #[cold]
    pub(crate) fn never_read(&mut self, ty: Ty) {
        let ty = self.sh(ty);
        if !self.dead && !self.of_lib() && self.conc(ty) && mods(ty) == 0 && self.g.lx(ty).un {
            self.raw(op::TRAP, Trap::NoValue.into(), t::UNIT, 0, 0);
        }
    }
    pub(super) fn chk(&mut self, o: Op, a: Ref, b: Ref, kind: u32) {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            if (x as u64) < y as u64 || o == op::CHKLE && x == y {
                return;
            }
            if kind == pn::INDEX && !self.cmode {
                self.doubt(o, t::USIZE, x, y);
            }
        } else if kind == pn::INDEX && !self.cmode {
            self.may_miss(a, b);
        }
        self.e2(o, t::USIZE, a, b);
        self.tell(kind);
    }
    pub(super) fn group_skip(&mut self) -> u32 {
        self.p += self.t().payload() + 1;
        self.p
    }

    /// Reads attributes in front of an element of a list, and skips it if they cut it out, and so on.
    #[cold]
    #[inline(never)]
    pub(crate) fn elem(&mut self) {
        while self.t() == k::HASH {
            let (q, r) = crate::collect::attrs(self.g, self.p);
            self.p = q;
            if matches!(self.t().kind(), k::RP | k::RB | k::RC | k::COMMA) {
                self.err("expected something after this attribute");
            }
            if !r.cut_out() {
                return;
            }
            loop {
                // The parameters of a closure may have commas between them.
                if self.t() == k::OR
                    && (self.p == q
                        || !matches!(
                            self.g.tok(self.p - 1).kind(),
                            k::IDENT | k::INT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC
                        ) && self.g.tok(self.p - 1) != kw(s::SELF))
                {
                    self.p += 1;
                    while !matches!(self.t().kind(), k::OR | k::EOF) {
                        self.p += if matches!(self.t().kind(), k::LP | k::LB | k::LC | k::NTO) {
                            self.t().payload()
                        } else {
                            0
                        } + 1;
                    }
                }
                match self.t().kind() {
                    k::RP | k::RB | k::RC | k::EOF => return self.g.cut_elem(q, self.p),
                    k::COMMA => {
                        self.p += 1;
                        break;
                    }
                    k::LP | k::LB | k::LC | k::NTO => self.p += self.t().payload() + 1,
                    k::PATH if self.at_lt(1) => self.p = self.g.skip_angles(self.p + 1),
                    _ => self.p += 1,
                }
            }
            self.g.cut_elem(q, self.p);
        }
    }
}

//! Literals, tuples, arrays, and values of structs and enums.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn aggdst(&mut self, ty: Ty, dst: Dst) -> (Dst, V) {
        if dst.p != NOREF {
            (dst, Done)
        } else {
            let d = self.memlocal(ty);
            (d, M(d.p, 0))
        }
    }
    /// Notes the literal after a `-` at `q - 1`, if it is one: it may be one larger.
    pub(super) fn under_minus(&mut self, tk: u32) -> bool {
        let mut q = tk;
        while matches!(self.g.tok(q).kind(), k::LP | k::NTO) {
            q += 1;
        }
        if matches!(self.g.tok(q).kind(), k::INT | k::INTBIG)
            && if q == tk {
                self.g.tok(q + 1) != k::DOT
            } else {
                matches!(self.g.tok(q + 1).kind(), k::RP | k::NTC)
            }
        {
            self.neg = q;
        }
        self.neg == q
    }
    /// The integer literal `v`.
    #[inline]
    pub(super) fn int(&mut self, ty: Ty, v: u128, tk: u32) -> E {
        if v > 127 || is_wide(ty) {
            return self.big(ty, v, tk);
        }
        E::new(ty, S(self.imm(v as i64)))
    }
    /// Large ones: they must fit their type.
    #[inline(never)]
    pub(super) fn big(&mut self, ty: Ty, v: u128, tk: u32) -> E {
        if v > i32::MAX as u128 && ty.is_local() {
            if let Some(to) = self.cast_around(tk) {
                if is_int(to) || is_wide(to) {
                    self.unify(ty, to);
                } else if mods(to) != 0 {
                    self.unify(ty, t::USIZE);
                }
            }
        }
        let (t, neg) = (self.sh(ty), self.neg == tk);
        if is_wide(t) {
            self.fits(t, v - (v != 0 && neg && is_signed(t)) as u128, tk);
            return self.wlit(t, v);
        }
        let r = self.imm(v as i64);
        E::new(
            ty,
            S(if !is_int(t) {
                self.lits.push((ty, v - neg as u128, tk));
                if neg || !self.lax(tk) {
                    r
                } else {
                    self.e1(op::CAST, ty, r, t::I64.bits())
                }
            } else if self.fits(t, v - (neg && is_signed(t)) as u128, tk) {
                r
            } else {
                self.imm(wrap(v as i64, self.g.layout(t).kind))
            }),
        )
    }
    /// What the literal at `tk` is cast to, with nothing around it but `-`, `!`, parentheses and blocks: that tells its
    /// type.
    #[cold]
    pub(super) fn cast_around(&mut self, tk: u32) -> Option<Ty> {
        let g = self.g;
        let (mut l, mut r) = (tk - 1, tk + 1);
        while g.tok(r) != kw(s::AS) {
            while matches!(g.tok(l), k::MINUS | k::BANG) {
                l -= 1;
            }
            let block = g.tok(r).kind() == k::RC;
            if !matches!((g.tok(l).kind(), g.tok(r).kind()), (k::LP, k::RP) | (k::LC, k::RC) | (k::NTO, k::NTC)) {
                return None;
            }
            let paren = g.tok(l).kind() == k::LP;
            (l, r) = (l - 1, r + 1);
            if block && matches!(g.tok(l), x if x == kw(s::UNSAFE) || x == kw(s::CONST)) {
                l -= 1;
            }
            // A call, or the block of an `if`.
            if paren && matches!(g.tok(l).kind(), k::IDENT | k::MACID | k::RP | k::RB | k::GT | k::SHR | k::NTC)
                || block && !matches!(g.tok(l).kind(), k::LP | k::NTO | k::COMMA | k::EQ | k::MINUS | k::BANG)
            {
                return None;
            }
        }
        let p = std::mem::replace(&mut self.p, r + 1);
        let to = self.ty();
        self.p = p;
        let to = self.sh(to);
        (!to.is_local()).then_some(to)
    }
    /// The value of a literal, also of one that `big` leaves to be cut to its type.
    pub(crate) fn lit(&self, r: Ref) -> Option<i64> {
        if rk(r) == TMP {
            let i = self.b.insts[ri(r)];
            if i.op == op::CAST && i.b == t::I64.bits() {
                return self.b.cval(i.a);
            }
        }
        self.b.cval(r)
    }
    /// The lint can be allowed; where it is so in the crate is not looked at. For the library only what it says itself
    /// counts, and for code of an image being made what a program will find later.
    pub(super) fn lax(&self, tk: u32) -> bool {
        let g = self.g;
        g.syms.find("overflowing_literals").is_some_and(|n| {
            if g.in_core(self.module) {
                g.old.making || g.old.nsym == 0 || n < g.old.nsym
            } else {
                g.old.making || self.module < g.root.peek() || !g.own(tk) || *g.lax.get_or_init(|| g.allows(n))
            }
        })
    }
    /// Is the lint to be told at `tk`? In the program its level there decides, see lint.rs.
    pub(super) fn judged(&self, tk: u32) -> bool {
        !self.g.old.making && self.module >= self.g.root.peek() && self.g.mine(tk) || !self.lax(tk)
    }
    pub(super) fn fits(&self, t: Ty, v: u128, tk: u32) -> bool {
        let l = self.g.layout(t);
        let ok = v <= u128::MAX >> (128 - 8 * l.size as u32 + is_signed(t) as u32);
        if !ok && self.judged(tk) {
            denied::found(self.g, tk, crate::lint::l::overflowing_literals, self.range_text(t, v, tk));
        }
        ok
    }
    /// What is said of literal `v` at `tk`, which is too large for a `ty`.
    #[cold]
    fn range_text(&self, ty: Ty, v: u128, tk: u32) -> String {
        let g = self.g;
        let max = u128::MAX >> (128 - 8 * g.layout(ty).size as u32 + is_signed(ty) as u32);
        if g.tok(tk + 1) == kw(s::AS) && g.tok(tk + 2) == tok(k::IDENT, s::TCHAR) {
            "only `u8` can be cast into `char`".into()
        } else if g.tok(tk - 1) == k::DOT2 && v - 1 == max {
            format!("range endpoint is out of range for `{}`", g.tyname(ty))
        } else {
            format!("literal out of range for `{}`", g.tyname(ty))
        }
    }
    pub(super) fn primary(&mut self, want: Ty, mut dst: Dst) -> E {
        // The value may be of another type, and then has to be converted before it goes there.
        if dst.p != NOREF && !want.is_prim() && self.convertible(want) {
            dst = ND;
        }
        let t = self.t();
        let tk = self.p;
        match t.kind() {
            k::INT => {
                self.p += 1;
                let ty = self.intty(want);
                self.int(ty, t.payload() as u128, tk)
            }
            k::INTBIG => {
                self.p += 1;
                let Some((v, suf)) = int_lit(self.g.lit(t.payload()), 0) else {
                    fail(tk, "integer literal is too large")
                };
                let ty = if suf != 0 {
                    t::I128.nth(suf - s::I128)
                } else {
                    self.intty(want)
                };
                self.int(ty, v, tk)
            }
            k::FLOAT => {
                self.p += 1;
                self.float(want, tk, t.payload())
            }
            k::CHAR => {
                self.p += 1;
                E::new(t::CHAR, S(self.imm(t.payload() as i64)))
            }
            k::BYTE => {
                self.p += 1;
                E::new(t::U8, S(self.imm(t.payload() as i64)))
            }
            k::STR => {
                self.p += 1;
                if self.tl_on {
                    // Else `"abc".len()` in `a + "abc".len()` would be taken for one of `a`.
                    self.tl.flush();
                    self.tl.val = NONE;
                }
                let (o, n) = self.g.str_obj(t.payload());
                E::new(t::STR.with_pointer(REF), F(mk(OBJ, o), self.imm(n as i64)))
            }
            k::BSTR if is_cstr(self.g.lit(t.payload())) => {
                self.p += 1;
                let a = self.g.lang_adt(La::CSTR);
                if a.row() == 0 {
                    self.p -= 1;
                    self.err("there is no `CStr` in this core");
                }
                let (o, n) = self.g.str_obj(t.payload());
                E::new(self.g.adts[a].ty.with_pointer(REF), F(mk(OBJ, o), self.imm(n as i64)))
            }
            k::BSTR => {
                self.p += 1;
                let (o, n) = self.g.str_obj(t.payload());
                E::new(self.intern(Tk::Array(t::U8, Len::of(n))).with_pointer(REF), S(mk(OBJ, o)))
            }
            k::IDENT if t == GENI && self.g.gen_at(tk) => {
                self.p += 1;
                self.async_block(CloKind::Gen, dst)
            }
            k::IDENT | k::LT | k::SHL => self.path_expr(want, dst),
            k::PATH if !self.at_mac_path() => self.path_expr(want, dst),
            k::LP | k::LB | k::LC => {
                if let Some(e) = self.borrowed(tk) {
                    return e;
                }
                match t.kind() {
                    k::LP => self.paren(want, dst),
                    k::LB => self.array(want, dst),
                    _ => self.block(want, dst),
                }
            }
            k::OR | k::OROR => self.closure(want, dst),
            k::LIFE => {
                if t.payload() < NKW && !self.raw_life() {
                    self.err("labels cannot use keyword names");
                }
                self.p += 1;
                self.want(k::COLON, "`:`");
                let l = self.bsym(tk, t.payload());
                if self.t().kind() == k::LC {
                    self.labelled(l, want, dst)
                } else {
                    self.looplike(l, want, dst)
                }
            }
            k::KW => match t.payload() {
                s::TRUE | s::FALSE => {
                    self.p += 1;
                    E::new(t::BOOL, S(self.imm((t == kw(s::TRUE)) as i64)))
                }
                s::SELF | s::SELFTY | s::CRATE | s::SUPER | s::NPRE.. => self.path_expr(want, dst),
                s::IF => self.if_(want, dst),
                s::MATCH => self.match_(want, dst),
                s::MOVE => self.closure(want, dst),
                s::ASYNC if self.async_clo(self.p) => self.closure(want, dst),
                s::CONST if matches!(self.peek(1), x if x == k::OR || x == k::OROR || x == kw(s::MOVE)) => {
                    self.closure(want, dst)
                }
                s::ASYNC if matches!(self.g.tok(self.p + 1), t if t.kind() == k::LC || t == kw(s::MOVE)) => {
                    self.p += 1;
                    self.async_block(CloKind::Async, dst)
                }
                s::ASYNC if self.peek(1) == GENI && self.g.gen_at(self.p + 1) => {
                    self.p += 2;
                    self.async_block(CloKind::AsyncGen, dst)
                }
                s::STATIC if matches!(self.peek(1), x if x == k::OR || x == k::OROR || x == kw(s::MOVE)) => {
                    self.closure(want, dst)
                }
                s::YIELD => self.yield_(None),
                s::CONST if self.peek(1).kind() == k::LC => self.inline_const(want),
                s::UNSAFE => {
                    if let Some(e) = self.borrowed(tk + 1) {
                        return e;
                    }
                    self.p += 1;
                    if self.lnt.is_some() {
                        return self.noted_unsafe(want, dst);
                    }
                    let old = std::mem::replace(&mut self.uns, true);
                    let e = self.block(want, dst);
                    self.uns = old;
                    e
                }
                s::LOOP | s::WHILE | s::FOR => self.looplike(0, want, dst),
                s::TRY if self.peek(1).kind() == k::LC || self.bikeshed(self.p + 1) => self.try_(want, dst),
                s::RETURN => {
                    if self.cmode {
                        self.err("return statement outside of function body");
                    }
                    if let Some(l) = &mut self.room.lnt {
                        l.leaves(self.g, tk);
                    }
                    self.p += 1;
                    let (rt, was) = (self.ret, self.div);
                    let d = if self.coro.out == Ty::NONE || !self.may_wait(self.p) {
                        self.return_dst()
                    } else {
                        ND
                    };
                    let ns = std::mem::replace(&mut self.nostruct, false);
                    let e = if self.at_end() || self.t() == k::DOT {
                        Self::unit()
                    } else {
                        self.expr(rt, d)
                    };
                    if self.div && !was {
                        if let Some(l) = &mut self.lnt {
                            l.outer(tk);
                        }
                    }
                    self.nostruct = ns;
                    self.tl.rest = NONE;
                    self.ret_(e);
                    self.div = true;
                    Self::never()
                }
                s::BREAK | s::CONTINUE => {
                    self.p += 1;
                    let i = if self.t().kind() == k::LIFE {
                        self.p += 1;
                        self.label_at(self.p - 1)
                    } else {
                        let i = self.cx.iter().rposition(|c| c.label < TRYBIKE);
                        if i.is_some_and(|i| self.cx[i].cond) {
                            fail(tk, "`break` or `continue` with no label in the condition of a `while` loop");
                        }
                        i
                    };
                    let Some(i) = i else {
                        if self.g.tok(self.p - 1).kind() == k::LIFE {
                            self.no_label(self.p - 1);
                        }
                        fail(
                            tk,
                            if self.coro.out != Ty::NONE {
                                let word = self.g.name(t.payload());
                                match self.coro.kind {
                                    CloKind::Async => format!("`{word}` inside `async` block"),
                                    CloKind::Gen | CloKind::AsyncGen => format!("`{word}` inside `gen` block"),
                                    _ => format!("`{word}` inside `coroutine` closure"),
                                }
                            } else {
                                self.outside_loop(t)
                            },
                        )
                    };
                    if self.cx[i].cont == NONE && (t == kw(s::CONTINUE) || self.g.tok(self.p - 1).kind() != k::LIFE) {
                        fail(
                            tk,
                            if t == kw(s::CONTINUE) && self.g.tok(self.p - 1).kind() == k::LIFE {
                                "`continue` pointing to a labeled block".into()
                            } else {
                                format!("unlabeled `{}` inside of a labeled block", self.g.name(t.payload()))
                            },
                        );
                    }
                    if t == kw(s::CONTINUE) {
                        let m = self.cx[i].due;
                        self.exit_to(m);
                        let c = self.cx[i].cont;
                        self.jmp(c);
                        self.div = true;
                        if self.tl_on {
                            self.tl.put(trail::K::Continue, 0, tk, i as u32, 0);
                        }
                        return Self::never();
                    }
                    self.break_(i, false);
                    Self::never()
                }
                s::UNDERSCORE if self.peek(1) == k::EQ => self.destructure(tk, tk + 1),
                _ => self.no_expr(),
            },
            k::DOT2 | k::DOT2EQ if self.on() => self.range_val(None, want),
            k::ODD if t == crate::lex::odd::ANYTHING => {
                self.p += 1;
                if let Some(&(_, ty)) = self.given_types.iter().find(|x| x.0 == tk) {
                    return E::new(ty, self.poison(ty));
                }
                self.div = true;
                Self::never()
            }
            k::HASH => {
                let (q, r) = crate::collect::attrs(self.g, self.p);
                if self.g.tok(q).kind() != k::LC
                    && self.gone != self.p
                    && !self.starts_stmt()
                    && self.listed != self.unwrapped()
                {
                    self.g.needs(self.p, crate::mac::EXPRA);
                }
                if r & crate::attr::TRACK != 0 {
                    self.tracked(q);
                }
                if r & crate::collect::OFF != 0 {
                    if self.elem1 == self.p {
                        self.none = true;
                        self.p = self.g.stmt_end(q);
                        return Self::never();
                    }
                    if self.gone != self.p {
                        self.err("`cfg` is not supported in this position");
                    }
                    self.p = self.g.stmt_end(q);
                    return Self::unit();
                }
                if self.elem1 != self.p && self.gone != self.p && !self.starts_stmt() && self.listed != self.unwrapped()
                {
                    self.no_cfg(self.p, q);
                }
                self.p = q;
                if self.dr {
                    self.unary::<true>(want, dst)
                } else {
                    self.unary::<false>(want, dst)
                }
            }
            _ => self.mac_expr(want, dst),
        }
    }
    pub(super) fn fneg(&self, ty: Ty, v: i64) -> i64 {
        v ^ 1 << ((8 << (self.kind(ty) & 3)) - 1)
    }
    pub(super) fn at_end(&self) -> bool {
        matches!(self.t().kind(), k::EOF | k::NTC | k::SEMI | k::RC | k::RP | k::RB | k::COMMA | k::FATARROW)
            || self.nostruct && self.t().kind() == k::LC
    }
    pub(super) fn intty(&mut self, want: Ty) -> Ty {
        if want != Ty::NONE {
            let w = self.sh(want);
            if is_int(w) {
                return w;
            }
            if w.is_local() && mods(w) == 0 && matches!(self.lt[w.local_number() as usize], Lt::IntVar) {
                return w;
            }
        }
        self.newvar(true)
    }
    /// The last name of the path from `tk` to the cursor.
    #[cold]
    pub(super) fn last_name(&self, tk: u32) -> u32 {
        let last = self.g.tok(self.p - 1);
        let last = if matches!(last.kind(), k::IDENT | k::KW) {
            last
        } else {
            self.g.tok(tk)
        };
        last.payload()
    }
    /// Evaluates an expression straight into a field or element.
    pub(super) fn init(&mut self, ty: Ty, d: Dst) {
        let e = self.expr(ty, d);
        let e = self.coerce(e, ty);
        self.put(d, e);
    }
    /// The name of the field whose value or pattern is at the cursor, or if it has none, what is before that: who wrote
    /// it may use the field.
    pub(crate) fn field_tok(&self) -> u32 {
        if self.g.tok(self.p - 1) == k::COLON {
            self.p - 2
        } else if self.p >= self.sited {
            self.p - 1
        } else {
            self.p
        }
    }
    /// Same for field `fi` of a value of type `ty` being built at `ds`.
    pub(super) fn finit(&mut self, ty: Ty, ds: Dst, fi: u32) {
        if self.adt_of(ty).is_some_and(|a| self.g.adts[a].np == 0) {
            let f = self.g.fields[fi as usize];
            self.see_named(&f, self.field_tok());
            let t = self.plain_ty(f.ty);
            if !self.g.plain(ty) {
                let (_, p, off) = self.unlaid(ty, ds.p, ds.off, fi);
                self.init(t, Dst { p, off });
                if self.dr {
                    self.part(f.ty, p, off);
                }
                return;
            }
            self.init(t, Dst { p: ds.p, off: ds.off + f.off });
            if self.dr {
                self.part(f.ty, ds.p, ds.off + f.off);
            }
            return;
        }
        // The offset may depend on what this very expression infers, so evaluate first.
        let f = self.g.fields[fi as usize];
        self.see_named(&f, self.field_tok());
        let fty = if !ty.is_local() && self.g.canon(ty) {
            self.nz(f.ty)
        } else {
            let gv = self.app_args(ty);
            self.inst(f.ty, gv)
        };
        let e = self.expr(fty, ND);
        self.field_told(ty, fty, e.ty());
        let e = self.coerce(e, fty);
        let e = self.rv(e);
        let (_, p, off) = self.fplace(ty, ds.p, ds.off, fi);
        self.put(Dst { p, off }, e);
        if self.dr {
            self.part(fty, p, off);
        }
    }
    /// A value of type `from` is given for a field of type `fty` in a struct or variant of type `ty`: see
    /// `told_before_coercion`.
    #[inline]
    fn field_told(&mut self, ty: Ty, fty: Ty, from: Ty) {
        if !self.is_var(fty) {
            return;
        }
        let adt = &self.g.adts[self.adt_of(ty).unwrap()];
        if adt.nb == 0 {
            return;
        }
        let gv = self.app_args(ty);
        self.told_before_coercion((adt.b0, adt.nb), gv, fty, from);
    }
    /// A value of type `ty`, which is an `a<..>`, is made: `&'a U` in `struct S<'a, U>(&'a U)` does not say that `U`
    /// needs a size. What is not behind a pointer needs one anyway.
    pub(super) fn sized_behind(&mut self, a: AdtId, ty: Ty) {
        let behind = match self.pointed_at.get(&a) {
            Some(x) => *x,
            None => self.find_behind(a),
        };
        if behind == 0 {
            return;
        }
        let (gv, sized) = (self.app_args(self.sh(ty)), self.lang_tr(La::TSIZED));
        for i in (0..64).filter(|i| behind >> i & 1 != 0) {
            let arg = self.sh(self.ltl[gv as usize + i]);
            if arg.is_local() || arg >= t::STR && mods(arg) == 0 {
                self.oblige(sized.into(), arg, Written::before(self.p));
                self.sized_later(arg);
            }
        }
    }
    /// To `oblige` a type parameter of the fn always has a size. If this has some with `?Sized`, it is asked at the end
    /// whether `arg` is one of these.
    pub(super) fn sized_later(&mut self, arg: Ty) {
        if self.cur.is_none_or(|f| self.g.fns[f].np == 0) {
            return;
        }
        if self.own_rlx.0 != self.cur {
            self.own_rlx = (self.cur, self.relaxed_of(self.cur.unwrap()));
        }
        if self.own_rlx.1 != 0 {
            self.room.need_size.push((arg, self.room.p - 1));
        }
    }
    #[cold]
    pub(super) fn check_need_size(&mut self) {
        for (arg, tk) in std::mem::take(&mut self.need_size) {
            let arg = self.sh(arg);
            let i = arg.param_number();
            if i < 64 && self.own_rlx.1 >> i & 1 != 0 && !self.env_asks_size(arg) {
                self.no_size(arg, tk);
            }
        }
    }
    /// Which parameters of the type `a` need a size, but no field is just of that type.
    #[cold]
    #[inline(never)]
    fn find_behind(&mut self, a: AdtId) -> u64 {
        let x = self.g.adts[a];
        crate::ceval::fields(self.g, a);
        let fields = self.g.fields.slice(x.f0 as usize, x.nf as usize);
        let direct = |i: u32| fields.iter().any(|f| f.ty == Ty::param(i));
        let mut r = 0;
        let (mut consts, mut n) = (0u64, 0);
        if x.gt != 0 {
            let g = self.g;
            g.generics(x.gt, |_, q| {
                consts |= u64::from(n < 64 && g.tok(q - 1) == kw(s::CONST)) << n.min(63);
                n += 1;
            });
        }
        for i in (0..x.np.min(64)).filter(|i| !direct(*i) && consts >> i & 1 == 0) {
            r |= u64::from(!self.relaxed(a, i)) << i;
        }
        self.pointed_at.insert(a, r);
        r
    }
    /// (type, first field, field count, kind) of a constructor. Generic types get fresh arguments
    /// unless `own` already applies them.
    pub(super) fn ctor(&mut self, x: Def, own: Ty) -> (Ty, u32, u32, Form) {
        let ai = if dk(x) == d::VARIANT {
            self.g.variants[di(x)].adt
        } else {
            AdtId::of(x)
        };
        if self.g.ready.peek() < 3 {
            self.g.early(ai);
        }
        let a = self.g.adts[ai];
        let own = if self.targs.is_empty() {
            own
        } else {
            self.ctor_targs(a.ty, own)
        };
        let ty = if a.np == 0 {
            if a.nb != 0 {
                self.wf_plain(ai, self.p - 1);
            }
            a.ty
        } else if own != Ty::NONE && self.adt_of(self.sh(own)) == Some(ai) {
            own
        } else {
            let s = self.fresh(a.np);
            let t = self.newlt(Lt::App(ai, Elems::own(s, a.np)));
            if self.telling {
                self.note_origins_of_type(ai, s, a.np);
            }
            if a.nb != 0 {
                self.wf_app(ai, t, self.p - 1);
            }
            t
        };
        if a.np != 0 && self.inbody {
            self.sized_behind(ai, ty);
        }
        if dk(x) == d::VARIANT {
            let v = &self.g.variants[di(x)];
            (ty, v.fields, v.nfields, v.kind)
        } else {
            (ty, a.fields, a.nfields, a.kind)
        }
    }
    /// Is `x` a struct or variant of another crate that says `#[non_exhaustive]`? Then only that crate makes one, and
    /// patterns need a `..`.
    #[inline]
    pub(crate) fn closed(&self, x: Def) -> bool {
        let g = self.g;
        let (a, open) = if dk(x) == d::VARIANT {
            let v = &g.variants[di(x)];
            (v.adt, v.open)
        } else {
            (AdtId::of(x), !g.adts[AdtId::of(x)].is_enum() && g.adts[AdtId::of(x)].der & crate::attr::OPEN != 0)
        };
        open && a < g.base.adts && g.own(self.p)
    }
    /// The same for a constructor without braces, which is private then.
    pub(crate) fn open_ctor(&self, x: Def) {
        if self.closed(x) {
            let n = if dk(x) == d::VARIANT {
                self.g.variants[di(x)].name
            } else {
                self.g.adts[AdtId::of(x)].name
            };
            self.private(x, n, self.p - 1);
        }
    }
    /// The same for the pattern whose `}` is at `end`.
    pub(crate) fn open_rest(&self, x: Def, end: u32) {
        if self.closed(x) && self.g.tok(end - 1).kind() != k::DOT2 {
            fail(self.p - 1, "`..` required with a struct or variant marked as non-exhaustive");
        }
    }
    /// `None::<T>` and `S::<T>(..)` give the arguments of the type after the constructor.
    #[cold]
    fn ctor_targs(&mut self, ty: Ty, own: Ty) -> Ty {
        let l = std::mem::take(&mut self.targs);
        if own != Ty::NONE {
            self.err("type arguments are not allowed on this constructor");
        }
        self.apply(self.p - 1, ty, &l)
    }
    /// The integer type of a kind.
    pub(super) fn kty(k: u8) -> Ty {
        if k & 4 != 0 { t::I8 } else { t::U8 }.nth((k & 3) as u32)
    }
    /// The scalar of kind `k` that tells the variant.
    pub(super) fn tag_at(&mut self, k: u8, p: Ref, o: u32) -> Ref {
        let u = Self::kty(k);
        let r = self.load(u, p, o);
        if k & (BOTHW | MIXW) == 0 {
            return r;
        }
        let x = self.load(u, p, o + 8);
        if k & BOTHW != 0 {
            return self.bin(op::OR, u, r, x);
        }
        // See `mixed`.
        let (r, n) = (self.bin(op::XOR, u, r, x), self.imm(7));
        let x = self.bin(op::ROR, u, x, n);
        let (r, n) = (self.bin(op::XOR, u, r, x), self.imm(12));
        let x = self.bin(op::SHR, u, x, n);
        self.bin(op::XOR, u, r, x)
    }
    /// The type of the discriminant of an enum, if that has 128 bits: it is at the beginning.
    pub(crate) fn wide_disc(&self, ty: Ty) -> Option<Ty> {
        self.g.adts[self.adt_of(ty)?].int_type().filter(|t| wide::is_wide(*t))
    }
    /// Is the enum of type `ty` at `p` + `o` of variant `x`?
    pub(crate) fn has(&mut self, ty: Ty, p: Ref, o: u32, x: u32) -> Ref {
        let t = self.norm(ty, false);
        let c = self.tagc;
        let c = if (c.0, c.1, c.4) == (p, o, t) {
            Some((c.2, c.3))
        } else {
            None
        };
        if let Some((r, true)) = c {
            let v = self.imm(self.g.disc(x as usize));
            return self.bin(op::EQ, self.discty(x), r, v);
        }
        // For the captures of closures it is a use of the whole.
        if self.incl || !self.conc(t) {
            let q = self.addr(p, o);
            return self.e1(op::ISVAR, t, q, x);
        }
        let is = self.g.is_variant(t, x);
        let (Is::In(at, k, v, n) | Is::Out(at, k, v, n)) = is else {
            return self.imm((is == Is::Always) as i64);
        };
        let tt = Self::kty(k);
        let r = c.map_or_else(|| self.tag_at(k, p, o + at), |c| c.0);
        let (yes, v) = (matches!(is, Is::In(..)), self.imm(v));
        if n == 1 {
            return self.bin(if yes { op::EQ } else { op::NE }, tt, r, v);
        }
        let r = self.bin(op::WSUB, tt, r, v);
        let n = self.imm(n as i64);
        self.bin(if yes { op::LT } else { op::GE }, tt, r, n)
    }
    /// As what discriminants are compared once they have 64 bits, for the enum of variant `x`.
    fn discty(&self, x: u32) -> Ty {
        let r = self.g.adts[self.g.variants[x as usize].adt].int_type();
        if r.is_some_and(|r| r == t::U64 || r == t::USIZE || wide::is_wide(r)) {
            t::U64
        } else {
            t::I64
        }
    }
    /// The discriminant of the enum of type `ty` at `p` + `o`, and the type it has here.
    pub(crate) fn disc_at(&mut self, ty: Ty, p: Ref, o: u32) -> (Ref, Ty) {
        let t = self.norm(ty, false);
        let Adt { variants: v0, nvariants, .. } = self.g.adts[self.adt_of(t).unwrap()];
        if nvariants == 0 {
            return (mk(IMM, 0), t::I64);
        }
        if !self.incl && self.conc(t) {
            let e = self.g.enc(t);
            if e.one != NONE {
                return (self.imm(self.g.disc((v0 + e.one) as usize)), self.discty(v0));
            }
            if e.big == NONE {
                let tt = Self::kty(e.kind);
                return (self.tag_at(e.kind, p, o + e.off), tt);
            }
        }
        let q = self.addr(p, o);
        (self.e1(op::DISC, t, q, 0), self.discty(v0))
    }
    /// Makes what is at `ds`, of type `ty`, the variant `x`, if it is one. The fields may be written before or after
    /// that.
    pub(super) fn tag(&mut self, x: Def, ds: Dst, ty: Ty) {
        if dk(x) != d::VARIANT {
            return;
        }
        let (t, v) = (self.norm(ty, false), di(x) as u32);
        if !self.conc(t) {
            let (p, o) = if ds.off > 65535 {
                (self.addr(ds.p, ds.off), 0)
            } else {
                (ds.p, ds.off)
            };
            self.u(p);
            self.raw(op::SETVAR, o as u16, t, p, v);
            self.last_side = self.pos();
            return;
        }
        let Some((o, k, v, wide)) = self.g.says(t, v) else {
            return;
        };
        let c = self.imm(v);
        self.store(Self::kty(k), ds.p, ds.off + o, c);
        if let Some(v) = wide {
            let c = self.imm(v);
            self.store(t::I64, ds.p, ds.off + o + 8, c);
        }
    }
    /// `builtin # type_ascribe(e, T)`, what `type_ascribe!` stands for: `e`, also as a place, whose type has to be `T`.
    #[cold]
    #[inline(never)]
    fn ascribe(&mut self) -> E {
        if self.g.own(self.p) && !self.g.feature("type_ascription") && !self.g.feature("internal_syntax") {
            self.err("use of unstable library feature `type_ascription`");
        }
        self.p += 2;
        let start = self.p + (self.t().kind() == k::NTO) as u32;
        let e = self.expr(Ty::NONE, ND);
        self.want(k::COMMA, "`,`");
        let ty = self.ty();
        self.eat(k::COMMA);
        self.want(k::RP, "`)`");
        if !self.unify(ty, e.ty()) {
            self.uncover_for(ty, e.ty());
            self.unlike(start, ty, e.ty()).raise();
        }
        e.typed(ty)
    }
    /// Is there a `#[track_caller]` before the closure at `q`?
    #[cold]
    pub(super) fn tracked(&self, q: u32) {
        if let Some(x) = (self.p..q)
            .find(|x| self.g.tok(*x).kind() == k::IDENT && self.g.name(self.g.tok(*x).payload()) == "track_caller")
        {
            self.g.gate(x, "closure_track_caller");
        }
    }
    /// `builtin # offset_of(T, a.b)`, what `offset_of!` stands for. The cursor is at the `#`.
    #[cold]
    #[inline(never)]
    pub(super) fn offset_of(&mut self) -> E {
        self.g.gate(self.p - 1, "internal_syntax");
        self.p += 1;
        if self.t().kind() == k::IDENT && self.peek(1).kind() == k::LP {
            match self.g.name(self.t().payload()) {
                "asm" => return self.asm(false),
                "naked_asm" | "global_asm" => return self.asm(true),
                "type_ascribe" => return self.ascribe(),
                _ => {}
            }
        }
        if self.t().kind() != k::IDENT || self.g.name(self.t().payload()) != "offset_of" || self.peek(1).kind() != k::LP
        {
            self.err("unknown `builtin #` construct");
        }
        self.p += 1;
        let end = self.p + self.t().payload();
        self.p += 1;
        let mut ty = self.ty_unsized();
        self.want(k::COMMA, "`,`");
        let zero = self.imm(0);
        let (mut p, mut off) = (zero, 0);
        let mut within = NONE;
        loop {
            // The macro of core takes an expression.
            while self.t().kind() == k::NTO {
                self.p += 1;
            }
            let t = self.t();
            self.p += 1;
            let l: Vec<(u32, bool)> = match t.kind() {
                k::IDENT | k::KW => vec![(t.payload(), false)],
                k::INT => vec![(t.payload(), true)],
                // `0.1` is one token.
                k::FLOAT => {
                    let mut x = self.g.tok_text(t);
                    while x.ends_with('.') {
                        while matches!(self.t().kind(), k::NTO | k::NTC) {
                            self.p += 1;
                        }
                        let t = self.t();
                        x += &match t.kind() {
                            k::INT => t.payload().to_string(),
                            k::FLOAT => self.g.tok_text(t),
                            _ => self.err("offset_of expects dot-separated field and variant names"),
                        };
                        self.p += 1;
                    }
                    x.split('.')
                        .map(|i| match i.parse::<u32>() {
                            Ok(n) if i == n.to_string() => (n, true),
                            _ => {
                                self.p -= 1;
                                self.err("offset_of expects dot-separated field and variant names")
                            }
                        })
                        .collect()
                }
                _ => {
                    self.p -= 1;
                    self.err("offset_of expects dot-separated field and variant names")
                }
            };
            for (name, idx) in l {
                ty = self.sh(ty);
                if self.is_var(ty) {
                    self.err("type annotations needed");
                }
                let found = if mods(ty) != 0 {
                    false
                } else if let Some(a) = self.adt_of(ty) {
                    if self.g.ready.peek() < 3 {
                        self.g.early(a);
                    }
                    let a = self.g.adts[a];
                    // A variant: of an enum the place is that of a field of one.
                    let mut found = false;
                    if a.is_enum() {
                        if within != NONE {
                            let v = self.g.variants[std::mem::replace(&mut within, NONE) as usize];
                            let i = if idx != (v.kind == Form::Tuple) {
                                None
                            } else if idx {
                                Some(name).filter(|n| *n < v.nfields)
                            } else {
                                self.g
                                    .fields
                                    .slice(v.fields as usize, v.nfields as usize)
                                    .iter()
                                    .position(|f| f.name == name)
                                    .map(|x| x as u32)
                            };
                            if let Some(i) = i {
                                (ty, p, off) = self.fplace1(ty, p, off, v.fields + i);
                                found = true;
                            }
                        } else {
                            self.g.needs(self.p - 1, crate::mac::OFFENUM);
                            if let Some(v) = (a.variants..a.variants + a.nvariants)
                                .find(|v| !idx && self.g.variants[*v as usize].name == name)
                            {
                                within = v;
                                continue;
                            }
                            self.p -= 1;
                            self.err(format!(
                                "no variant `{}` in enum `{}`",
                                if idx {
                                    name.to_string()
                                } else {
                                    self.g.name(name).to_string()
                                },
                                self.tn(ty)
                            ));
                        }
                    }
                    let i = if a.is_enum() {
                        None
                    } else if idx != (a.kind == Form::Tuple) {
                        None
                    } else if idx {
                        Some(name).filter(|n| *n < a.nfields)
                    } else {
                        self.g
                            .fields
                            .slice(a.fields as usize, a.nfields as usize)
                            .iter()
                            .position(|f| f.name == name)
                            .map(|x| x as u32)
                    };
                    if let Some(i) = i {
                        self.see_field(&self.g.fields[(a.fields + i) as usize], self.p - 1);
                        if self.lnt.is_some() {
                            self.saw_field(a.tok);
                        }
                        (ty, p, off) = self.fplace1(ty, p, off, a.fields + i);
                    }
                    found || i.is_some()
                } else if let Lt::Tuple(s) = self.lk(ty) {
                    let ok = idx && name < s.len();
                    if ok {
                        let et = self.telem(s, name);
                        let e = self.sub1(p, off, ty, name, et);
                        let L(q, o) = e.v() else { unreachable!() };
                        (ty, p, off) = (et, q, o);
                    }
                    ok
                } else {
                    false
                };
                if found && self.unsized_(ty) {
                    self.no_size(ty, self.p - 1);
                }
                if !found {
                    self.p -= 1;
                    self.untold(ty, self.p);
                    self.no_such_part(E::new(ty, Unit), ty, name, idx);
                }
            }
            while self.t().kind() == k::NTC {
                self.p += 1;
            }
            if !self.eat(k::DOT) {
                break;
            }
        }
        if within != NONE {
            self.p -= 1;
            self.err("`offset_of!` needs a field of this variant");
        }
        self.eat(k::COMMA);
        if self.p != end {
            self.err("expected `.` or `)`");
        }
        self.p += 1;
        E::new(
            t::USIZE,
            S(if p == zero {
                self.imm(off as i64)
            } else {
                self.addr(p, off)
            }),
        )
    }
    pub(super) fn struct_lit(&mut self, x: Def, dst: Dst, own: Ty, want: Ty) -> E {
        let tk = self.p - 1;
        let x = if dk(x) == d::TYPE {
            match (di(x) >= t::NPRIM as usize).then(|| self.g.tys[x.ty()]) {
                Some(Tk::Struct(a)) => a.def(),
                _ => fail(tk, "expected struct"),
            }
        } else {
            x
        };
        let (ty, fields, n, kind) = self.ctor(x, own);
        if self.closed(x) {
            fail(tk, "cannot create a non-exhaustive struct or variant of another crate with a struct expression");
        }
        if ty.is_local() && want != Ty::NONE {
            let w = self.sh(want);
            if self.adt_of(w) == self.adt_of(ty) && !self.unsized_(w) {
                self.unify(ty, w);
            }
        }
        let end = self.p + self.t().payload();
        if self.telling {
            self.results.push((end, ty));
        }
        self.p += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        if self.cmode && dk(x) == d::VARIANT {
            let a = self.g.adts[self.g.variants[di(x)].adt];
            if self
                .g
                .variants
                .slice(a.variants as usize, a.nvariants as usize)
                .iter()
                .any(|v| v.state == DiscIs::Evaluating)
            {
                fail(
                    tk,
                    format!(
                        "cycle detected when evaluating the discriminants of `{}`: a value of it needs its layout",
                        self.g.name(a.name)
                    ),
                );
            }
        }
        if self.is_cenum(ty) {
            while self.p < end && self.t() == k::HASH {
                self.elem();
            }
            if self.p != end {
                let m = format!("no such field on `{}`", self.g.tyname(ty));
                self.err(m);
            }
            self.p = end + 1;
            self.nostruct = ns;
            return E::new(ty, S(self.imm(self.g.disc(di(x)))));
        }
        let (ds, v) = self.aggdst(ty, dst);
        self.tag(x, ds, ty);
        let whole = self.tl_whole(tk, ty);
        self.tl_ctor(whole, self.p - 1);
        let (s0, ext) = (self.due(), std::mem::take(&mut self.d.ext));
        let mut seen = 0u128;
        let mut cnt = 0;
        let mut guess = 0;
        let mut left_out = false;
        while self.p < end {
            if self.t() == k::HASH {
                self.elem();
                continue;
            }
            if self.eat(k::DOT2) {
                if dk(x) == d::VARIANT {
                    self.err("functional record update syntax requires a struct");
                }
                // What it borrows ends with the statement.
                self.d.ext = false;
                let b = self.expr(ty, ND);
                if self.tl_on {
                    let left = (0..n).filter(|i| *i >= 128 || seen >> i & 1 == 0).map(|i| fields + i);
                    self.tl_base(whole, ty, left);
                }
                let b = if self.sh(b.ty()) == t::NEVER {
                    self.coerce(b, ty)
                } else {
                    self.must(ty, b.ty());
                    b
                };
                let b = if self.dr && self.nd(ty) {
                    if let M(..) = b.v() {
                        self.own_temp(b, true)
                    } else {
                        b
                    }
                } else if let L(..) = b.v() {
                    b
                } else {
                    self.rv(b)
                }; // only the fields that are taken move
                if let M(p, o) | L(p, o) = b.v() {
                    for i in 0..n {
                        if i >= 128 || seen >> i & 1 == 0 {
                            self.see_named(&self.g.fields[(fields + i) as usize], self.p - 1);
                            let (fty, sp, so) = self.fplace(ty, p, o, fields + i);
                            let (_, dp, doff) = self.fplace(ty, ds.p, ds.off, fields + i);
                            let e = E::new(fty, L(sp, so));
                            let e = if self.incl { self.leaf(e) } else { e };
                            self.put(Dst { p: dp, off: doff }, e);
                        }
                    }
                }
                cnt = n;
                break;
            }
            let t = self.t();
            let fs = self.g.fields.slice(fields as usize, n as usize);
            let i = if t.kind() == k::INT && kind == Form::Tuple {
                t.payload().min(n)
            } else if t.kind() == k::IDENT && kind == Form::Named {
                if guess < n && fs[guess as usize].name == t.payload() {
                    guess
                } else {
                    fs.iter().position(|f| f.name == t.payload()).map_or(n, |x| x as u32)
                }
            } else if t == crate::lex::odd::ANYTHING {
                // A wrong field without a value of its own is left out: nobody knows which one.
                left_out = true;
                self.p += 1;
                self.eat(k::COMMA);
                continue;
            } else {
                self.no_field(ty, fields, n)
            };
            if i >= n {
                self.no_field(ty, fields, n);
            }
            if i < 128 {
                if seen >> i & 1 != 0 {
                    let msg = format!("field `{}` specified more than once", self.g.name(t.payload()));
                    CompileError::new(self.p, msg).with_code(62).raise();
                }
                seen |= 1 << i;
            }
            guess = i + 1;
            cnt += 1;
            self.d.ext = ext;
            if self.peek(1) == k::COLON {
                self.p += 2;
                self.finit(ty, ds, fields + i);
            } else {
                self.see_named(&self.g.fields[(fields + i) as usize], self.p);
                let at = self.p;
                let P::Var(x) = self.path() else {
                    self.p = at;
                    self.finit(ty, ds, fields + i);
                    if !self.eat(k::COMMA) && self.p != end {
                        self.err("expected `,` or `}`");
                    }
                    continue;
                };
                let x = if self.fast == 0 {
                    self.slow_var(x)
                } else {
                    let x = self.vars[x as usize];
                    x
                };
                let gv = self.app_args(ty);
                let fty = self.g.fields[(fields + i) as usize].ty;
                let fty = self.inst(fty, gv);
                self.field_told(ty, fty, x.ty());
                let e = self.coerce(x, fty);
                let (_, p, off) = self.fplace(ty, ds.p, ds.off, fields + i);
                self.put(Dst { p, off }, e);
                if self.dr {
                    self.part(fty, p, off);
                }
            }
            self.tl_part(whole, trail::El::Field(fields + i));
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `}`");
            }
        }
        if self.p != end {
            self.err("expected `}`");
        }
        self.d.ext = false;
        self.land(s0);
        if self.tl_on {
            self.tl.flush();
        }
        let uni = kind == Form::Named
            && n != 0
            && self.g.adts[self.adt_of(self.sh(ty)).unwrap()].repr & crate::attr::UNION != 0
            && dk(x) != d::VARIANT;
        if uni && (seen.count_ones() != 1 || self.g.tok(end - 1).kind() == k::DOT2 || cnt != 1) {
            self.err("union expressions should have exactly one field");
        }
        if uni && self.lnt.is_some() {
            self.note_filled(ty, n, seen.trailing_zeros());
        }
        if cnt < n && !uni && !left_out {
            let start = crate::attr::start_of(self.g, end + 1);
            self.not_filled(start, ty, fields, n, &|i| i < 128 && seen >> i & 1 != 0);
        }
        self.p += 1;
        self.nostruct = ns;
        self.tl_done(whole, tk, ty);
        E::new(ty, v)
    }
    pub(super) fn paren(&mut self, want: Ty, dst: Dst) -> E {
        let end = self.p + self.t().payload();
        let args = std::mem::take(&mut self.astuple);
        if !args && self.g.tok(end + 1) == k::EQ && self.takes_apart(self.p) && self.g.tok(self.p - 1) != k::STAR {
            return self.destructure(self.p, end + 1);
        }
        self.p += 1;
        // `(match n { x => x }) << i`: the operator may give another type than it takes.
        if want != Ty::NONE && !args && self.is_blocklike(self.p) && is_operator(self.g.tok(end + 1)) {
            return self.paren_to(end, args, Ty::NONE, ND);
        }
        self.paren_to(end, args, want, dst)
    }
    /// What stands from here to the `)` or `,` at `end`; `args`: always a tuple.
    pub(super) fn paren_to(&mut self, end: u32, mut args: bool, want: Ty, dst: Dst) -> E {
        if self.p == end {
            self.p += 1;
            return Self::unit();
        }
        if self.t() == k::HASH && self.has_comma(self.p, end) {
            args |= crate::collect::attrs(self.g, self.p).1 & crate::collect::OFF != 0;
            self.elem();
            if self.p == end {
                self.p += 1;
                return Self::unit();
            }
        }
        let ns = std::mem::replace(&mut self.nostruct, false);
        // Tuple or parenthesised? The comma after the first element tells. Only if a tuple is expected,
        // which either could be, must that be known before parsing it.
        // Behind `Box::new` the expected type may be one without a size, which a tuple only coerces to later.
        let want = if want != Ty::NONE && self.unsized_(want) && self.has_comma(self.p, end) {
            Ty::NONE
        } else {
            want
        };
        let w = if want == Ty::NONE { want } else { self.norm(want, false) };
        let (s0, ext) = (self.due(), self.d.ext);
        if self.d.under && self.has_comma(self.p, end) {
            self.d.under = false;
        }
        let mut first = None;
        let tup = if w == Ty::NONE || self.is_var(w) {
            let c = if self.has_clo() && !self.has_comma(self.p, end) {
                want
            } else {
                Ty::NONE
            }; // it is not known yet where in a tuple it goes

            let d = if dst.p != NOREF && self.has_comma(self.p, end) {
                ND
            } else {
                dst
            };
            let e = self.expr(c, d);
            let more = args || self.p != end;
            first = Some(e);
            more
        } else {
            args || matches!(self.lk_any(w), Lt::Tuple(..)) && self.has_comma(self.p, end)
        };
        let r = if !tup {
            match first {
                Some(e) => e,
                None => self.expr(want, dst),
            }
        } else {
            let known = w != Ty::NONE
                && !w.is_local()
                && self.conc(w)
                && mods(w) == 0
                && matches!(self.g.itself(w), Some(Tk::Tuple(..)));
            // Without a layout yet (parameters, inference variables) elements still coerce.
            let part = if known || w == Ty::NONE || mods(w) != 0 {
                None
            } else if let Lt::Tuple(a) = self.lk(w) {
                Some((a, a.len()))
            } else {
                None
            };
            let (ds, v) = self.aggdst(w, dst);
            let mut tys = vec![];
            let mut fix = vec![];
            let (whole, first_val, start) = if self.tl_on {
                (self.tl.root(trail::El::Temp, Ty::NONE), self.tl.here(), self.p)
            } else {
                (NONE, NONE, 0)
            };
            if first.is_some() && self.tl_on {
                self.tl.flush();
                self.tl.val = first_val;
            }
            while self.p < end || first.is_some() {
                if self.t() == k::HASH {
                    self.elem();
                    continue;
                }
                let i = tys.len() as u32;
                let mut et = Ty::NONE;
                if known {
                    let Some(Tk::Tuple(a)) = self.g.itself(w) else {
                        unreachable!()
                    };
                    if i >= a.len() {
                        self.err("tuple has too many elements");
                    }
                    et = self.g.list(a)[i as usize];
                }
                self.d.ext = ext && first.is_none();
                if known {
                    let off = ds.off + self.g.field_off(w, i) as u32;
                    self.init(et, Dst { p: ds.p, off });
                    if self.dr {
                        self.part(et, ds.p, off);
                    }
                    tys.push(et);
                } else {
                    if let Some((a, n)) = part {
                        if i < n {
                            et = self.telem(a, i);
                            if self.is_var(et) && !self.has_clo() {
                                et = Ty::NONE;
                            }
                        }
                    }
                    let e = match first.take() {
                        Some(e) => e,
                        None => self.expr(et, ND),
                    };
                    self.gives(e, et);
                    let e = self.coerce(e, et);
                    let e = self.given(e);
                    let e = self.rv(e);
                    let n = self.norm(e.ty(), false);
                    // Where it goes depends on the types of all others.
                    let q = self.addr(ds.p, ds.off);
                    let f = self.e1(op::FIELD, Ty::NONE, q, i);
                    fix.push(f);
                    self.put(Dst { p: f, off: 0 }, e);
                    if self.dr {
                        self.part(n, f, 0);
                    }
                    tys.push(n);
                }
                self.tl_part(whole, trail::El::Field(trail::PART | i));
                if self.p != end && !self.eat(k::COMMA) {
                    self.err("expected `,` or `)`");
                }
            }
            let ty = if known {
                let Some(Tk::Tuple(l)) = self.g.itself(w) else {
                    unreachable!()
                };
                if tys.len() as u32 != l.len() {
                    self.err("tuple has too few elements");
                }
                w
            } else if tys.iter().all(|x| !x.is_local()) {
                self.intern_tuple(&tys)
            } else {
                let a = self.ltl.len() as u32;
                self.ltl.extend(&tys);
                self.lt.push(Lt::Tuple(Elems::own(a, tys.len() as u32)));
                Ty::local(self.lt.len() as u32 - 1)
            };
            self.land(s0);
            for f in fix {
                self.b.insts[f as usize].ty = ty;
            }
            self.tl_done(whole, start, ty);
            if rk(ds.p) == ADDR && dst.p == NOREF {
                self.b.locals[ri(ds.p)].ty = ty;
            }
            E::new(ty, v)
        };
        self.nostruct = ns;
        if self.p != end {
            self.err("expected `)`");
        }
        self.p += 1;
        r
    }
    /// Is `q..end` the inside of `[x; n]`?
    #[cold]
    pub(super) fn repeats(&self, mut q: u32, end: u32) -> bool {
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::SEMI => return true,
                k::COMMA => return false,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
        false
    }
    /// Is there a comma in `q..end` outside brackets and generic argument lists? Those follow `::`, or
    /// a type name after `as`; any other `<` compares.
    pub(super) fn has_comma(&self, q: u32, end: u32) -> bool {
        self.comma(q, end) != end
    }
    /// Where the first one is, or `end`.
    pub(crate) fn comma(&self, mut q: u32, end: u32) -> u32 {
        while q < end {
            let t = self.g.tok(q);
            match t.kind() {
                k::COMMA => return q,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::PATH if matches!(self.g.tok(q + 1), k::LT | k::SHL) => {
                    q = self.g.skip_angles(q + 1);
                    continue;
                }
                // `<T as Trait<A, B>>::f`, where an operand is due.
                k::LT
                    if {
                        let u = self.g.tok(q - 1);
                        !matches!(u.kind(), k::IDENT..=k::BSTR | k::RP | k::RB | k::RC | k::NTC)
                            || u.kind() == k::KW
                                && !matches!(u.payload(), s::SELF | s::SELFTY | s::AWAIT | s::TRUE | s::FALSE)
                    } =>
                {
                    q = self.g.skip_angles(q);
                    continue;
                }
                k::KW if t == kw(s::AS) => {
                    q += 1;
                    while matches!(self.g.tok(q).kind(), k::STAR | k::AND | k::ANDAND | k::LIFE)
                        || matches!(self.g.tok(q), x if x == kw(s::CONST) || x == kw(s::MUT))
                    {
                        q += 1;
                    }
                    while self.g.tok(q + 1) == k::PATH && self.g.tok(q + 2) != k::LT {
                        q += 2;
                    }
                    if self.g.tok(q + 1) == k::LT {
                        q = self.g.skip_angles(q + 1);
                        continue;
                    }
                    continue;
                }
                _ => {}
            }
            q += 1;
        }
        end
    }
    /// Is the expression from `p` to `end` a constant or `const {}`, of which each use is a new value?
    fn made_anew(&self, mut p: u32, mut end: u32) -> bool {
        loop {
            let t = self.g.tok(p);
            match t.kind() {
                k::NTO => p += 1,
                k::LP if p + t.payload() + 1 == end => {
                    p += 1;
                    end -= 1;
                }
                _ => return self.kpath == (p, end) || t == kw(s::CONST),
            }
        }
    }
    /// Is it a constant with an `as`? In `[K as Box<dyn T>; 0]` it is not even made (`check_constness` of rustc).
    #[cold]
    fn cast_const(&self, p: u32, end: u32) -> bool {
        let ((a, mut b), mut p) = (self.kpath, p);
        while self.g.tok(p).kind() == k::LP {
            p += 1;
            b += 1;
        }
        a == p && b < end && self.g.tok(b) == kw(s::AS) && self.g.skip_ty(b + 1) == end
    }
    pub(super) fn array(&mut self, want: Ty, dst: Dst) -> E {
        self.array_(want, dst, 0)
    }
    /// `free`: that many elements are not told what they will become.
    fn array_(&mut self, want: Ty, dst: Dst, free: u32) -> E {
        let end = self.p + self.t().payload();
        if self.g.tok(end + 1) == k::EQ {
            return self.destructure(self.p, end + 1);
        }
        let mark = self.mark();
        let (s0, ext) = (self.due(), std::mem::take(&mut self.d.ext));
        self.p += 1;
        let ext = ext && !self.repeats(self.p, end);
        let ns = std::mem::replace(&mut self.nostruct, false);
        let (mut el, mut code) = (Ty::NONE, false);
        if want != Ty::NONE {
            let w = self.sh(want);
            if mods(w) == 0 {
                match self.lk(w) {
                    Lt::Array(e, _) | Lt::Slice(e) => el = e,
                    _ => {}
                }
            }
        }
        let open = el == Ty::NONE || self.is_var(el);
        // One of its own, also where it is known what variable it will be: the elements may have to be made again, as
        // another type than the first one had.
        if open {
            code = el == Ty::NONE;
            el = self.newvar(false);
        }
        let l0 = self.b.locals.len() as u32;
        let (ds, v) = self.aggdst(Ty::NONE, dst);
        let again = |s: &mut Self, ptr: Ty| {
            s.rewind(&mark);
            s.d.ext = ext;
            s.nostruct = ns;
            s.lt.push(Lt::Array(ptr, Len::ZERO));
            s.array_(Ty::local(s.lt.len() as u32 - 1), dst, 0)
        };
        let (mut n, mut repeated) = (0u32, None);
        let whole = self.tl_whole(end, Ty::NONE);
        while self.p < end {
            if self.t() == k::HASH {
                self.elem();
                continue;
            }
            // A closure after a fn item: both are pointers, which says what the closure takes.
            if n != 0 && open && self.at_clo() && self.is_code(el) {
                let ptr = self.reify(E::new(el, V::Unit)).ty();
                return again(self, ptr);
            }
            let ne = self.norm(el, false);
            let d = if n == 0 {
                Dst { p: ds.p, off: ds.off }
            } else if self.conc(ne) {
                Dst { p: ds.p, off: ds.off + n * self.g.layout(ne).size }
            } else {
                let q = self.addr(ds.p, ds.off);
                let i = self.imm(n as i64);
                Dst { p: self.e2(op::ELEM, ne, q, i), off: 0 }
            };
            let fwd = rk(d.p) != TMP && !(self.dr && n == 0 && !self.is_tail(end));
            self.d.ext = ext;
            let (e0, t0, c0) = (self.p, self.pos(), self.iconsts.len());
            self.elem1 = e0;
            let e = self.expr(if n < free { Ty::NONE } else { el }, if fwd { d } else { ND });
            self.elem1 = 0;
            self.gives(e, el);
            if std::mem::take(&mut self.none) {
                if !self.eat(k::COMMA) && self.p != end {
                    self.err("expected `,` or `]`");
                }
                continue;
            }
            if code {
                if n == 0 {
                    code = self.is_code(e.ty());
                } else {
                    if let Some(t) = self.raised(el, e.ty()) {
                        el = t;
                    }
                    code = false;
                }
            }
            let e = if n == 0
                && self.is_var(el)
                && self.p != end
                && !matches!(self.t().kind(), k::SEMI)
                && self.at_clo_in(e0)
            {
                self.decay(e)
            } else {
                e
            };
            let (w, f) = (self.sh(el), self.sh(e.ty()));
            // Fn items that are not all the same one: pointers, from the first on.
            if n != 0
                && open
                && w != f
                && self.is_code(w)
                && (self.is_code(f) && self.same(w, f) == Answer::No
                    || mods(f) == 0 && matches!(self.lk_any(f), Lt::FnPtr(_, _)))
            {
                let ptr = self.reify(E::new(w, V::Unit)).ty();
                // One that is safe becomes unsafe for the second.
                let ptr = if n == 1 {
                    self.raised(ptr, f).unwrap_or(ptr)
                } else {
                    ptr
                };
                return again(self, ptr);
            }
            // A `Box<dyn Debug>` after a `Box<u8>`: all are such.
            if n != 0 && open && !w.is_prim() && mods(w) == 0 && self.widens(w, f) {
                return again(self, f);
            }
            let e = if n != 0 && open && w != f && mods(w) != 0 && mods(f) != 0 {
                if self.tl_on {
                    self.tl_coerce(w);
                    self.tl.flush();
                }
                let e = self.rv(e);
                let r = self.coerce_refs(e, w, f);
                if self.tl_on {
                    self.tl.pend = None;
                }
                match r {
                    Some(e) => e,
                    // The elements before must become what this one is. Then all are made again, to be converted as
                    // they are made.
                    None => {
                        let e = E::new(
                            w,
                            if self.cls(w) == Cls::Fat {
                                F(self.imm(0), self.imm(0))
                            } else {
                                S(self.imm(0))
                            },
                        );
                        if self.coerce_refs(e, f, w).is_none() {
                            self.must(w, f);
                        }
                        self.rewind(&mark);
                        self.d.ext = ext;
                        self.nostruct = ns;
                        self.lt.push(Lt::Array(f, Len::ZERO));
                        return self.array_(Ty::local(self.lt.len() as u32 - 1), dst, n);
                    }
                }
            } else {
                self.coerce(e, el)
            };
            if n == 0 && self.eat(k::SEMI) {
                let anew = self.made_anew(e0, self.p - 1);
                let shut = self.p - 1;
                let e = self.rv(e);
                let before = self.tl.l.len();
                self.tl_part(whole, trail::El::Index);
                let given = before..self.tl.l.len();
                let holes = std::mem::replace(&mut self.holes, true);
                // rustc has always allowed a generic `Self` here, and tells whoever asks that it is no good.
                self.repeats = true;
                let cnt = self.const_usize();
                self.repeats = false;
                self.holes = holes;
                if cnt.is_zero() {
                    // `[x; 0]` has no element that `x` would become.
                    let gives = self.tl.l[given].iter_mut().filter(|e| e.k == trail::K::Give);
                    gives.for_each(|e| e.k = trail::K::Nothing);
                }
                if self.p != end {
                    self.err("expected `]`");
                }
                if !anew && cnt.or_many() > 1 && !self.sh(el).is_prim() {
                    if Self::ln_open(cnt) || self.norm(el, false).is_local() {
                        self.reps.push((cnt, el, e0));
                    } else {
                        self.oblige(COPY.into(), el, Written::at(e0));
                    }
                }
                let val = match e.v() {
                    S(r) => r,
                    Done => self.addr(d.p, d.off),
                    M(p, o) => self.addr(p, o),
                    F(..) => {
                        let t = self.memlocal(el);
                        self.put(t, e);
                        t.p
                    }
                    _ => self.imm(0),
                };
                if e.v() != Unit && !self.uninit(t0) {
                    self.u(d.p);
                    self.u(val);
                    let x = self.b.extra.len() as u32;
                    self.b.extra.extend([d.p, d.off, val, cnt.bits()]);
                    let byref = !matches!(e.v(), S(_)) as u16;
                    self.raw(op::FILL, byref, el, x, 0);
                }
                if self.dr && cnt.is_zero() && !anew && !self.cast_const(e0, shut) {
                    self.drop_unused(e.typed(el));
                }
                if cnt.is_zero() && self.g.tok(e0) == kw(s::CONST) {
                    self.unmade(t0, c0);
                }
                repeated = Some(cnt);
                break;
            }
            self.put(d, e);
            self.tl_part(whole, trail::El::Index);
            if self.dr {
                self.part(el, d.p, d.off);
            }
            n += 1;
            if !self.eat(k::COMMA) && self.p != end {
                self.err("expected `,` or `]`");
            }
        }
        self.land(s0);
        self.p = end + 1;
        self.nostruct = ns;
        let ne = self.norm(el, false);
        let n = repeated.unwrap_or(Len::of(n));
        self.huge |= n.ty().is_some();
        let ty = if n.ty().is_some() {
            self.mkarr(ne, n)
        } else if !ne.is_local() {
            self.intern(Tk::Array(ne, n))
        } else {
            self.lt.push(Lt::Array(ne, n));
            Ty::local(self.lt.len() as u32 - 1)
        };
        if dst.p == NOREF {
            self.b.locals[ri(ds.p)].ty = ty;
        }
        self.tl_done(whole, mark.p, ty);
        let now = self.pos();
        if now - mark.n >= crate::arrays::FEW
            && !self.cmode
            && !self.dead
            && {
                let i = &self.b.insts[now as usize - 1];
                i.op == op::STORE && matches!(rk(i.b), IMM | BIG | OBJ | TMP) || i.op == op::COPY
            }
            && self.g.opt.has(crate::opt::ARRAYS)
        {
            self.b
                .arrs
                .push(crate::arrays::Arr { a: mark.n, b: now, l0, to: ds.p, off: ds.off, ty });
        }
        E::new(ty, v)
    }
    /// `[const { .. }; 0]` does not ask for the value, which need not exist. Its code is from `t0` on, its constants
    /// from number `c0` on.
    #[cold]
    fn unmade(&mut self, t0: u32, c0: usize) {
        for i in &mut self.b.insts[t0 as usize..] {
            i.op = op::NOP;
        }
        self.roots.retain(|r| ri(r.0) < t0 as usize);
        for c in &mut self.iconsts[c0..] {
            c.off = true;
        }
    }
    /// Has all code from `t0` on only called `MaybeUninit::uninit`? Then it goes: there is nothing to write in
    /// `[MaybeUninit::uninit(); N]`, of which formatting has many.
    pub(super) fn uninit(&mut self, t0: u32) -> bool {
        if self.cmode || self.incl || self.pos() != t0 + 1 {
            return false;
        }
        let i = self.b.insts[t0 as usize];
        if !matches!(i.op, op::CALL | op::CALLG) || i.a & GENF == 0 {
            return false;
        }
        let f = self.b.gcalls[(i.a & !GENF) as usize].0;
        let Some(f) = f.as_fn() else { return false };
        let f = &self.g.fns[f];
        let is = f.params.len() == 0
            && self.adt_of(f.self_ty).is_some_and(|a| self.g.adts[a].is(La::MAYBE_UNINIT))
            && self.g.name(f.name) == "uninit";
        if is {
            self.b.insts[t0 as usize].op = op::NOP;
        }
        is
    }
}

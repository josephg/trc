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
    /// Is `x` a struct or variant of another crate that says `#[non_exhaustive]`? Then only that crate makes one, and
    /// patterns need a `..`.
    #[inline]
    pub(crate) fn closed(&self, x: Def) -> bool {
        let g = self.g;
        let (a, open) = if dk(x) == d::VARIANT {
            let v = &g.variants[VariantId::of(x)];
            (v.adt, v.open)
        } else {
            (AdtId::of(x), !g.adts[AdtId::of(x)].is_enum() && g.adts[AdtId::of(x)].der & crate::attr::OPEN != 0)
        };
        open && a < g.base.adts && g.own(self.p)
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
    pub(crate) fn has(&mut self, ty: Ty, p: Ref, o: u32, x: VariantId) -> Ref {
        let t = self.norm(ty, false);
        let c = self.tagc;
        let c = if (c.0, c.1, c.4) == (p, o, t) {
            Some((c.2, c.3))
        } else {
            None
        };
        if let Some((r, true)) = c {
            let v = self.imm(self.g.disc(x));
            return self.bin(op::EQ, self.discty(x), r, v);
        }
        // For the captures of closures it is a use of the whole.
        if self.incl || !self.conc(t) {
            let q = self.addr(p, o);
            return self.e1(op::ISVAR, t, q, x.bits());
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
    fn discty(&self, x: VariantId) -> Ty {
        let r = self.g.adts[self.g.variants[x].adt].int_type();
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
                return (self.imm(self.g.disc(v0.nth(e.one))), self.discty(v0));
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
        let (t, v) = (self.norm(ty, false), VariantId::of(x));
        if !self.conc(t) {
            let (p, o) = if ds.off > Inst::FAR {
                (self.addr(ds.p, ds.off), 0)
            } else {
                (ds.p, ds.off)
            };
            self.u(p);
            self.raw(op::SETVAR, Mode::at_offset(o), t, p, v.bits());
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
}

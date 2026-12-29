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
    /// The integer type of a kind.
    pub(super) fn kty(k: u8) -> Ty {
        if k & 4 != 0 { t::I8 } else { t::U8 }.nth((k & 3) as u32)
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
}

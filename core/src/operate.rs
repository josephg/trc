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
    pub(super) fn bin(&mut self, o: Op, ty: Ty, a: Ref, b: Ref) -> Ref {
        if let (Some(x), Some(y)) = (self.b.cval(a), self.b.cval(b)) {
            let mut kd = self.kind(ty);
            if kd == 0 && o.is_comparison() {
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
                        if let Some(v) = fold(o.wraps(), x, y, kd) {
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
        } else if matches!(o, op::checked!()) && (!self.cmode || self.prom && ty.is_local()) {
            self.may_fail(o, ty, a, b);
        }
        if o == op::REM && !self.cmode && self.is_flo(ty) {
            return self.frem(ty, a, b);
        }
        let r = self.e2(o, ty, a, b);
        if matches!(o, op::checked!()) {
            self.tell(pn::OP);
        }
        r
    }
    /// Full expression, including assignment.
    #[inline]
    pub fn expr(&mut self, want: Ty, dst: Dst) -> E {
        unreachable!()
    }
    #[cold]
    #[inline(never)]
    pub(super) fn deep(&self) -> ! {
        self.err("nested too deeply")
    }
    pub(super) fn unary<const DR: bool>(&mut self, want: Ty, dst: Dst) -> E {
        unreachable!()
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
}

//! What stands behind an expression: fields, indexes, and the pointers that these go through.
use super::*;

impl<'g> Fx<'g> {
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

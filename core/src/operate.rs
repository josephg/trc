//! Expressions with operators, by precedence, and assignments. What stands between operators is read by literals.rs and
//! postfix.rs.
use super::*;

impl<'g> Fx<'g> {
    #[cold]
    #[inline(never)]
    pub(super) fn deep(&self) -> ! {
        self.err("nested too deeply")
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

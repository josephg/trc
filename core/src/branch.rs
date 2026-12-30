//! `if`, `match`, loops, `return` and `?` in the flow of a body, and one type for what several branches give.
use super::*;

impl<'g> Fx<'g> {
    // ---- control flow
    /// Where fn `f` was being read when something was wrong that has no place of its own, such as the size of a type.
    #[cold]
    pub fn lost(&self, f: FnId) -> u32 {
        let x = &self.g.fns[f];
        if self.p >= crate::X0 {
            return self.p;
        }
        // What was read last is before the cursor.
        if x.has_body() && self.p > x.body() + 1 && self.p < x.body() + self.g.tok(x.body()).payload() {
            self.p - 1
        } else {
            x.sig
        }
    }
    // This and others that are `inline(never)`: within `primary` they make every expression take more stack.
}

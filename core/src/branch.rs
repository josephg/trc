//! `if`, `match`, loops, `return` and `?` in the flow of a body, and one type for what several branches give.
use super::*;

impl<'g> Fx<'g> {
    // ---- control flow
    /// Goes over the generic arguments at the cursor, in the pattern at `from`: with `None::<u8>=x` to the `>=`, of
    /// which only the `=` is left then. Says whether there were some.
    pub(super) fn past_arguments(&mut self, from: u32) -> bool {
        let q = self.p;
        // Behind a name there is a `::` in front of them, and else it is no pattern: that is told by who reads it.
        if !matches!(self.t(), k::LT | k::SHL) || q != from && self.g.tok(q - 1).kind() == k::IDENT {
            return false;
        }
        self.p = self.g.skip_angles(q);
        if matches!(self.t(), k::GE | k::SHREQ) {
            self.eqp = self.p;
        }
        true
    }
    pub(super) fn skip_to(&mut self, t: u32) {
        let (from, mut path) = (self.p, false);
        loop {
            if self.past_arguments(from) && t == k::EQ && self.at_eq() {
                return;
            }
            let x = self.t();
            if x == t {
                return;
            }
            match x.kind() {
                k::LP | k::LB | k::LC => {
                    self.p += x.payload();
                }
                k::LT => path = true,
                k::COMMA if path => {}
                k::EOF | k::RC | k::SEMI | k::RP | k::RB | k::COMMA => self.no_pat(t, from),
                _ => {}
            }
            self.p += 1;
        }
    }
    /// The pattern at `from` is not followed by `t`.
    #[cold]
    fn no_pat(&self, t: u32, from: u32) -> ! {
        if t == k::COLON {
            let mut q = from;
            while matches!(self.g.tok(q), k::AND | k::ANDAND) || self.g.tok(q) == kw(s::MUT) {
                q += 1;
            }
            if self.g.tok(q).kind() != k::IDENT {
                fail(q, format!("expected parameter name, found {}", crate::wording::token(self.g, q)));
            }
            while self.g.tok(q + 1) == k::PATH {
                q += 2;
            }
            let found = crate::wording::token(self.g, q + 1);
            fail(q + 1, format!("expected one of `:`, `@`, or `|`, found {found}"));
        }
        fail(
            from,
            if t == kw(s::IN) {
                "missing `in` in `for` loop"
            } else {
                "expected `=` after the pattern"
            },
        )
    }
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

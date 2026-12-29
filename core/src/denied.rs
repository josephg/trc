//! Lints that rustc denies without being asked, about bodies: found where the construct is read, so that a program
//! without it does not pay. What is not certain is no
//! finding: a false alarm is worse than none. The levels come from lint.rs.
use super::*;
use crate::lint::l;

/// Notes a finding.
#[cold]
pub fn found(g: &G, q: u32, lint: u8, m: impl Into<String>) {
    g.lint.note(g, q, lint, m.into());
}

/// Can an operand begin behind `t`, so that a `&` there is no operator with two?
fn before_operand(t: u32) -> bool {
    matches!(t.kind(), k::LP | k::LB | k::LC | k::COMMA | k::EQ | k::SEMI | k::FATARROW | k::COLON)
        || t == kw(s::RETURN)
}

impl Fx<'_> {
    /// The `static mut` whose path ends before the cursor is used: is a reference made to it, or to a field?
    #[cold]
    #[inline(never)]
    pub(super) fn of_static_mut(&mut self) {
        let (g, q) = (self.g, self.p - 1);
        if g.edition_of(q) < "2024" || g.old.making || !g.mine(q) {
            return;
        }
        let (mut a, mut z) = (q, self.p);
        while g.tok(a - 1) == k::PATH && matches!(g.tok(a - 2).kind(), k::IDENT | k::KW) {
            a -= 2;
        }
        while g.tok(z) == k::DOT
            && matches!(g.tok(z + 1).kind(), k::IDENT | k::INT)
            && g.tok(z + 2).kind() != k::LP
            && g.tok(z + 2) != k::PATH
        {
            z += 2;
        }
        if g.tok(z) == k::DOT {
            if g.tok(z + 1).kind() == k::IDENT {
                self.smut = z + 1;
            }
            return;
        }
        while g.tok(a - 1).kind() == k::LP
            && g.tok(z).kind() == k::RP
            && !matches!(g.tok(a - 2).kind(), k::IDENT | k::MACID | k::GT | k::RP | k::RB | k::BANG)
        {
            (a, z) = (a - 1, z + 1);
        }
        if matches!(g.tok(z).kind(), k::LB | k::LP | k::ODD | k::DOT) {
            return;
        }
        let m = g.tok(a - 1) == kw(s::MUT);
        let p = a - 1 - m as u32;
        let lent = matches!(g.tok(p), k::AND | k::ANDAND) && before_operand(g.tok(p - 1));
        let named = !m && g.tok(p) == k::EQ && g.tok(p - 1).kind() == k::IDENT && g.tok(z) == k::SEMI && {
            let r = p - 2 - (g.tok(p - 2) == kw(s::MUT)) as u32;
            g.tok(r) == kw(s::REF) && g.tok(r - 1) == kw(s::LET)
        };
        if lent || named {
            self.static_lent(a, m);
        }
    }
    #[cold]
    pub(super) fn static_lent(&self, q: u32, m: bool) {
        found(
            self.g,
            q,
            l::static_mut_refs,
            format!("creating a {} reference to mutable static", if m { "mutable" } else { "shared" }),
        );
    }
}

//! Where the text names lifetimes: the list of a fn, the end of an `impl Trait`.
use super::*;

/// Where the type `impl A + B` at `q` ends.
pub(super) fn impl_end(g: &G, mut q: u32) -> (u32, bool) {
    q += 1;
    let mut deep = 0;
    loop {
        match g.tok(q) {
            k::LT => deep += 1,
            k::SHL => deep += 2,
            k::GT if deep > 0 => deep -= 1,
            k::SHR if deep > 1 => deep -= 2,
            // The first `>` ends its own list, the other one that around it: `impl IntoIterator<Item = impl Into<u8>>`.
            k::SHR if deep == 1 => return (q, true),
            t if matches!(t.kind(), k::LP | k::LB) || deep > 0 && t.kind() == k::LC => q += t.payload(),
            t if matches!(t.kind(), k::RP | k::RB | k::LC | k::SEMI | k::EOF)
                || matches!(t, k::GT | k::SHR | k::GE | k::SHREQ)
                || t == kw(s::WHERE) =>
            {
                return (q, false)
            }
            k::COMMA | k::EQ if deep == 0 => return (q, false),
            _ => {}
        }
        q += 1;
    }
}
/// The lifetimes that the list at `q` begins with.
pub(super) fn own_lifes(g: &G, q: u32) -> Vec<u32> {
    let (mut l, mut q, mut head) = (vec![], q + 1, true);
    loop {
        match g.tok(q) {
            k::COMMA => head = true,
            k::HASH if head => {
                q = g.generic_attrs(q);
                continue;
            }
            t if t.kind() == k::LIFE => {
                if std::mem::take(&mut head) {
                    l.push(t.payload());
                }
            }
            k::COLON | k::PLUS => {}
            _ => return l,
        }
        q += 1;
    }
}
/// The `<..>` before the parameters at `sig`, if there is one: it may have lifetimes only.
pub fn own_list(g: &G, sig: u32) -> u32 {
    if !matches!(g.tok(sig - 1), k::GT | k::SHR) {
        return 0;
    }
    let (mut q, mut d) = (sig, 0);
    loop {
        q -= 1;
        match g.tok(q).kind() {
            // `Item<'a>=&'a T`
            k::GT | k::GE => d += 1,
            k::SHR | k::SHREQ => d += 2,
            k::LT => d -= 1,
            k::SHL => d -= 2,
            _ => {}
        }
        if d <= 0 {
            return q;
        }
    }
}

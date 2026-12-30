//! Where the text names lifetimes: the list of a fn, the end of an `impl Trait`.
use super::*;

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

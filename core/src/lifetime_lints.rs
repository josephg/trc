//! The lints about how a signature writes its lifetimes: `mismatched_lifetime_syntaxes` and `elided_lifetimes_in_paths`.
use crate::glob::*;
use derust_body::ty_parse::{Spot, Way};

/// The fns of this crate that have a text, with how each writes its lifetimes. What is wrong in one is told elsewhere.
fn spots(g: &G) -> impl Iterator<Item = (&Func, &[Spot])> {
    g.own_fns().filter(|f| g.has_text(*f)).filter_map(|f| {
        let read = crate::fail::unless_wrong(|| g.signature_of_fn(f))?;
        Some((&g.fns[f], &read.spots.0[..]))
    })
}
/// Where a type in the signature of a fn has lifetimes that are not written.
pub fn hidden(g: &G) -> Vec<u32> {
    let all = spots(g).flat_map(|(_, spots)| spots);
    all.filter(|spot| spot.way == Way::Hidden).map(|spot| spot.at).collect()
}
/// The signatures in which one lifetime is written in different ways, in the parameters and the result: where, and the
/// message.
pub fn mismatched(g: &G) -> Vec<(u32, String)> {
    let mut found = vec![];
    for (fun, spots) in spots(g) {
        let mut of_result: Vec<_> = spots.iter().filter(|spot| spot.in_result).map(|spot| spot.is).collect();
        of_result.sort();
        of_result.dedup();
        for lifetime in of_result.into_iter().filter(|is| *is != g.terms.erased()) {
            let all: Vec<&Spot> = spots.iter().filter(|spot| spot.is == lifetime).collect();
            if all.iter().all(|spot| spot.in_result) {
                continue;
            }
            let first = |way: Way| all.iter().find(|spot| spot.way == way).map(|spot| spot.at);
            let (hidden, elided) = (first(Way::Hidden), first(Way::Elided));
            let (what, other) = match (hidden, elided, first(Way::Named)) {
                (Some(_), Some(_), Some(_)) => ("hiding or eliding", "named"),
                (Some(_), Some(_), None) => ("hiding", "elided"),
                (Some(_), None, Some(_)) => ("hiding", "named"),
                (None, Some(_), Some(_)) => ("eliding", "named"),
                _ => continue,
            };
            let at = hidden.or(elided).expect("there are two ways");
            // Of a type that a macro makes nobody can say where.
            if at < crate::X0 || fun.sig >= crate::X0 {
                found.push((at, format!("{what} a lifetime that's {other} elsewhere is confusing")))
            }
        }
    }
    found
}

//! The C calling conventions of the targets.
use crate::glob::*;

/// Fns in `extern` blocks: aggregates by value would go by our own convention, which is not C's.
pub fn check(g: &G) {
    for f in g.fns.slice(NBF as usize, g.fns.len() - NBF as usize) {
        if f.body != 0 || f.tr != 0 { continue; }
        for t in g.tylist.slice(f.params as usize, f.nparams as usize).iter().chain([&f.ret]) {
            if !g.is_unit(*t) && g.layout(*t).kind == 0 { fail(f.sig, format!("unsupported: `{}` by value in the signature of an extern fn", g.tyname(*t))); }
        }
    }
}

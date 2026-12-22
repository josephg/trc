//! What the writers of all file formats share: which code and data get into the program, and in which order.
use crate::{cg::*, glob::*};

/// A run of consecutive functions compiled by one worker. Offsets are in bytes of its code.
#[derive(Clone, Copy, Default)]
pub struct Batch { pub worker: u32, pub start: u32, pub end: u32, pub r0: u32, pub r1: u32, pub f0: u32, pub f1: u32 }
pub fn a(x: usize, n: usize) -> usize { (x + n - 1) & !(n - 1) }
/// Raw image pointer shared by the parallel copy/patch/hash passes (disjoint ranges).
pub struct Img(pub *mut u8);
unsafe impl Sync for Img {}

/// The names of the imported fns in declaration order, noted in `Func::import`, and the number of `exit`.
pub fn imports(g: &G) -> (Vec<&str>, usize) {
    let mut names = vec![];
    for i in 0..g.fns.len() {
        let f = &g.fns[i];
        if f.body == 0 && f.tr == 0 { let n = g.name(f.name); let j = names.iter().position(|x| *x == n).unwrap_or_else(|| { names.push(n); names.len() - 1 }); g.fns.at(i).import = j as u32; }
    }
    let exit = names.iter().position(|x| *x == "exit").unwrap_or_else(|| { names.push("exit"); names.len() - 1 });
    (names, exit)
}
/// `all`: the batches and after them the instances that are reachable; `ipos`: the place of each instance there; `lits`: the objects
/// made for bodies that are reachable.
pub struct Order { pub all: Vec<Batch>, pub lits: Vec<usize>, pub ipos: Vec<u32> }
/// Generic instances and string literals were numbered in whatever order the workers met them.
/// Walks references breadth-first from the ordinary functions: that order is reproducible.
pub fn order<C: Gen>(g: &G, cgs: &[C], batches: &[Batch], insts: *const Batch, fnobjs: &[(u32, u32)]) -> Order {
    let mut all = batches.to_vec();
    let lit = *g.nstr1 as usize;
    let mut lits: Vec<usize> = vec![];
    let mut ipos = vec![u32::MAX; g.insts.len()];
    let mut seen = vec![false; g.objs.len()];
    // Code that the values of constants point to.
    let mut add = |t: u32, all: &mut Vec<Batch>| if t & RINST != 0 { let id = (t & (RINST - 1)) as usize; if ipos[id] == u32::MAX { ipos[id] = all.len() as u32; all.push(unsafe { *insts.add(id) }); } };
    for x in fnobjs.iter().filter(|x| (x.0 as usize) < lit) { add(x.1, &mut all); }
    let mut i = 0;
    while i < all.len() {
        let b = all[i];
        i += 1;
        for r in &cgs[b.worker as usize].relocs()[b.r0 as usize..b.r1 as usize] {
            if r.target >> 30 == 1 { let o = (r.target & 0x3fff_ffff) as usize; if o >= lit { let n = lits.len(); reach(g, o, lit, &mut seen, &mut lits); for x in fnobjs.iter() { if lits[n..].contains(&(x.0 as usize)) { add(x.1, &mut all); } } } }
            else if r.target >> 30 != 2 { add(r.target, &mut all); }
        }
    }
    Order { all, lits, ipos }
}
/// Lists object `o`, made while bodies were compiled, and all it points to.
fn reach(g: &G, o: usize, lit: usize, seen: &mut [bool], lits: &mut Vec<usize>) {
    if o < lit || seen[o] { return; }
    seen[o] = true; lits.push(o);
    for r in unsafe { &(*g.objs[o]).relocs } { reach(g, r.1 as usize, lit, seen, lits); }
}
/// Objects backing `static`s must stay writable/addressable in data.
pub fn g_static(g: &G, i: usize) -> bool { g.consts.len() > 0 && i >= *g.nstr0 as usize && i < *g.nstr1 as usize }

//! Direct Mach-O executable writer (arm64 macOS), including the ad-hoc signature. No linker.
use crate::{cg::*, glob::*, par::par, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::*};

const PAGE: usize = 0x4000;
const BASE: u64 = 0x1_0000_0000;

/// A run of consecutive functions compiled by one worker.
#[derive(Clone, Copy, Default)]
pub struct Batch { pub worker: u32, pub start: u32, pub end: u32, pub r0: u32, pub r1: u32, pub f0: u32, pub f1: u32 }

struct W(Vec<u8>);
impl W {
    fn u32(&mut self, v: u32) { self.0.extend(v.to_le_bytes()) }
    fn u64(&mut self, v: u64) { self.0.extend(v.to_le_bytes()) }
    fn n16(&mut self, s: &str) { let mut b = [0u8; 16]; b[..s.len()].copy_from_slice(s.as_bytes()); self.0.extend(b) }
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, n: &str, va: u64, vs: u64, fo: u64, fs: u64, prot: u32, nsec: u32) { self.u32(0x19); self.u32(72 + 80 * nsec); self.n16(n); self.u64(va); self.u64(vs); self.u64(fo); self.u64(fs); self.u32(prot); self.u32(prot); self.u32(nsec); self.u32(0) }
    fn sect(&mut self, n: &str, s: &str, va: u64, sz: u64, off: u32, al: u32, fl: u32) { self.n16(n); self.n16(s); self.u64(va); self.u64(sz); for v in [off, al, 0, 0, fl, 0, 0, 0] { self.u32(v) } }
}
fn a(x: usize, n: usize) -> usize { (x + n - 1) & !(n - 1) }
/// Raw image pointer shared by the parallel copy/patch/hash passes (disjoint ranges).
struct Img(*mut u8);
unsafe impl Sync for Img {}

/// Room for the Mach-O header in front of the code.
pub const HDR: usize = 0x400;

/// Lays out, relocates, hashes and returns the finished image as (pointer, length).
/// `fnpos[f]` holds (batch, word offset) for compiled functions.
pub fn link(g: &G, cgs: &[Cg], batches: &[Batch], fnpos: &VArr<(u32, u32)>, insts: *const Batch, threads: usize) -> (*mut u8, usize) {
    // Imports and stubs, in declaration order.
    let mut imps: Vec<u32> = vec![];
    let mut imp_names = vec![];
    for i in g.externs.iter().map(|f| *f as usize).chain(g.base.fns as usize..g.fns.len()) {
        let f = &g.fns[i];
        if f.body == 0 && f.tr == 0 { let n = g.name(f.name); let j = imp_names.iter().position(|x| *x == n).unwrap_or_else(|| { imp_names.push(n); imp_names.len() - 1 }); g.fns.at(i).import = j as u32; }
        let _ = &mut imps;
    }
    let exit = imp_names.iter().position(|x| *x == "exit").unwrap_or_else(|| { imp_names.push("exit"); imp_names.len() - 1 });
    let fnobjs = g.fnobjs.lock().unwrap();
    // Generic instances and string literals were numbered in whatever order the workers met them.
    // Walk references breadth-first from the ordinary functions: that order is reproducible.
    let mut all = batches.to_vec();
    let lit = *g.nstr1 as usize;
    let mut lits: Vec<usize> = vec![];
    let mut ipos = vec![u32::MAX; g.insts.len()];
    {
        let mut seen = vec![false; g.objs.len()];
        // Code that the values of constants point to.
        let mut add = |t: u32, all: &mut Vec<Batch>| if t & RINST != 0 { let id = (t & (RINST - 1)) as usize; if ipos[id] == u32::MAX { ipos[id] = all.len() as u32; all.push(unsafe { *insts.add(id) }); } };
        for x in fnobjs.iter().filter(|x| (x.0 as usize) < lit) { add(x.1, &mut all); }
        let mut i = 0;
        while i < all.len() {
            let b = all[i];
            i += 1;
            for r in &cgs[b.worker as usize].relocs[b.r0 as usize..b.r1 as usize] {
                if r.target >> 30 == 1 { let o = (r.target & 0x3fff_ffff) as usize; if o >= lit { let n = lits.len(); reach(g, o, lit, &mut seen, &mut lits); for x in fnobjs.iter() { if lits[n..].contains(&(x.0 as usize)) { add(x.1, &mut all); } } } }
                else if r.target >> 30 != 2 { add(r.target, &mut all); }
            }
        }
    }
    let batches = &all[..];
    // Text layout.
    let mut bases = Vec::with_capacity(batches.len());
    let mut at = HDR;
    for b in batches { bases.push(at); at += (b.end - b.start) as usize * 4; }
    let stubs = at;
    at += imp_names.len() * 12;
    let panic = at;
    at += 8;
    // Objects: pointer-free, immutable byte strings go to text, the rest to data.
    let nobj = g.objs.len();
    let mut oaddr = vec![0u64; nobj];
    let ob = |i: usize| unsafe { &*g.objs[i] };
    let cstart = at;
    let code = |t: u32| if t & RINST != 0 { bases[ipos[(t & (RINST - 1)) as usize] as usize] } else { let fi = &g.fns[t as usize]; if fi.body == 0 { stubs + fi.import as usize * 12 } else { let q = fnpos[t as usize]; bases[q.0 as usize] + (q.1 - batches[q.0 as usize].start) as usize * 4 } };
    for x in fnobjs.iter() { if x.1 & RINST == 0 || ipos[(x.1 & (RINST - 1)) as usize] != u32::MAX { oaddr[x.0 as usize] = code(x.1) as u64; } }
    for i in 1..lit { let o = ob(i); if o.align == 1 && o.relocs.is_empty() && !g_static(g, i) { oaddr[i] = at as u64; at += o.bytes.len(); } }
    // String literals of function bodies were numbered in whatever order the workers met them. Laying
    // them out by first use makes the output reproducible and drops those used only by dead code.
    for &i in &lits { let o = ob(i); if o.align == 1 && o.relocs.is_empty() { oaddr[i] = at as u64; at += o.bytes.len(); } }
    let text = a(at, PAGE);
    if text > 120 << 20 { fail(0, "program too large for direct branches"); }
    let mut dat = text;
    let got = dat;
    dat += imp_names.len() * 8;
    let mut zeros = vec![];
    for i in 1..lit { let o = ob(i); if oaddr[i] != 0 { continue; } if o.bytes.len() > 4096 && o.relocs.is_empty() && o.bytes.iter().all(|b| *b == 0) { zeros.push(i); continue; } dat = a(dat, o.align.max(8) as usize); oaddr[i] = dat as u64; dat += o.bytes.len(); }
    // Values of associated consts, evaluated for instances.
    for &i in &lits { let o = ob(i); if oaddr[i] == 0 && (o.align != 1 || !o.relocs.is_empty()) { dat = a(dat, o.align.max(8) as usize); oaddr[i] = dat as u64; dat += o.bytes.len(); } }
    let dend = a(dat, PAGE);
    let mut vend = dend;
    for &i in &zeros { vend = a(vend, 16); oaddr[i] = vend as u64; vend += ob(i).bytes.len(); }
    let vend = a(vend, PAGE);
    // Linkedit: chained fixups.
    let npages = (dend - text) / PAGE;
    let mut names = vec![0u8];
    let noff: Vec<u32> = imp_names.iter().map(|n| { let o = names.len() as u32; names.push(b'_'); names.extend(n.as_bytes()); names.push(0); o }).collect();
    let mut fx = W(vec![]);
    let segsz = 22 + 2 * npages;
    let imp_off = a(56 + segsz, 4);
    for v in [0, 32, imp_off as u32, (imp_off + 4 * noff.len()) as u32, noff.len() as u32, 1, 0, 0, 4, 0, 0, 24, 0, 0] { fx.u32(v); }
    debug_assert_eq!(fx.0.len(), 56);
    let mut slots: Vec<(usize, u64)> = (0..imp_names.len()).map(|i| (got + i * 8, 1 << 63 | i as u64)).collect();
    for i in 0..nobj { if oaddr[i] == 0 { continue; } for &(o, t, add) in &ob(i).relocs { slots.push((oaddr[i] as usize + o as usize, oaddr[t as usize] + add as u64)); } }
    slots.sort_unstable();
    let mut starts = vec![0xffffu16; npages];
    for i in 0..slots.len() { let p = (slots[i].0 - text) / PAGE; if starts[p] == 0xffff { starts[p] = (slots[i].0 % PAGE) as u16; } if i + 1 < slots.len() && (slots[i + 1].0 - text) / PAGE == p { slots[i].1 |= ((slots[i + 1].0 - slots[i].0) as u64 / 4) << 51; } }
    fx.u32(segsz as u32); fx.0.extend((PAGE as u16).to_le_bytes()); fx.0.extend(6u16.to_le_bytes()); fx.u64(text as u64); fx.u32(0); fx.0.extend((npages as u16).to_le_bytes());
    if npages > 0xffff { fail(0, "data segment too large"); }
    for s in &starts { fx.0.extend(s.to_le_bytes()); }
    fx.0.resize(imp_off, 0);
    for o in &noff { fx.u32(1 | o << 9); }
    fx.0.extend(&names);
    let le = dend;
    let sig = a(le + fx.0.len(), 16);
    let nslots = sig.div_ceil(PAGE);
    const ID: &[u8] = b"mini\0";
    let hoff = 20 + 88 + ID.len();
    let total = sig + hoff + nslots * 32;
    // Code that is already contiguous and in order (one worker) stays where it was generated: the image is
    // built around it, in the room `Code` keeps in front of its buffer and after it.
    let c0 = &cgs[batches[0].worker as usize].code;
    let inplace = batches[0].start == 0 && total <= c0.bytes() && batches.windows(2).all(|w| w[1].worker == w[0].worker && w[1].start == w[0].end);
    let img = Img(if inplace { c0.clear_tail(); unsafe { (c0.p as *mut u8).sub(HDR) } } else { reserve(total) });
    let put = |off: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(off), b.len()) };
    // Header.
    let mut h = W(vec![]);
    for v in [0xFEEDFACF, 0x0100000C, 0, 2, 11, 0, 0x00200085, 0] { h.u32(v); }
    let mainb = fnpos[*g.main as usize];
    let main = bases[mainb.0 as usize] + (mainb.1 - batches[mainb.0 as usize].start) as usize * 4;
    h.seg("__PAGEZERO", 0, BASE, 0, 0, 0, 0);
    h.seg("__TEXT", BASE, text as u64, 0, text as u64, 5, 2);
    h.sect("__text", "__TEXT", BASE + HDR as u64, (cstart - HDR) as u64, HDR as u32, 2, 0x80000400);
    h.sect("__const", "__TEXT", BASE + cstart as u64, (at - cstart) as u64, cstart as u32, 0, 0);
    h.seg("__DATA", BASE + text as u64, (vend - text) as u64, text as u64, (dend - text) as u64, 3, 1);
    h.sect("__data", "__DATA", BASE + text as u64, (dat - text) as u64, text as u32, 3, 0);
    h.seg("__LINKEDIT", BASE + vend as u64, a(total - le, PAGE) as u64, le as u64, (total - le) as u64, 1, 0);
    for v in [0x80000034, 16, le as u32, fx.0.len() as u32] { h.u32(v); }
    h.u32(0xE); h.u32(32); h.u32(12); h.0.extend(b"/usr/lib/dyld\0\0\0\0\0\0\0");
    h.u32(0x80000028); h.u32(24); h.u64(main as u64); h.u64(0);
    for v in [0xC, 56, 24, 2, 0x10000, 0x10000] { h.u32(v); } h.0.extend(b"/usr/lib/libSystem.B.dylib\0\0\0\0\0\0");
    let uuid_at = h.0.len() + 8;
    h.u32(0x1B); h.u32(24); h.u64(0); h.u64(0);
    for v in [0x32, 24, 1, 11 << 16, 11 << 16, 0] { h.u32(v); }
    for v in [0x1D, 16, sig as u32, (total - sig) as u32] { h.u32(v); }
    let cmds = h.0.len() as u32 - 32;
    h.0[20..24].copy_from_slice(&cmds.to_le_bytes());
    assert!(h.0.len() <= HDR);
    put(0, &h.0);
    // Stubs and panic routine.
    let adr = |pc: usize, t: u64, r: u32| { let d = (t as i64 >> 12) - (pc as i64 >> 12); 0x90000000 | r | (d as u32 & 3) << 29 | ((d >> 2) as u32 & 0x7ffff) << 5 };
    for i in 0..imp_names.len() { let pc = stubs + i * 12; let t = (got + i * 8) as u64; for (j, w) in [adr(pc, t, 16), 0xf9400210 | ((t as u32 & 4095) / 8) << 10, 0xd61f0200].iter().enumerate() { put(pc + j * 4, &w.to_le_bytes()); } }
    let d = (stubs + exit * 12) as i64 - (panic + 4) as i64;
    put(panic, &0x52800ca0u32.to_le_bytes()); put(panic + 4, &(0x94000000 | (d / 4) as u32 & 0x3ffffff).to_le_bytes());
    for i in 0..nobj { if oaddr[i] != 0 && oaddr[i] < dend as u64 { put(oaddr[i] as usize, &ob(i).bytes); } }
    for (p, v) in &slots { put(*p, &v.to_le_bytes()); }
    put(le, &fx.0);
    // Code: copy and relocate per batch.
    let next = AtomicUsize::new(0);
    par(threads, |_| loop {
        let i = next.fetch_add(1, Relaxed);
        if i >= batches.len() { break; }
        let b = &batches[i];
        let c = &cgs[b.worker as usize];
        let n = (b.end - b.start) as usize;
        let o = unsafe { let o = { let r = &img; r.0 }.add(bases[i]) as *mut u32; if !inplace { std::ptr::copy_nonoverlapping(c.code.p.add(b.start as usize), o, n); } o };
        for r in &c.relocs[b.r0 as usize..b.r1 as usize] {
            let w = (r.at - b.start) as usize;
            let pc = bases[i] + w * 4;
            unsafe {
                let p = o.add(w);
                match r.target >> 30 {
                    0 if r.target & RINST != 0 => { let t = bases[ipos[(r.target & !RINST) as usize] as usize]; *p |= ((t as i64 - pc as i64) / 4) as u32 & 0x3ffffff; }
                    0 => { let f = r.target as usize; let fi = &g.fns[f]; let t = if fi.body == 0 { stubs + fi.import as usize * 12 } else { let q = fnpos[f]; bases[q.0 as usize] + (q.1 - batches[q.0 as usize].start) as usize * 4 }; *p |= ((t as i64 - pc as i64) / 4) as u32 & 0x3ffffff; }
                    3 => { let t = code(r.target & 0x3fff_ffff) as u64; *p |= adr(pc, t, 0); *p.add(1) |= (t as u32 & 4095) << 10; }
                    1 => { let t = oaddr[(r.target & 0x3fff_ffff) as usize]; *p |= adr(pc, t, 0); *p.add(1) |= (t as u32 & 4095) << 10; }
                    _ => *p |= ((panic as i64 - pc as i64) / 4) as u32 & 0x3ffffff,
                }
            }
        }
    });
    // Signature. The UUID is derived from the page hashes, then page 0 is hashed again.
    let mut s = Vec::with_capacity(hoff);
    let be = |s: &mut Vec<u8>, v: u32| s.extend(v.to_be_bytes());
    let cd = (total - sig - 20) as u32;
    for v in [0xFADE0CC0, (total - sig) as u32, 1, 0, 20, 0xFADE0C02, cd, 0x20400, 0x20002, 88 + ID.len() as u32, 88, 0, nslots as u32, sig as u32, 0x2002000E, 0, 0, 0, 0, 0, 0, 0, 0, 0, text as u32, 0, 1] { be(&mut s, v); }
    debug_assert_eq!(s.len(), 108);
    s.extend(ID);
    put(sig, &s);
    let hash = |i: usize| unsafe {
        let base = { let r = &img; r.0 };
        let page = |j: usize| std::slice::from_raw_parts(base.add(j * PAGE), PAGE.min(sig - j * PAGE));
        let out = base.add(sig + hoff + i * 32);
        if i + 1 < nslots && page(i + 1).len() == PAGE && i % 2 == 0 { let h = crate::sha::sha256_lanes([page(i), page(i + 1)]); std::ptr::copy_nonoverlapping(h.as_ptr() as *const u8, out, 64); true } else { let h = crate::sha::sha256_lanes([page(i)]); std::ptr::copy_nonoverlapping(h[0].as_ptr(), out, 32); false }
    };
    let next = AtomicUsize::new(0);
    let th = if nslots < 16 { 1 } else { threads };
    par(th, |_| loop { let i = next.fetch_add(2, Relaxed); if i >= nslots { break; } if !hash(i) && i + 1 < nslots { hash(i + 1); } });
    unsafe {
        let hs = std::slice::from_raw_parts(img.0.add(sig + hoff), nslots * 32);
        let u = crate::sha::sha256_lanes([hs])[0];
        put(uuid_at, &u[..16]);
        let h = crate::sha::sha256_lanes([std::slice::from_raw_parts(img.0, PAGE)]);
        put(sig + hoff, &h[0]);
    }
    (img.0, total)
}
/// Lists object `o`, made while bodies were compiled, and all it points to.
fn reach(g: &G, o: usize, lit: usize, seen: &mut [bool], lits: &mut Vec<usize>) {
    if o < lit || seen[o] { return; }
    seen[o] = true; lits.push(o);
    for r in unsafe { &(*g.objs[o]).relocs } { reach(g, r.1 as usize, lit, seen, lits); }
}
/// Objects backing `static`s must stay writable/addressable in data.
fn g_static(g: &G, i: usize) -> bool { g.consts.len() > 0 && i >= *g.nstr0 as usize && i < *g.nstr1 as usize }

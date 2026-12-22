//! arm64 code generation: one forward pass over the IR that selects, allocates and encodes at once.
//!
//! Locals get a register for their whole life (linear scan over ranges gathered while the IR was
//! built) or live in the frame. Temporaries live in scratch registers and never cross a label or a
//! call: the builder already turned those that would into locals. So register state at every label
//! is empty and there is nothing to merge.
use crate::{glob::*, ir::*};

/// Growable raw code buffer in reserved memory.
pub struct Code { pub p: *mut u32, pub n: usize, cap: usize, hi: usize } // hi: words before this may be nonzero
unsafe impl Send for Code {}
unsafe impl Sync for Code {}
impl Code {
    /// Room for the header in front lets the linker build the image around the code (see `macho::link`).
    /// `sure`: bytes of code to expect at least.
    pub fn new(cap: usize, sure: usize) -> Self { Code { p: unsafe { crate::util::reserve_sure(crate::macho::HDR + cap * 4, sure).add(crate::macho::HDR) } as *mut u32, n: 0, cap, hi: 0 } }
    pub fn bytes(&self) -> usize { self.cap * 4 }
    /// Erases what abandoned attempts left after the end.
    pub fn clear_tail(&self) { if self.hi > self.n { unsafe { std::ptr::write_bytes(self.p.add(self.n), 0, self.hi - self.n) } } }
    #[inline(always)]
    fn w(&mut self, x: u32) { unsafe { *self.p.add(self.n) = x; } self.n += 1; }
    #[inline(always)]
    fn at(&mut self, i: usize) -> &mut u32 { debug_assert!(i < self.n); unsafe { &mut *self.p.add(i) } }
}
#[derive(Clone, Copy)]
pub struct Reloc { pub at: u32, pub target: u32 } // target: kind in the top 2 bits
pub const RFN: u32 = 0; // bl to function, or to instance with RINST
pub const ROBJ: u32 = 1 << 30; // adrp+add of object
pub const RPANIC: u32 = 2 << 30; // bl/b to the panic routine
pub const RADDR: u32 = 3 << 30; // adrp+add of a function or instance

const ZR: u32 = 31;
const SP: u32 = 31;
const FP: u32 = 29;
const X8: u32 = 8; // address scratch; also the sret register at calls
const A: u32 = 16; // operand scratch
const B: u32 = 17;
const TEMPS: u32 = 0b1111 << 9; // x9-x12
const CALLER_LOCALS: u32 = 0b111 << 13; // x13-x15
const CALLEE: u32 = 0x3ff << 19; // x19-x28

#[derive(Clone, Copy, PartialEq)]
enum Lk { Dead, Reg, Slot, Addr } // Addr: base register `r` (31 = frame) + off, not yet computed
#[derive(Clone, Copy)]
struct Loc { k: Lk, own: bool, r: u8, off: i32 }
const DEADL: Loc = Loc { k: Lk::Dead, own: false, r: 0, off: 0 };

#[derive(Default)]
pub struct Stats { pub insts: usize, pub words: usize, pub spills: usize, pub locals: usize, pub reglocals: usize }

pub struct Cg {
    pub code: Code,
    pub relocs: Vec<Reloc>,
    home: Vec<i32>, // per local: register, or !frame offset; i32::MAX if unused
    kinds: Vec<u8>,
    loc: Vec<Loc>,
    free: u32,
    owner: [u32; 32],
    labpos: Vec<u32>,
    fix: Vec<(u32, u32)>, // (branch word, label)
    cold: Vec<u32>,
    keys: Vec<(u32, u32)>,
    rets: Vec<u32>,
    frame: u32,
    spill_base: u32,
    spill_cap: u32,
    nspill: u32,
    slots_free: Vec<u32>,
    lazy: u32, // registers used as the base of a lazy address that does not own them
    saved: u32,
    overflow: bool,
    uses: Vec<u8>, // uses left of each temporary
    live_lazy: Vec<u32>,
    pub stats: Stats,
    fl: Vec<(Ref, i32, u8)>, // flattened arguments of a generic call: operand, or address + offset with a load kind
    icache: Vec<(u32, u32, u32)>, // direct-mapped (fn, args tuple) -> instance + 1
    pub depth: u32, // instantiation depth of the function being compiled
}

// ---- encodings
#[inline]
fn rrr(op: u32, d: u32, n: u32, m: u32) -> u32 { op | d | n << 5 | m << 16 }
#[inline]
fn sf(k: u8) -> u32 { if k & 3 == 3 { 1 << 31 } else { 0 } }
const EQ: u32 = 0; const NE: u32 = 1; const HS: u32 = 2; const LO: u32 = 3; const VS: u32 = 6; const HI: u32 = 8; const LS: u32 = 9; const GE: u32 = 10; const LT: u32 = 11; const GT: u32 = 12; const LE: u32 = 13;
/// N:immr:imms for a logical immediate, if encodable.
fn logimm(v: u64, is64: bool) -> Option<u32> {
    let v = if is64 { v } else { let x = v & 0xffff_ffff; x | x << 32 };
    if v == 0 || v == !0 { return None; }
    let mut size = 64;
    while size > 2 { let h = size / 2; let m = (1u64 << h) - 1; if v & m != v >> h & m { break; } size = h; }
    let mask = if size == 64 { !0 } else { (1u64 << size) - 1 };
    let e = v & mask;
    let ones = e.count_ones();
    let rot = if e & 1 == 0 { e.trailing_zeros() } else { let lead = (!(e | !mask)).leading_zeros() - (64 - size); size - lead };
    let un = if rot == 0 { e } else { (e >> rot | e << (size - rot)) & mask };
    if un != if ones == 64 { !0 } else { (1u64 << ones) - 1 } { return None; }
    let immr = (size - rot) % size;
    let imms = (!(size * 2 - 1) & 0x3f) | (ones - 1);
    Some((((size == 64) as u32) << 12 | immr << 6 | imms) << 10)
}

impl Cg {
    pub fn new(cap: usize, sure: usize) -> Self {
        Cg { code: Code::new(cap, sure), relocs: vec![], home: vec![], kinds: vec![], loc: vec![], free: 0, owner: [0; 32], labpos: vec![], fix: vec![], cold: vec![], keys: vec![], rets: vec![], frame: 0, spill_base: 0, spill_cap: 0, nspill: 0, slots_free: vec![], lazy: 0, saved: 0, overflow: false, uses: vec![], live_lazy: vec![], stats: Stats::default(), fl: vec![], icache: vec![(0, 0, 0); 1024], depth: 0 }
    }
    #[inline(always)]
    fn w(&mut self, x: u32) { self.code.w(x) }
    fn movi(&mut self, r: u32, v: i64) {
        let u = v as u64;
        if u < 0x10000 { return self.w(0xd2800000 | r | (u as u32) << 5); }
        if !u < 0x10000 { return self.w(0x92800000 | r | (!u as u32) << 5); }
        if u >> 32 == 0 && !(u as u32) < 0x10000 { return self.w(0x12800000 | r | !(u as u32) << 5); }
        if let Some(e) = logimm(u, true) { return self.w(0xb2000000 | r | ZR << 5 | e); }
        let neg = (0..4).filter(|i| u >> (16 * i) & 0xffff == 0xffff).count() > (0..4).filter(|i| u >> (16 * i) & 0xffff == 0).count();
        let skip = if neg { 0xffff } else { 0 };
        let mut first = true;
        for i in 0..4u32 { let h = (u >> (16 * i)) as u32 & 0xffff; if h == skip { continue; }
            if first { first = false; if neg { self.w(0x92800000 | r | (h ^ 0xffff) << 5 | i << 21); } else { self.w(0xd2800000 | r | h << 5 | i << 21); } } else { self.w(0xf2800000 | r | h << 5 | i << 21); } }
    }
    #[inline]
    fn mov(&mut self, d: u32, s: u32) { if d != s { self.w(0xaa0003e0 | d | s << 16); } }
    /// d = n + imm (n may be SP).
    fn addi(&mut self, d: u32, n: u32, v: i64) {
        let (op, a) = if v < 0 { (0xd1000000, v.unsigned_abs()) } else { (0x91000000u32, v as u64) };
        if a == 0 { if n != SP { return self.mov(d, n); } return self.w(op | d | n << 5); }
        if a < 4096 { return self.w(op | d | n << 5 | (a as u32) << 10); }
        if a < 1 << 24 { self.w(op | 1 << 22 | d | n << 5 | (a as u32 >> 12) << 10); if a & 4095 != 0 { self.w(op | d | d << 5 | (a as u32 & 4095) << 10); } return; }
        let t = if n == X8 { B } else { X8 };
        self.movi(t, v);
        self.w(0x8b206000 | d | n << 5 | t << 16); // add d, n, t, uxtx
    }
    /// Load/store of kind `k` at [n + off].
    fn mem(&mut self, store: bool, k: u8, r: u32, n: u32, off: i32) {
        let lg = (k & 3) as u32;
        // opc: store 00, load 01, sign-extending load to w 11 (8/16 bit)
        let opc = if store { 0 } else if k & 4 != 0 && lg < 2 { 3 } else { 1 };
        let base = lg << 30 | 0x38000000 | opc << 22;
        if off >= 0 && off & ((1 << lg) - 1) == 0 && off >> lg < 4096 { return self.w(base | 1 << 24 | r | n << 5 | (off as u32 >> lg) << 10); }
        if (-256..256).contains(&off) { return self.w(base | r | n << 5 | (off as u32 & 511) << 12); }
        self.addi(X8, n, off as i64);
        self.w(base | 1 << 24 | r | X8 << 5);
    }

    // ---- operand access
    fn alloc(&mut self, id: u32) -> u32 {
        if self.free & TEMPS != 0 { let r = (self.free & TEMPS).trailing_zeros(); self.free &= !(1 << r); self.owner[r as usize] = id; return r; }
        // Evict the oldest temporary.
        let mut best = (u32::MAX, 0);
        for r in 9..13 { if self.owner[r] != u32::MAX && self.owner[r] < best.0 { best = (self.owner[r], r as u32); } }
        let (t, r) = best;
        let l = self.loc[t as usize];
        if l.k == Lk::Addr { self.addi(r, l.r as u32, l.off as i64); }
        let s = self.slot();
        self.mem(true, KPTR, r, SP, s);
        self.stats.spills += 1;
        self.loc[t as usize] = Loc { k: Lk::Slot, own: false, r: 0, off: s };
        self.owner[r as usize] = id;
        r
    }
    fn slot(&mut self) -> i32 { let n = self.slots_free.pop().unwrap_or_else(|| { self.nspill += 1; self.nspill - 1 }); if n >= self.spill_cap { self.overflow = true; } (self.spill_base + n * 8) as i32 }
    #[inline]
    fn release(&mut self, r: u32) { if (1u32 << r) & (TEMPS | 0xff) != 0 { self.free |= 1 << r; } }
    /// Consumes one use of temporary `t`.
    #[inline]
    fn done(&mut self, t: usize) {
        let u = &mut self.uses[t];
        if *u == 255 { return; }
        *u -= 1;
        if *u == 0 {
            let l = self.loc[t];
            match l.k { Lk::Reg | Lk::Addr => if l.own { self.release(l.r as u32) }, Lk::Slot => self.slots_free.push((l.off as u32 - self.spill_base) / 8), _ => {} }
            self.loc[t].k = Lk::Dead;
        }
    }
    /// Register holding operand `r`; memory operands and constants go to scratch `s`.
    fn reg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        match rk(r) {
            TMP => {
                let t = ri(r);
                if b.insts[t].x & CROSS != 0 { let l = cross(b, t); return self.lreg(l, s); }
                let l = self.loc[t];
                let out = match l.k { Lk::Reg => l.r as u32, Lk::Slot => { self.mem(false, KPTR, s, SP, l.off); s } Lk::Addr => { self.addi(s, l.r as u32, l.off as i64); s } Lk::Dead => ZR };
                self.done(t);
                out
            }
            LOC => self.lreg(ri(r), s),
            IMM | BIG => { let v = b.cval(r).unwrap(); if v == 0 { ZR } else { self.movi(s, v); s } }
            ADDR => { let o = !self.home[ri(r)]; self.addi(s, SP, o as i64); s }
            _ => { self.objaddr(s, ri(r) as u32); s }
        }
    }
    #[inline]
    fn lreg(&mut self, l: usize, s: u32) -> u32 { let h = self.home[l]; if h >= 0 { if h == i32::MAX { return ZR; } h as u32 } else { self.mem(false, self.kinds[l], s, SP, !h); s } }
    fn objaddr(&mut self, r: u32, o: u32) { self.relocs.push(Reloc { at: self.code.n as u32, target: ROBJ | o }); self.w(0x90000000 | r); self.w(0x91000000 | r | r << 5); }
    /// Base register and offset for a pointer operand, consuming it.
    fn base(&mut self, b: &Ir, r: Ref, s: u32) -> (u32, i32) {
        match rk(r) {
            ADDR => (SP, !self.home[ri(r)]),
            TMP if b.insts[ri(r)].x & CROSS == 0 && self.loc[ri(r)].k == Lk::Addr => { let l = self.loc[ri(r)]; self.done(ri(r)); (l.r as u32, l.off) }
            _ => { let x = self.reg(b, r, s); (if x == ZR { self.movi(s, 0); s } else { x }, 0) }
        }
    }
    /// Picks the register for the result of instruction `i`.
    #[inline]
    fn dst(&mut self, b: &Ir, i: usize) -> u32 {
        let x = b.insts[i].x;
        if x & CROSS != 0 { let h = self.home[cross(b, i)]; if h >= 0 && h != i32::MAX { self.clob(i, h as u32); return h as u32; } return A; }
        let h = x & HINT;
        if h >= HLOC { let r = self.home[(h - HLOC) as usize]; if r >= 0 && r != i32::MAX { self.clob(i, r as u32); self.loc[i] = Loc { k: Lk::Reg, own: false, r: r as u8, off: 0 }; return r as u32; } }
        else if h != 0 { let r = (h - HARG) as u32; if self.free & 1 << r != 0 { self.free &= !(1 << r); self.owner[r as usize] = i as u32; self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 }; return r; } }
        let r = self.alloc(i as u32);
        self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
        r
    }
    /// Completes a result: stores values whose home is in the frame.
    #[inline]
    fn fin(&mut self, b: &Ir, i: usize, r: u32) { if b.insts[i].x & CROSS != 0 { let l = cross(b, i); let h = self.home[l]; if h < 0 { self.mem(true, KPTR, r, SP, !h); } } }
    fn trap_if(&mut self, cc: u32) { self.cold.push(self.code.n as u32); self.w(0x54000000 | cc); }
    fn cmp(&mut self, b: &Ir, k: u8, x: Ref, y: Ref) {
        let n = self.reg(b, x, A);
        if let Some(v) = b.cval(y) { if (0..4096).contains(&v) { return self.w(0x7100001f | sf(k) | n << 5 | (v as u32) << 10); } if (-4095..0).contains(&v) { return self.w(0x3100001f | sf(k) | n << 5 | ((-v) as u32) << 10); } }
        let m = self.reg(b, y, B);
        self.w(rrr(0x6b00001f | sf(k), 0, n, m));
    }
    fn cc(op_: u8, k: u8) -> u32 { let s = k & 4 != 0; match op_ { op::EQ => EQ, op::NE => NE, op::LT => if s { LT } else { LO }, op::GT => if s { GT } else { HI }, op::LE => if s { LE } else { LS }, _ => if s { GE } else { HS } } }
    /// Re-normalises a w-register value to kind `k` (8/16 bit).
    fn ext(&mut self, d: u32, n: u32, k: u8) { let bits = (8 << (k & 3)) - 1; self.w(if k & 4 != 0 { 0x13000000 } else { 0x53000000 } | d | n << 5 | bits << 10); }

    fn label(b: &Ir, mut l: u32) -> u32 { while b.labels[l as usize].alias != 0 { l = b.labels[l as usize].alias; } l }
    fn branch(&mut self, b: &Ir, l: u32, word: u32) { let l = Self::label(b, l); self.fix.push((self.code.n as u32, l)); self.w(word); }

    // ---- function
    pub fn func(&mut self, g: &G, b: &Ir, is_main: bool) -> (u32, u32) {
        debug_assert!(b.params.iter().all(|p| *p != PARAMT));
        let (n0, r0) = (self.code.n, self.relocs.len());
        assert!(n0 + b.insts.len() * 24 + 4096 < self.code.cap, "code buffer full");
        let mut cap = 0;
        loop {
            self.overflow = false;
            self.spill_cap = cap;
            self.go(g, b, is_main);
            if !self.overflow { break; }
            cap = self.nspill + 8;
            self.code.hi = self.code.hi.max(self.code.n); self.code.n = n0; self.relocs.truncate(r0);
        }
        self.stats.insts += b.insts.len(); self.stats.words += self.code.n - n0;
        (n0 as u32, self.code.n as u32)
    }
    fn homes(&mut self, g: &G, b: &Ir) -> u32 {
        let leaf = b.ncalls == 0;
        let n = b.locals.len();
        let quiet = leaf && b.ndrops != 0; // its only calls were drops, which turned out to do nothing
        self.home.clear(); self.home.resize(n, i32::MAX);
        self.kinds.clear(); self.kinds.resize(n, KPTR);
        self.keys.clear();
        let mut mem = b.max_stack_args * 8;
        let mut pair = false;
        for i in 0..n {
            let l = b.locals[i];
            if l.end == 0 && l.weight == 0 && !pair { continue; }
            let lay = if l.ty == NONE { Layout { size: 8, align: 8, kind: KPTR } } else { g.layout(res(g, b.ltres, l.ty)) };
            if lay.kind != 0 { self.kinds[i] = lay.kind; }
            if l.flags & MEM != 0 || pair {
                let (mut sz, mut al) = if lay.kind == 0 { (lay.size, lay.align as u32) } else { (8, 8) };
                if l.flags & DFLAG != 0 { if !g.needs_drop(res(g, b.ltres, l.ty)) { continue; } (sz, al) = (1, 1); }
                mem = (mem + al - 1) & !(al - 1);
                self.home[i] = !(mem as i32); mem += sz;
                pair = l.flags & PAIR != 0;
                continue;
            }
            self.keys.push((l.start, i as u32));
        }
        mem = (mem + 7) & !7;
        // Extend ranges over loops, then linear scan with eviction by weight.
        if b.unsorted { self.keys.sort_unstable(); }
        let mut avail = if leaf { 0xff | CALLER_LOCALS } else { CALLER_LOCALS };
        let mut act: [(u32, u32); 32] = [(0, 0); 32]; // (end, local + 1) per register
        self.saved = 0;
        for (i, &p) in b.params.iter().enumerate() {
            if leaf && i < 8 { avail &= !(1 << i); if p >> 30 == PM_REG && self.home[p as usize] == i32::MAX && b.locals[p as usize].end != 0 { self.home[p as usize] = i as i32; } }
        }
        if leaf && b.sret != NOREF { avail &= !(1 << 8); }
        for ki in 0..self.keys.len() {
            let (start, i) = self.keys[ki];
            if self.home[i as usize] != i32::MAX { continue; }
            let mut l = b.locals[i as usize];
            let lp = b.loops[l.loopid as usize];
            if lp.end > l.end { l.end = lp.end; l.call_e = lp.calls; }
            let crosses = l.call_s != l.call_e && !quiet;
            let mut got = 32;
            if !crosses { let mut m = avail; while m != 0 { let r = m.trailing_zeros(); if act[r as usize].0 <= start { got = r; break; } m &= m - 1; } }
            if got == 32 { let mut m = CALLEE; while m != 0 { let r = m.trailing_zeros(); if act[r as usize].0 <= start { got = r; break; } m &= m - 1; } }
            if got == 32 {
                // All taken: the lightest value goes to the frame.
                let mut w = l.weight; let mut v = 32;
                for r in 19..29usize { let o = act[r].1; let ow = b.locals[o as usize - 1].weight; if ow < w { w = ow; v = r; } }
                if v != 32 { let o = act[v].1 as usize - 1; self.home[o] = !(mem as i32); got = v as u32; } else { self.home[i as usize] = !(mem as i32); }
                mem += 8;
                if v == 32 { continue; }
            }
            self.home[i as usize] = got as i32;
            act[got as usize] = (l.end + 1, i + 1);
            if got >= 19 { self.saved |= 1 << got; }
            self.stats.reglocals += 1;
        }
        self.stats.locals += self.keys.len();
        mem
    }
    fn go(&mut self, g: &G, b: &Ir, is_main: bool) {
        self.uses.clear(); self.uses.extend(b.insts.iter().map(|i| i.uses));
        let mem = self.homes(g, b);
        self.spill_base = mem; self.nspill = 0; self.slots_free.clear();
        self.frame = (mem + self.spill_cap * 8 + 15) & !15;
        self.free = TEMPS | if b.ncalls != 0 { 0xff } else { 0 };
        self.owner = [u32::MAX; 32];
        self.lazy = 0;
        self.fix.clear(); self.cold.clear(); self.rets.clear();
        self.labpos.clear(); self.labpos.resize(b.labels.len(), u32::MAX);
        if self.loc.len() < b.insts.len() { self.loc.resize(b.insts.len() * 2, DEADL); }
        let leaf = b.ncalls == 0;
        // Prologue.
        let ns = self.saved.count_ones();
        let framed = !leaf || ns != 0;
        let save = if framed { 16 + ((ns + 1) & !1) * 8 } else { 0 };
        if framed {
            self.w(0xa9800000 | FP | 30 << 10 | SP << 5 | ((save as i32 / -8) as u32 & 127) << 15); // stp x29,x30,[sp,#-save]!
            self.w(0x910003fd);
            self.saves(0x29000000);
        }
        if self.frame != 0 { self.sp(0xd1000000); }
        self.params(g, b, leaf, save);
        if b.ndrops != 0 { self.flags(b); }
        // Body.
        let n = b.insts.len();
        let n_ = n;
        let mut i = 0;
        let mut returns = false;
        while i < n {
            let ins = b.insts[i];
            match ins.op {
                op::LABEL => { self.lazy = 0; let l = Self::label(b, ins.a); self.labpos[l as usize] = self.code.n as u32; }
                op::JMP => { if !(i + 1 < n && b.insts[i + 1].op == op::LABEL && Self::label(b, b.insts[i + 1].a) == Self::label(b, ins.a)) { self.branch(b, ins.a, 0x14000000); } i = self.skip(b, i); continue; }
                op::TRAP => { self.cold.push(self.code.n as u32); self.w(0x14000000); i = self.skip(b, i); continue; }
                op::RETG => {
                    let t = res(g, b.ltres, ins.ty);
                    let l = g.layout(t);
                    let (n, o) = self.base(b, ins.a, A);
                    if mods(t) != 0 && g.is_fat(t) { self.mem(false, KPTR, 0, n, o); self.mem(false, KPTR, 1, n, o + 8); }
                    else if l.kind != 0 { self.mem(false, l.kind, 0, n, o); }
                    else if !g.is_unit(t) { let d = self.reg(b, ins.b, B); self.copy(d, 0, n, o, l.size); }
                    returns = true;
                    i = self.skip(b, i);
                    if i < n_ { self.rets.push(self.code.n as u32); self.w(0x14000000); }
                    continue;
                }
                op::SIZEOF => if ins.uses != 0 { let d = self.dst(b, i); self.movi(d, g.layout(res(g, b.ltres, ins.ty)).size as i64); self.fin(b, i, d); },
                op::ACONST | op::ACADDR => if ins.uses != 0 {
                    let v = crate::ceval::inst(g, ins.a, res(g, b.ltres, ins.b));
                    let d = self.dst(b, i);
                    if ins.op == op::ACONST { self.movi(d, g.kinsts[v as usize].val); } else { let o = crate::ceval::obj(g, v); self.objaddr(d, o); }
                    self.fin(b, i, d);
                },
                op::FNADDR => if ins.uses != 0 {
                    let target = RADDR | g.code_of(res(g, b.ltres, ins.b), self.depth + 1);
                    let d = self.dst(b, i);
                    self.relocs.push(Reloc { at: self.code.n as u32, target });
                    self.w(0x90000000 | d); self.w(0x91000000 | d | d << 5);
                    self.fin(b, i, d);
                },
                op::RET => {
                    if ins.a != NOREF { if ins.b != NOREF { let y = self.reg(b, ins.b, B); let x = self.reg(b, ins.a, A); if y == 0 { self.mov(B, 0); self.mov(0, x); self.mov(1, B); } else if x == 1 { self.mov(A, 1); self.mov(1, y); self.mov(0, A); } else { self.mov(1, y); self.mov(0, x); } } else { let x = self.reg(b, ins.a, 0); self.mov(0, x); } }
                    returns = true;
                    if is_main { self.movi(0, 0); }
                    i = self.skip(b, i);
                    if i < n { self.rets.push(self.code.n as u32); self.w(0x14000000); }
                    continue;
                }
                op::CALL | op::CALLG => { self.call(g, b, i); }
                op::RET2 => if ins.uses != 0 { let r = self.dst(b, i); self.mov(r, 1); self.fin(b, i, r); },
                op::BRT | op::BRF => {
                    let t = ins.op == op::BRT;
                    if rk(ins.a) == TMP && b.insts[ri(ins.a)].x == FUSED {
                        let c = b.insts[ri(ins.a)];
                        let k = self.k(g, b, c.ty);
                        // Zero tests need no flags.
                        if b.cval(c.b) == Some(0) && c.op <= op::NE { let r = self.reg(b, c.a, A); self.branch(b, ins.b, 0x34000000 | sf(k) | (((c.op == op::NE) == t) as u32) << 24 | r); }
                        else { self.cmp(b, k, c.a, c.b); let cc = Self::cc(c.op, k) ^ !t as u32; self.branch(b, ins.b, 0x54000000 | cc); }
                    } else { let r = self.reg(b, ins.a, A); self.branch(b, ins.b, 0x34000000 | (t as u32) << 24 | r); }
                }
                op::SET => {
                    let l = ins.a as usize;
                    let h = self.home[l];
                    if h == i32::MAX { if rk(ins.b) == TMP { self.reg(b, ins.b, A); } }
                    else if h < 0 { let r = self.reg(b, ins.b, A); self.mem(true, self.kinds[l], r, SP, !h); }
                    else {
                        let h = h as u32;
                        self.clob(i, h);
                        match b.cval(ins.b) { Some(v) => self.movi(h, v), _ => { let r = self.reg(b, ins.b, h); self.mov(h, r); } }
                    }
                }
                op::STORE => {
                    let k = self.k(g, b, ins.ty);
                    let v = self.reg(b, ins.b, A);
                    let (n, off) = self.base(b, ins.a, B);
                    self.mem(true, k, v, n, off + ins.x as i32);
                }
                op::COPY => { let x = [b.extra[ins.a as usize], b.extra[ins.a as usize + 1], b.extra[ins.a as usize + 2], b.extra[ins.a as usize + 3]]; let l = g.layout(res(g, b.ltres, ins.ty)); let (s, so) = self.base(b, x[2], B); let (d, d0) = self.base(b, x[0], A); self.copy(d, d0 + x[1] as i32, s, so + x[3] as i32, l.size); }
                op::FILL => self.fill(g, b, i),
                op::NOP | op::INITP | op::MOVEP | op::VARP => {}
                op::DROP => self.drop_value(g, b, i),
                op::DSET => self.set_flags(b, ins),
                op::CHKIDX | op::CHKLE => { self.cmp(b, 15, ins.a, ins.b); self.trap_if(if ins.op == op::CHKIDX { HS } else { HI }); }
                _ => {
                    // Pure or trapping value producers.
                    if ins.uses == 0 && matches!(ins.op, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::CAST | op::WMUL..=op::GE | op::AND..=op::OR | op::NOT | op::WNEG) { self.drop_ops(b, i); }
                    else if ins.x != FUSED { self.value(g, b, i); }
                }
            }
            i += 1;
        }
        // Epilogue.
        let end = self.code.n;
        for j in 0..self.rets.len() { let at = self.rets[j] as usize; *self.code.at(at) |= (end - at) as u32; }
        if returns {
            if self.frame != 0 { self.sp(0x91000000); }
            if framed { self.saves(0x29400000); self.w(0xa8c00000 | FP | 30 << 10 | SP << 5 | (save / 8) << 15); }
            self.w(0xd65f03c0);
        }
        // Cold traps: one `bl` per site, so the return address identifies it.
        let trap = |s: &mut Self| { let at = s.code.n as u32; s.relocs.push(Reloc { at, target: RPANIC }); s.w(0x94000000); at };
        for j in 0..self.cold.len() { let at = self.cold[j] as usize; let t = trap(self); self.patch(at, t); }
        let mut miss = u32::MAX;
        for j in 0..self.fix.len() {
            let (at, l) = self.fix[j];
            let mut t = self.labpos[l as usize];
            if t == u32::MAX { if miss == u32::MAX { miss = trap(self); } t = miss; }
            self.patch(at as usize, t);
        }
    }
    fn patch(&mut self, at: usize, t: u32) {
        let d = t as i32 - at as i32;
        let w = self.code.at(at);
        if *w >> 26 == 5 { *w |= d as u32 & 0x3ff_ffff; } else { if !(-(1 << 18)..1 << 18).contains(&d) { fail(0, "function too large"); } *w |= (d as u32 & 0x7_ffff) << 5; }
    }
    /// Skips unreachable instructions after a jump; returns the next index to process.
    fn skip(&mut self, b: &Ir, i: usize) -> usize { self.free |= TEMPS; self.lazy = 0; let mut j = i + 1; while j < b.insts.len() && b.insts[j].op != op::LABEL { j += 1; } j }
    fn sp(&mut self, op: u32) { if self.frame < 4096 { self.w(op | SP | SP << 5 | self.frame << 10); } else { let f = (self.frame + 4095) >> 12; if f >= 4096 { fail(0, "stack frame too large"); } self.w(op | 1 << 22 | SP | SP << 5 | f << 10); } }
    fn saves(&mut self, op: u32) {
        let mut m = self.saved; let mut off = 2;
        while m != 0 { let a = m.trailing_zeros(); m &= m - 1; if m == 0 { self.w(if op == 0x29000000 { 0xf9000000 } else { 0xf9400000 } | a | FP << 5 | off << 10); } else { let c = m.trailing_zeros(); m &= m - 1; self.w(op | 1 << 31 | a | c << 10 | FP << 5 | off << 15); } off += 2; }
    }
    /// Incoming register `r` of a parameter whose class was unknown in the generic body: spill to its local.
    fn param_mem(&mut self, g: &G, b: &Ir, p: u32, r: u32) {
        let l = (p & 0x3fff_ffff) as usize;
        let h = self.home[l];
        if h == i32::MAX { return; }
        match p >> 30 {
            PM_LO => { let k = if g.is_fat(res(g, b.ltres, b.locals[l].ty)) { KPTR } else { g.layout(res(g, b.ltres, b.locals[l].ty)).kind }; self.mem(true, k, r, SP, !h); }
            PM_HI => self.mem(true, KPTR, r, SP, !h + 8),
            _ => { let n = g.layout(res(g, b.ltres, b.locals[l].ty)).size; if r == B { self.mov(A, B); self.copy(SP, !h, A, 0, n); } else { self.copy(SP, !h, r, 0, n); } }
        }
    }
    fn params(&mut self, g: &G, b: &Ir, leaf: bool, save: u32) {
        let f = if self.frame < 4096 { self.frame } else { (self.frame + 4095) & !4095 };
        if b.sret != NOREF { let h = self.home[ri(b.sret)]; if h < 0 { self.mem(true, KPTR, 8, SP, !h); } else if h != i32::MAX { self.mov(h as u32, 8); } }
        // Register parameters first: homes never alias another incoming argument register.
        for (i, &p) in b.params.iter().enumerate().take(8) { if p >> 30 != 0 { self.param_mem(g, b, p, i as u32); continue; } let h = self.home[p as usize]; if h < 0 { self.mem(true, self.kinds[p as usize], i as u32, SP, !h); } else if h != i32::MAX { self.mov(h as u32, i as u32); } }
        for (i, &p) in b.params.iter().enumerate().skip(8) { let off = (f + save) as i32 + (i as i32 - 8) * 8; if p >> 30 != 0 { self.mem(false, KPTR, B, SP, off); self.param_mem(g, b, p, B); continue; } let h = self.home[p as usize]; if h == i32::MAX { continue; } let r = if h < 0 { A } else { h as u32 }; self.mem(false, KPTR, r, SP, off); if h < 0 { self.mem(true, self.kinds[p as usize], r, SP, !h); } }
        let _ = leaf;
    }
    #[inline]
    fn k(&self, g: &G, b: &Ir, t: Ty) -> u8 { if mods(t) != 0 { return KPTR; } if t & LOCAL != 0 { return g.layout(b.ltres[(t & (LOCAL - 1)) as usize]).kind; } Layout::unpack(g.lay.read(t)).kind }
    /// The instruction's operands are not needed after all.
    fn drop_ops(&mut self, b: &Ir, i: usize) { let ins = b.insts[i]; self.drop1(b, ins.a); if matches!(ins.op, op::ELEM | op::WMUL..=op::GE | op::AND..=op::OR) { self.drop1(b, ins.b); } }
    fn drop1(&mut self, b: &Ir, r: Ref) { if rk(r) == TMP && b.insts[ri(r)].x & CROSS == 0 && self.uses[ri(r)] > 0 { self.done(ri(r)); } }
    #[inline]
    fn clob(&mut self, i: usize, h: u32) { if self.lazy >> h & 1 != 0 { self.unlazy(i, h); } }
    /// Local register `h` is about to change: compute addresses that still refer to it.
    #[cold]
    fn unlazy(&mut self, upto: usize, h: u32) {
        for t in 0..upto { let l = self.loc[t]; if l.k == Lk::Addr && !l.own && l.r as u32 == h && self.live_lazy.contains(&(t as u32)) { let r = self.alloc(t as u32); self.addi(r, h, l.off as i64); self.loc[t] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 }; } }
        self.live_lazy.clear();
        self.lazy &= !(1 << h);
    }

    fn value(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let (x, y) = (ins.a, ins.b);
        match ins.op {
            op::LOAD => { let k = self.k(g, b, ins.ty); let (n, off) = self.base(b, x, A); let d = self.dst(b, i); self.mem(false, k, d, n, off + y as i32); self.fin(b, i, d); return; }
            op::PADD | op::FIELD => {
                let off = if ins.op == op::PADD { y as i32 } else { g.field_off(res(g, b.ltres, ins.ty), y) as i32 };
                return self.address(b, i, x, off);
            }
            op::ELEM => {
                let sz = g.layout(res(g, b.ltres, ins.ty)).size;
                if let Some(c) = b.cval(y) { let o = c.wrapping_mul(sz as i64); if (0..1 << 30).contains(&o) { return self.address(b, i, x, o as i32); } }
                let idx = self.reg(b, y, B);
                let (n, off) = self.base(b, x, A);
                // d = n + idx * size; the constant offset stays lazy.
                let (n, off) = if n == SP { (SP, off) } else { (n, off) };
                let d = self.dst(b, i);
                if sz == 0 { self.addi(d, n, 0); }
                else if sz.is_power_of_two() && sz.trailing_zeros() <= 4 { self.w(0x8b206000 | d | n << 5 | idx << 16 | sz.trailing_zeros() << 10); }
                else if sz.is_power_of_two() { self.w(0xd3400000 | X8 | idx << 5 | ((64 - sz.trailing_zeros()) & 63) << 16 | (63 - sz.trailing_zeros()) << 10); self.w(0x8b206000 | d | n << 5 | X8 << 16); }
                else { let t = if n == A || idx == A { X8 } else { A }; self.movi(t, sz as i64); if n == SP { self.w(0x9b007c00 | X8 | idx << 5 | t << 16); self.w(0x8b206000 | d | SP << 5 | X8 << 16); } else { self.w(0x9b000000 | d | idx << 5 | t << 16 | n << 10); } }
                if off != 0 { if b.insts[i].x & CROSS != 0 || !self.loc[i].own { self.addi(d, d, off as i64); } else { self.loc[i] = Loc { k: Lk::Addr, own: true, r: d as u8, off }; } }
                self.fin(b, i, d);
                return;
            }
            op::CAST => {
                let (from, to) = (self.k(g, b, y), self.k(g, b, ins.ty));
                let n = self.reg(b, x, A);
                let d = self.dst(b, i);
                let (sf_, st) = (from & 3, to & 3);
                if st < sf_ || st == sf_ && st < 2 { if st == 2 { self.w(0x2a0003e0 | d | n << 16); } else { self.ext(d, n, to); } }
                else if st == 3 { if from & 4 != 0 { self.w(0x93407c00 | d | n << 5); } else { self.mov(d, n); } }
                // Widening within w registers: signed sources are already sign-extended to 32 bits.
                else if st == 1 && from & 4 != 0 && to & 4 == 0 { self.ext(d, n, to); }
                else { self.w(0x2a0003e0 | d | n << 16); }
                self.fin(b, i, d);
                return;
            }
            _ => {}
        }
        let k = self.k(g, b, ins.ty);
        let s = sf(k);
        let small = k & 3 < 2;
        let sg = k & 4 != 0;
        match ins.op {
            op::EQ..=op::GE => { self.cmp(b, k, x, y); let d = self.dst(b, i); self.w(0x1a9f07e0 | d | (Self::cc(ins.op, k) ^ 1) << 12); self.fin(b, i, d); }
            op::ADD | op::SUB | op::WADD | op::WSUB | op::NEG => {
                let chk = matches!(ins.op, op::ADD | op::SUB | op::NEG);
                let mut sub = matches!(ins.op, op::SUB | op::WSUB | op::NEG);
                let (mut x, mut y) = if ins.op == op::NEG { (mk(IMM, 0), x) } else { (x, y) };
                if !sub && b.cval(x).is_some() { std::mem::swap(&mut x, &mut y); }
                let isub = sub;
                let n = self.reg(b, x, A);
                let fl = if chk && !small { 1 << 29 } else { 0 };
                let word = match b.cval(y) {
                    // Immediates keep carry semantics only when not negated.
                    Some(v) if n != ZR && (0..4096).contains(&v) => 0x11000000 | n << 5 | (v as u32) << 10 | (sub as u32) << 30,
                    Some(v) if n != ZR && (-4095..0).contains(&v) && (sg || !chk) => { sub = !sub; 0x11000000 | n << 5 | ((-v) as u32) << 10 | (sub as u32) << 30 }
                    _ => { let m = self.reg(b, y, B); 0x0b000000 | n << 5 | m << 16 | (sub as u32) << 30 }
                };
                let d = self.dst(b, i);
                if small {
                    if !chk { self.w(word | d); self.ext(d, d, k); } else {
                        // cmp r, r.ext
                        self.w(word | X8);
                        self.w(0x6b20001f | X8 << 5 | X8 << 16 | ((k & 3) as u32 | if sg { 4 } else { 0 }) << 13);
                        self.trap_if(NE); self.mov(d, X8);
                    }
                } else { self.w(word | d | s | fl); if chk { self.trap_if(if sg { VS } else if isub { LO } else { HS }); } }
                self.fin(b, i, d);
            }
            op::MUL | op::WMUL => {
                let n = self.reg(b, x, A); let m = self.reg(b, y, B); let d = self.dst(b, i);
                if ins.op == op::WMUL { self.w(rrr(0x1b007c00 | s, d, n, m)); if small { self.ext(d, d, k); } }
                else if small { self.w(rrr(0x1b007c00, X8, n, m)); self.w(0x6b20001f | X8 << 5 | X8 << 16 | ((k & 3) as u32 | if sg { 4 } else { 0 }) << 13); self.trap_if(NE); self.mov(d, X8); }
                else if k & 3 == 2 { self.w(rrr(if sg { 0x9b207c00 } else { 0x9ba07c00 }, X8, n, m)); self.w(0xeb20001f | X8 << 5 | X8 << 16 | (if sg { 6 } else { 2 }) << 13); self.trap_if(NE); self.w(0x2a0003e0 | d | X8 << 16); }
                else { self.w(rrr(if sg { 0x9b407c00 } else { 0x9bc07c00 }, X8, n, m)); self.w(rrr(0x9b007c00, d, n, m)); if sg { self.w(0xeb00001f | X8 << 5 | d << 16 | 2 << 22 | 63 << 10); } else { self.w(0xf100001f | X8 << 5); } self.trap_if(NE); }
                self.fin(b, i, d);
            }
            op::DIV | op::REM => {
                let rem = ins.op == op::REM;
                let cy = b.cval(y);
                if let (Some(v), false) = (cy, sg) { if v > 0 && (v as u64).is_power_of_two() {
                    let n = self.reg(b, x, A); let d = self.dst(b, i); let lg = v.trailing_zeros();
                    if rem { if v == 1 { self.movi(d, 0); } else { let e = logimm(v as u64 - 1, k & 3 == 3).unwrap(); self.w(0x12000000 | s | d | n << 5 | e); } } else if lg == 0 { self.mov(d, n); } else if k & 3 == 3 { self.w(0xd3400000 | d | n << 5 | lg << 16 | 63 << 10); } else { self.w(0x53000000 | d | n << 5 | lg << 16 | 31 << 10); }
                    return self.fin(b, i, d);
                } }
                let n = self.reg(b, x, A); let m = self.reg(b, y, B);
                if cy.is_none() || cy == Some(0) { self.cold.push(self.code.n as u32); self.w(0x34000000 | s | m); }
                if sg && (cy.is_none() || cy == Some(-1)) {
                    // Overflow iff m == -1 and n == MIN: cmn m,#1; ccmp n,#1,#0,eq ; b.vs (n - 1 overflows only for MIN)
                    if small { self.movi(X8, wrap(1 << ((8 << (k & 3)) - 1), k)); self.w(0x3100041f | m << 5); self.w(0x7a400000 | n << 5 | X8 << 16); self.trap_if(EQ); }
                    else { self.w(0x3100041f | s | m << 5); self.w(0x7a400800 | s | n << 5 | 1 << 16); self.trap_if(VS); }
                }
                let d = self.dst(b, i);
                let div = if sg { 0x1ac00c00 } else { 0x1ac00800 } | s;
                if rem { self.w(rrr(div, X8, n, m)); self.w(0x1b008000 | s | d | X8 << 5 | m << 16 | n << 10); } else { self.w(rrr(div, d, n, m)); }
                self.fin(b, i, d);
            }
            op::SHL | op::SHR => {
                let bits = 8u32 << (k & 3);
                let n = self.reg(b, x, A);
                if let Some(v) = b.cval(y) { if (0..bits as i64).contains(&v) {
                    let v = v as u32; let d = self.dst(b, i); let w = if s != 0 { 64 } else { 32 }; let nn = if s != 0 { 1 << 22 } else { 0 };
                    if ins.op == op::SHL { self.w(0x53000000 | s | nn | d | n << 5 | ((w - v) % w) << 16 | (w - 1 - v) << 10); if small { self.ext(d, d, k); } }
                    else { self.w(if sg { 0x13000000 } else { 0x53000000 } | s | nn | d | n << 5 | v << 16 | (w - 1) << 10); }
                    return self.fin(b, i, d);
                } }
                let m = self.reg(b, y, B);
                // Negative amounts are huge when viewed unsigned at the register width of canonical small values.
                self.w(0xf100001f | m << 5 | bits << 10); self.trap_if(HS);
                let d = self.dst(b, i);
                self.w(rrr(if ins.op == op::SHL { 0x1ac02000 } else if sg { 0x1ac02800 } else { 0x1ac02400 } | s, d, n, m));
                if small && ins.op == op::SHL { self.ext(d, d, k); }
                self.fin(b, i, d);
            }
            op::AND | op::OR | op::XOR => {
                let (x, y) = if b.cval(x).is_some() { (y, x) } else { (x, y) };
                let n = self.reg(b, x, A);
                let o = match ins.op { op::AND => 0u32, op::OR => 1, _ => 2 } << 29;
                if let Some(e) = b.cval(y).and_then(|v| logimm(v as u64, s != 0)) { let d = self.dst(b, i); self.w(0x12000000 | o | s | d | n << 5 | e); return self.fin(b, i, d); }
                let m = self.reg(b, y, B); let d = self.dst(b, i);
                self.w(rrr(0x0a000000 | o | s, d, n, m)); self.fin(b, i, d);
            }
            op::NOT if ins.ty & LOCAL != 0 && res(g, b.ltres, ins.ty) == t::BOOL || ins.ty == t::BOOL => { let m = self.reg(b, x, A); let d = self.dst(b, i); self.w(0x52000000 | d | m << 5); self.fin(b, i, d); }
            op::NOT => { let m = self.reg(b, x, A); let d = self.dst(b, i); self.w(0x2a2003e0 | s | d | m << 16); if small && !sg { self.ext(d, d, k); } self.fin(b, i, d); }
            _ => unreachable!("op {}", ins.op),
        }
    }
    /// Result `i` = pointer `x` + `off`, kept lazy when possible.
    fn address(&mut self, b: &Ir, i: usize, x: Ref, off: i32) {
        let ins = b.insts[i];
        let owned = rk(x) == TMP && b.insts[ri(x)].x & CROSS == 0 && self.uses[ri(x)] == 1 && matches!(self.loc[ri(x)].k, Lk::Reg | Lk::Addr) && { let l = self.loc[ri(x)]; l.own && TEMPS >> l.r & 1 != 0 };
        let (n, o) = self.base(b, x, A);
        let hint = ins.x & HINT;
        if ins.x & CROSS == 0 && hint < HLOC {
            if n == SP { self.loc[i] = Loc { k: Lk::Addr, own: false, r: SP as u8, off: o + off }; return; }
            if owned { self.free &= !(1 << n); self.owner[n as usize] = i as u32; self.loc[i] = Loc { k: Lk::Addr, own: true, r: n as u8, off: o + off }; return; }
            if rk(x) == LOC && n != A { self.loc[i] = Loc { k: Lk::Addr, own: false, r: n as u8, off: o + off }; if self.lazy == 0 { self.live_lazy.clear(); } self.lazy |= 1 << n; self.live_lazy.push(i as u32); return; }
        }
        let d = self.dst(b, i);
        self.addi(d, n, (o + off) as i64);
        self.fin(b, i, d);
    }
    fn call(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let x = ins.b as usize;
        let mut n = (b.extra[x] & !GRET) as usize;
        let sret = b.extra[x + 1];
        let typed = ins.op == op::CALLG;
        let (mut code, mut ptr, mut more) = (NONE, (NOREF, 0), 0);
        let rt = if typed { res(g, b.ltres, ins.ty) } else { 0 };
        if typed {
            self.fl.clear();
            for j in 0..n {
                let (a, t) = (b.extra[x + 2 + j], b.extra[x + 2 + n + j]);
                if t == NONE { self.fl.push((a, 0, 0)); continue; }
                let t = res(g, b.ltres, t);
                if mods(t) != 0 && g.is_fat(t) { self.fl.push((a, 0, KPTR)); self.fl.push((a, 8, KPTR)); } else { let k = g.layout(t).kind; if k != 0 { self.fl.push((a, 0, k)); } else if !g.is_unit(t) { self.fl.push((a, 0, 0)); } }
            }
            if ins.a & GENF != 0 && b.gcalls[(ins.a & !GENF) as usize].0.wrapping_sub(FCALL) <= FPTR - FCALL { (code, ptr, more) = self.call_val(g, b, ins.a); }
            n = self.fl.len();
        }
        // Every live temporary is one of our arguments (others became locals). Vacate argument
        // registers held by the wrong argument.
        for j in 0..n.min(8) {
            let r = self.owner[j];
            if self.free >> j & 1 == 0 && r != u32::MAX {
                let ok = !typed && b.extra[x + 2 + j] == r && self.loc[r as usize].k == Lk::Reg && self.loc[r as usize].r as usize == j;
                if !ok { let l = self.loc[r as usize]; let d = self.alloc(r); if l.k == Lk::Addr { self.addi(d, l.r as u32, l.off as i64); } else { self.mov(d, j as u32); } self.loc[r as usize] = Loc { k: Lk::Reg, own: true, r: d as u8, off: 0 }; self.free |= 1 << j; }
            }
        }
        for j in 8..n { let (a, o, k) = if typed { self.fl[j] } else { (b.extra[x + 2 + j], 0, 0) }; let r = if k != 0 { let (n, off) = self.base(b, a, A); self.mem(false, k, A, n, off + o); A } else { self.reg(b, a, A) }; self.mem(true, KPTR, r, SP, (j as i32 - 8) * 8); }
        for j in 0..n.min(8) {
            let (a, o, k) = if typed { self.fl[j] } else { (b.extra[x + 2 + j], 0, 0) };
            let d = j as u32;
            if k != 0 { let (n, off) = self.base(b, a, d); self.mem(false, k, d, n, off + o); }
            else if rk(a) == TMP && b.insts[ri(a)].x & CROSS == 0 && self.loc[ri(a)].k == Lk::Addr { let (n, off) = self.base(b, a, d); self.addi(d, n, off as i64); }
            else if let Some(v) = b.cval(a) { self.movi(d, v); }
            else { let r = self.reg(b, a, d); self.mov(d, r); }
            self.free &= !(1 << j); // hold it until the call
            self.owner[j] = u32::MAX;
        }
        for _ in 0..more { self.mem(false, KPTR, 0, 0, 0); }
        // A fn pointer: found last, so that it needs no register of its own while the arguments are placed.
        if ptr.0 != NOREF { if ptr.1 == 0 { let r = self.reg(b, ptr.0, B); self.mov(B, r); } else { let (n, off) = self.base(b, ptr.0, B); self.mem(false, KPTR, B, n, off); for _ in 1..ptr.1 { self.mem(false, KPTR, B, B, 0); } } }
        if sret != NOREF { let (n, off) = self.base(b, sret, X8); self.addi(X8, n, off as i64); }
        let target = if ins.a & GENF == 0 { RFN | g.plain_fn(ins.a) } else if code != NONE { code } else if ptr.0 != NOREF { NONE } else { let (f, s, n) = b.gcalls[(ins.a & !GENF) as usize]; let t = if n == TUPLE { res(g, b.ltres, s) } else { g.intern_tuple(&b.gargs[s as usize..(s + n) as usize]) }; RFN | self.callee(g, f, t) };
        if target == NONE { self.w(0xd63f0000 | B << 5); } else { self.relocs.push(Reloc { at: self.code.n as u32, target }); self.w(0x94000000); }
        self.free |= 0xff;
        if b.extra[x] & GRET != 0 {
            // The result's class was unknown to the body, which expects it in memory.
            let h = !self.home[ri(sret)];
            if mods(rt) != 0 && g.is_fat(rt) { self.mem(true, KPTR, 0, SP, h); self.mem(true, KPTR, 1, SP, h + 8); } else { let k = g.layout(rt).kind; if k != 0 { self.mem(true, k, 0, SP, h); } }
            return;
        }
        if ins.uses != 0 || (i + 1 < b.insts.len() && b.insts[i + 1].op == op::RET2) {
            if ins.x & CROSS != 0 { let h = self.home[cross(b, i)]; if h < 0 { self.mem(true, KPTR, 0, SP, !h); } else if h != i32::MAX { self.mov(h as u32, 0); } }
            else if ins.uses != 0 { self.free &= !1; self.owner[0] = i as u32; self.loc[i] = Loc { k: Lk::Reg, own: true, r: 0, off: 0 }; if i + 1 < b.insts.len() && b.insts[i + 1].op == op::RET2 { self.free &= !2; let r = self.alloc(i as u32); self.mov(r, 0); self.loc[i].r = r as u8; self.free |= 3; } }
        }
    }
    /// Call of a value: replaces the first of the flattened arguments. Returns the code to call or a fn pointer with the
    /// number of loads to get at it, and how many more loads the first argument needs.
    #[inline(never)]
    fn call_val(&mut self, g: &G, b: &Ir, c: u32) -> (u32, (Ref, u32), u32) {
        let (f, s, n) = b.gcalls[(c & !GENF) as usize];
        let mut t = if n == TUPLE { g.tuple_of(res(g, b.ltres, s))[0] } else { b.gargs[s as usize] };
        let a = self.fl[0].0;
        let mut d = 0;
        while mods(t) != 0 { t = g.deref(t).1; d += 1; }
        match g.tys[t as usize] {
            Tk::FnPtr(_) => { self.fl.remove(0); (NONE, (a, d + (f == FCALL) as u32), 0) }
            Tk::Closure(c, args) if g.clos[c as usize].ncaps != 0 => {
                if d != 0 { self.fl[0].2 = KPTR; }
                (self.callee(g, CLOF | c, args), (NOREF, 0), if d > 1 { d - 1 } else { 0 })
            }
            Tk::Closure(c, args) => { self.fl.remove(0); self.drop1(b, a); (self.callee(g, CLOF | c, args), (NOREF, 0), 0) }
            Tk::FnDef(f, args) => { self.fl.remove(0); self.drop1(b, a); (if g.fns[f as usize].np == 0 { g.plain_fn(f) } else { self.callee(g, f, args) }, (NOREF, 0), 0) }
            _ => fail(0, format!("`{}` cannot be called", g.tyname(t))),
        }
    }
    /// Relocation target for generic fn `f` applied to the tuple `t`.
    fn callee(&mut self, g: &G, f: u32, t: Ty) -> u32 {
        let c = (f.wrapping_mul(0x9E37_79B1) ^ t.wrapping_mul(0x85EB_CA77)) as usize >> 13 & 1023;
        let e = self.icache[c];
        if e.2 != 0 && (e.0, e.1) == (f, t) { return e.2 - 1; }
        let r = if f & CLOF != 0 { RINST | g.instance(f, t, self.depth + 1) } else if g.fns[f as usize].of_trait().is_some() { match g.resolve(f, t, self.depth + 1) { Ok(f) => g.plain_fn(f), Err(i) => RINST | i } } else { RINST | g.instance(f, t, self.depth + 1) };
        self.icache[c] = (f, t, r + 1);
        r
    }
    // ---- drop
    /// Drop flags that something may ask for before anything has set them.
    #[inline(never)]
    fn flags(&mut self, b: &Ir) {
        for (i, l) in b.locals.iter().enumerate() { if l.flags & DFLAG != 0 && l.depth != 0 && self.home[i] != i32::MAX { let r = if l.depth == 1 { ZR } else { self.movi(A, 1); A }; self.mem(true, 8, r, SP, !self.home[i]); } }
    }
    #[inline(never)]
    fn set_flags(&mut self, b: &Ir, ins: Inst) {
        let l = if ins.b == 0 { std::slice::from_ref(&ins.a) } else { &b.extra[ins.a as usize..(ins.a + ins.b) as usize] };
        let mut r = ZR;
        for &l in l { let h = self.home[l as usize]; if h != i32::MAX { if ins.x != 0 && r == ZR { self.movi(A, 1); r = A; } self.mem(true, 8, r, SP, !h); } }
    }
    #[inline(never)]
    fn drop_value(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let t = res(g, b.ltres, ins.ty);
        if !g.needs_drop(t) || ins.x & DF_ONCE != 0 && matches!(g.tys[t as usize], Tk::Closure(c, _) if g.clos[c as usize].kind == 1) { return self.drop1(b, ins.a); }
        if ins.x & DF_OPEN != 0 {
            let x = ins.b as usize;
            let st: Vec<(u32, u32)> = b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize].chunks(2).map(|c| (c[0], c[1])).collect();
            if rk(ins.a) == ADDR { return self.open(g, b, &st, 0, t, (None, !self.home[ri(ins.a)])); }
            // The address has to outlast several calls.
            let (n, off) = self.base(b, ins.a, A);
            self.addi(A, n, off as i64);
            let s = self.slot();
            self.mem(true, KPTR, A, SP, s);
            self.open(g, b, &st, 0, t, (Some(s), 0));
            self.slots_free.push((s as u32 - self.spill_base) / 8);
            return;
        }
        let skip = if ins.x & DF_FLAG != 0 { self.if_flag(ins.b) } else { None };
        let (target, o) = g.drop_target(t, self.depth + 1);
        let (n, off) = self.base(b, ins.a, 0);
        self.addi(0, n, off as i64 + o as i64);
        self.bl(target);
        if let Some(at) = skip { let n = self.code.n as u32; self.patch(at, n); }
    }
    fn bl(&mut self, target: u32) { self.relocs.push(Reloc { at: self.code.n as u32, target }); self.w(0x94000000); self.free |= 0xff; }
    /// Skips what follows, up to where the result gets patched to, unless the flag is set.
    fn if_flag(&mut self, l: u32) -> Option<usize> { self.mem(false, 8, A, SP, !self.home[l as usize]); self.w(0x34000000 | A); Some(self.code.n - 1) }
    /// Drops what is left of the value of type `t` whose path is `st[q].0`, at `at`: the address in a slot, or the frame, plus an offset.
    fn open(&mut self, g: &G, b: &Ir, st: &[(u32, u32)], q: usize, t: Ty, at: (Option<i32>, i32)) {
        let (path, own) = st[q];
        if !g.needs_drop(t) { return; }
        if !st[q + 1..].iter().any(|x| b.paths[x.0 as usize].par == path) {
            if own == ST_DEAD { return; }
            let skip = if own != ST_LIVE { self.if_flag(own) } else { None };
            let (target, o) = g.drop_target(t, self.depth + 1);
            let n = self.at(at, 0);
            self.addi(0, n, at.1 as i64 + o as i64);
            self.bl(target);
            if let Some(at) = skip { let n = self.code.n as u32; self.patch(at, n); }
            return;
        }
        let l = g.drop_fields(t);
        for f in l.chunk_by(|x, y| x.0 == y.0) {
            let kid = |i: u32| (q + 1..st.len()).find(|&k| { let p = b.paths[st[k].0 as usize]; p.par == path && p.fld == i });
            if own == ST_DEAD && f.iter().all(|x| kid(x.1).is_none()) { continue; }
            let mut skip = None;
            if f[0].0 != NONE {
                let k = g.adt(t).unwrap().tag;
                let n = self.at(at, A);
                self.mem(false, k, A, n, at.1);
                self.movi(B, g.variants[f[0].0 as usize].disc);
                self.w(rrr(0x6b00001f | sf(k), 0, A, B));
                skip = Some(self.code.n); self.w(0x54000000 | NE);
            }
            for &(_, i, ty) in f {
                let at = (at.0, at.1 + g.field_off(t, i) as i32);
                match kid(i) { Some(k) => self.open(g, b, st, k, ty, at), None => self.open(g, b, &[(NONE, own)], 0, ty, at) }
            }
            if let Some(at) = skip { let n = self.code.n as u32; self.patch(at, n); }
        }
    }
    fn at(&mut self, at: (Option<i32>, i32), r: u32) -> u32 { match at.0 { None => SP, Some(s) => { self.mem(false, KPTR, r, SP, s); r } } }
    /// The code that drops a value of type `t`: its own `drop`, then its fields.
    pub fn glue(&mut self, g: &G, t: Ty) {
        self.w(0xa9be7bfd); self.w(0x910003fd); self.w(0xa90153f3); // stp x29,x30,[sp,#-32]!; mov x29,sp; stp x19,x20,[sp,#16]
        let end = |s: &mut Self| { s.w(0xa94153f3); s.w(0xa8c27bfd); };
        self.mov(19, 0);
        if let Tk::Array(e, n) = g.tys[t as usize] {
            let (target, o) = g.drop_target(e, self.depth + 1);
            self.movi(20, n as i64);
            let top = self.code.n as u32;
            self.addi(0, 19, o as i64);
            self.bl(target);
            self.addi(19, 19, g.layout(e).size as i64);
            self.w(0xf1000400 | 20 | 20 << 5);
            self.w(0x54000000 | NE); let at = self.code.n - 1; self.patch(at, top);
            end(self); self.w(0xd65f03c0);
            return;
        }
        if let Some(a) = g.adt(t).filter(|a| a.drop != 0) { let f = g.own_drop(a, t, self.depth + 1); self.bl(f); }
        let l = g.drop_fields(t);
        let fields = |s: &mut Self, f: &[(u32, u32, Ty)]| for (i, x) in f.iter().enumerate() {
            let (target, o) = g.drop_target(x.2, s.depth + 1);
            s.addi(0, 19, g.field_off(t, x.1) as i64 + o as i64);
            if i + 1 < f.len() { s.bl(target); } else { end(s); s.bl(target); *s.code.at(s.code.n - 1) = 0x14000000; }
        };
        if l.is_empty() || l[0].0 != NONE {
            if !l.is_empty() { let k = g.adt(t).unwrap().tag; self.mem(false, k, 20, 19, 0); }
            for f in l.chunk_by(|x, y| x.0 == y.0) {
                let k = g.adt(t).unwrap().tag;
                self.movi(B, g.variants[f[0].0 as usize].disc);
                self.w(rrr(0x6b00001f | sf(k), 0, 20, B));
                self.w(0x54000000 | NE); let at = self.code.n - 1;
                fields(self, f);
                let n = self.code.n as u32; self.patch(at, n);
            }
            end(self); self.w(0xd65f03c0);
        } else { fields(self, &l); }
    }
    /// The code of `clone` for a type that does not define it itself: the bits, then what the fields do.
    pub fn clone_glue(&mut self, g: &G, t: Ty) {
        if g.flat(t) {
            let l = g.layout(t);
            if g.is_fat(t) { self.mem(false, KPTR, 1, 0, 8); self.mem(false, KPTR, 0, 0, 0); } else if l.kind != 0 { self.mem(false, l.kind, 0, 0, 0); } else if !g.is_unit(t) { self.mov(A, 8); self.copy(A, 0, 0, 0, l.size); }
            self.w(0xd65f03c0);
            return;
        }
        self.w(0xa9bd7bfd); self.w(0x910003fd); self.w(0xa90153f3); self.w(0xf90013f5); // stp x29,x30,[sp,#-48]!; mov x29,sp; stp x19,x20,[sp,#16]; str x21,[sp,#32]
        self.mov(19, 0); self.mov(20, 8);
        let one = |s: &mut Self, t: Ty, o: i64| {
            let args = g.intern_tuple(&[t]);
            let target = s.callee(g, FCLONE, args);
            s.addi(0, 19, o); s.addi(8, 20, o);
            s.bl(target);
            let k = g.layout(t).kind;
            if k != 0 { s.addi(1, 20, o); s.mem(true, k, 0, 1, 0); }
        };
        if let Tk::Array(e, n) = g.tys[t as usize] {
            self.movi(21, n as i64);
            let top = self.code.n as u32;
            one(self, e, 0);
            for r in [19, 20] { self.addi(r, r, g.layout(e).size as i64); }
            self.w(0xf1000400 | 21 | 21 << 5);
            self.w(0x54000000 | NE); let at = self.code.n - 1; self.patch(at, top);
        } else {
            self.copy(20, 0, 19, 0, g.layout(t).size);
            for f in g.clone_fields(t).chunk_by(|x, y| x.0 == y.0) {
                let mut skip = None;
                if f[0].0 != NONE {
                    let k = g.adt(t).unwrap().tag;
                    self.mem(false, k, A, 19, 0);
                    self.movi(B, g.variants[f[0].0 as usize].disc);
                    self.w(rrr(0x6b00001f | sf(k), 0, A, B));
                    skip = Some(self.code.n); self.w(0x54000000 | NE);
                }
                for x in f { one(self, x.2, g.field_off(t, x.1) as i64); }
                if let Some(at) = skip { let n = self.code.n as u32; self.patch(at, n); }
            }
        }
        self.w(0xf94013f5); self.w(0xa94153f3); self.w(0xa8c37bfd); self.w(0xd65f03c0);
    }
    fn copy(&mut self, d: u32, mut doff: i32, s: u32, mut soff: i32, size: u32) {
        let mut n = size;
        let (mut d, mut s) = (d, s);
        if n > 128 {
            // Loop over 32-byte blocks with post-indexed q pairs.
            self.addi(X8, s, soff as i64); self.addi(A, d, doff as i64);
            self.movi(B, (n / 32) as i64);
            self.w(0xacc10400 | X8 << 5); // ldp q0,q1,[x8],#32
            self.w(0xac810400 | A << 5);
            self.w(0xf1000400 | B | B << 5);
            self.w(0x54000001 | (-3i32 as u32 & 0x7ffff) << 5);
            n %= 32; d = A; s = X8; doff = 0; soff = 0;
        }
        let far = |o: i32| !(0..=1008 - 128).contains(&o) || o & 15 != 0;
        if n >= 32 && (far(doff) || far(soff)) && s != X8 { if far(soff) { self.addi(X8, s, soff as i64); s = X8; soff = 0; } if far(doff) { let t = if s == A || s == B { if s == A { B } else { A } } else { B }; self.addi(t, d, doff as i64); d = t; doff = 0; } }
        while n >= 32 { self.w(0xad400400 | s << 5 | (soff as u32 / 16) << 15); self.w(0xad000400 | d << 5 | (doff as u32 / 16) << 15); n -= 32; soff += 32; doff += 32; }
        while n > 0 {
            let lg = if n >= 16 { 4 } else { 31 - n.leading_zeros() };
            for (st, r, o) in [(0u32, s, soff), (1, d, doff)] {
                // SIMD register transfers: size:111101:opc
                let (sz, opc) = if lg == 4 { (0, 2 | (st ^ 1)) } else { (lg, st ^ 1) };
                let base = sz << 30 | 0x3c000000 | opc << 22;
                if o >= 0 && o & ((1 << lg) - 1) == 0 && o >> lg < 4096 { self.w(base | 1 << 24 | r << 5 | (o as u32 >> lg) << 10); }
                else if (-256..256).contains(&o) { self.w(base | r << 5 | (o as u32 & 511) << 12); }
                else { let t = if r != X8 && s != X8 { X8 } else if r != B && s != B && d != B { B } else { A }; self.movi(t, o as i64); self.w(base | 0x206800 | r << 5 | t << 16); }
            }
            n -= 1 << lg; soff += 1 << lg; doff += 1 << lg;
        }
    }
    fn fill(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let e = ins.a as usize;
        let (dp, doff, val, cnt) = (b.extra[e], b.extra[e + 1], b.extra[e + 2], b.extra[e + 3]);
        let l = g.layout(res(g, b.ltres, ins.ty));
        if l.size == 0 || cnt == 0 { self.drop1(b, dp); self.drop1(b, val); return; }
        if l.kind != 0 && ins.x == 0 {
            let lg = (l.kind & 3) as u32;
            let bytes = cnt as u64 * l.size as u64;
            // Splat into q0, then store in the widest units; the tail uses a single overlapping store.
            if b.cval(val) == Some(0) { self.w(0x6f00e400); } else { let v = self.reg(b, val, A); self.w(0x4e000c00 | v << 5 | 1 << (16 + lg)); }
            let (n, off) = self.base(b, dp, B);
            if bytes < 16 { let mut o = 0; let mut left = bytes as u32; while left > 0 { let g = (31 - left.leading_zeros()).min(3); self.addi(X8, n, (off + doff as i32) as i64 + o); self.w(g << 30 | 0x3d000000 | X8 << 5); left -= 1 << g; o += 1 << g; } return; }
            self.addi(X8, n, (off + doff as i32) as i64);
            let blocks = bytes / 32;
            if blocks > 4 { self.movi(B, blocks as i64); self.w(0xac810000 | X8 << 5); self.w(0xf1000400 | B | B << 5); self.w(0x54000001 | (-2i32 as u32 & 0x7ffff) << 5); } else { for _ in 0..blocks { self.w(0xac810000 | X8 << 5); } }
            let left = (bytes % 32) as u32;
            if left >= 16 { self.w(0x3d800000 | X8 << 5); if left > 16 { self.w(0x3c800000 | X8 << 5 | ((left as i32 - 16) as u32 & 511) << 12); } }
            else if left > 0 { self.w(0x3c800000 | X8 << 5 | ((left as i32 - 16) as u32 & 511) << 12); }
            return;
        }
        // Aggregate element: copy it `cnt` times. Loop state lives in stack-free temporaries.
        let (s, so) = self.base(b, val, A);
        let src = self.alloc(u32::MAX); self.addi(src, s, so as i64);
        let (n, off) = self.base(b, dp, B);
        let dst = self.alloc(u32::MAX); self.addi(dst, n, (off + doff as i32) as i64);
        let c = self.alloc(u32::MAX); self.movi(c, cnt as i64);
        let top = self.code.n as i32;
        self.copy(dst, 0, src, 0, l.size);
        self.addi(dst, dst, l.size as i64);
        self.w(0xf1000400 | c | c << 5);
        let d = top - self.code.n as i32;
        self.w(0x54000001 | (d as u32 & 0x7ffff) << 5);
        self.release(src); self.release(dst); self.release(c);
    }
}
#[inline]
fn cross(b: &Ir, i: usize) -> usize { let h = b.insts[i].x & HINT; if h != HINT { h as usize } else { b.bigcross.iter().find(|c| c.0 == i as u32).unwrap().1 as usize } }

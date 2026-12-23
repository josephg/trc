//! What a panic needs to get up the stack: how the frame of each fn looks, and what there is to do in it. Design: docs/design/unwind.md.
//! Code generation makes a list per thread (`Unw`); from those that are in the program the linker makes what the unwinder of the system reads.
use crate::{cg::Gen, glob::*, link::Batch};

/// Of the code from `at` on: its frame, see `Emit::word`, or `NONE` if it is never in the middle of the stack when something panics;
/// where its rows begin in `Unw::rows`, or `NONE`, and what they refer to in `Unw::rel`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Fr { pub at: u32, pub word: u32, pub rows: u32, pub rel: u32 }
/// The first byte of the rows of a fn.
pub mod kind {
    /// Drops what the rows say | catches: a varint has the distance of its landing pad from its beginning | rows, then the program ends | the same, for a drop on the way.
    pub const ROWS: u8 = 0; pub const TRY: u8 = 1; pub const ABORT: u8 = 2; pub const DROP: u8 = 3;
}

/// Where a value is: from a register, or from the stack pointer if that is `NONE`, the first offset on; then through a pointer there for each further one.
#[derive(Clone, PartialEq)]
pub struct Seat { pub r: u32, pub off: Vec<i32> }
impl Seat { pub fn at(&self, o: i32) -> Seat { let mut p = self.clone(); *p.off.last_mut().unwrap() += o; p } pub fn to(&self, o: i32) -> Seat { let mut p = self.clone(); p.off.push(o); p } }
#[derive(Clone, PartialEq)]
pub enum Do {
    /// Calls this for the value.
    Drop(u32),
    /// The same for elements this many bytes apart, of which that place in a register says how many there are with the first one, where it came out | how many are not yet made from there on, of so many.
    Rest(Seat, u32, u32), Made(Seat, u32, u32, u32),
    /// Copies so many bytes there; none: the state of a coroutine at `at` becomes 2, `PANICKED`.
    Store(Seat, u32),
}
pub type Only = Vec<(Seat, u8, i64, u32, bool)>;
/// What one step of a panic does in a frame: `what`, if the flag (an offset from the stack pointer) is set and what is at each place, of a kind, is one of so many values from one on, or none of them.
#[derive(Clone, PartialEq)]
pub struct Act { pub what: Do, pub at: Seat, pub flag: Option<i32>, pub only: Only, pub up: u32 }
fn var(o: &mut Vec<u8>, mut v: u64) { while v >= 128 { o.push(v as u8 | 128); v >>= 7; } o.push(v as u8); }
fn sig(o: &mut Vec<u8>, v: i64) { var(o, (v << 1 ^ v >> 63) as u64); }
fn spot(o: &mut Vec<u8>, p: &Seat) { o.push(p.r.wrapping_add(1) as u8); o.push(p.off.len() as u8); for x in &p.off { sig(o, *x as i64); } }
/// `rel`: at this byte of `rows` belongs the distance to what `Reloc::target` means.
#[derive(Default)]
pub struct Unw { pub frs: Vec<Fr>, pub rows: Vec<u8>, pub rel: Vec<(u32, u32)> }
impl Unw {
    /// From an image.
    pub fn lent(r: &crate::pre::Raw) -> Unw { use crate::pre::{lent, list}; Unw { frs: lent(list(r.unw[0])), rows: lent(r.unw[1]), rel: lent(list(r.unw[2])) } }
    #[inline]
    pub fn note(&mut self, at: u32, word: u32) { if word != NONE { self.frs.push(Fr { at, word, rows: NONE, rel: self.rel.len() as u32 }); } }
    /// What is due in the code that `note` has got last, which begins at `at`: from each offset on that step, or `NONE`. Gives if there is anything.
    pub fn due(&mut self, k: u8, at: u32, rows: &[(u32, u32)], steps: &[Act]) -> bool {
        let Some(f) = self.frs.last_mut() else { return false };
        if k == kind::ROWS && rows.iter().all(|r| r.1 == NONE) { return false; }
        f.rows = self.rows.len() as u32;
        self.rows.push(k);
        // Only steps that somebody needs, each behind the one it goes on with.
        let (mut b, mut pos, mut rel): (Vec<u8>, _, Vec<(usize, u32)>) = (vec![], vec![NONE; steps.len()], vec![]);
        for r in rows {
            let mut l = vec![]; let mut i = r.1;
            while i != NONE && pos[i as usize] == NONE { l.push(i); i = steps[i as usize].up; }
            for i in l.into_iter().rev() {
                let s = &steps[i as usize];
                pos[i as usize] = b.len() as u32;
                let up = if s.up == NONE { 0 } else { pos[s.up as usize] as u64 + 1 };
                b.push(match s.what { Do::Drop(_) => 0, Do::Rest(..) => 1, Do::Made(..) => 2, Do::Store(..) => 3 } | (s.flag.is_some() as u8) << 2 | (s.only.len() as u8) << 3);
                // First whether it is to be done: else what is there may be no pointer.
                var(&mut b, up);
                if let Some(f) = s.flag { var(&mut b, f as u64); }
                for (p, k, v, n, not) in &s.only { spot(&mut b, p); b.push(*k & 3 | (*not as u8) << 7); sig(&mut b, *v); var(&mut b, *n as u64); }
                spot(&mut b, &s.at);
                match &s.what { Do::Drop(_) => {} Do::Rest(r, z, _) => { spot(&mut b, r); var(&mut b, *z as u64); } Do::Made(r, z, n, _) => { spot(&mut b, r); var(&mut b, *z as u64); var(&mut b, *n as u64); } Do::Store(to, z) => { spot(&mut b, to); var(&mut b, *z as u64); } }
                if let Do::Drop(t) | Do::Rest(_, _, t) | Do::Made(_, _, _, t) = s.what { rel.push((b.len(), t)); b.extend([0; 4]); }
            }
        }
        let mut l: Vec<(u32, u32)> = vec![];
        for r in rows { let n = if r.1 == NONE { NONE } else { pos[r.1 as usize] }; if l.last().map_or(NONE, |x| x.1) != n { l.push((r.0 - at, n)); } }
        var(&mut self.rows, l.len() as u64);
        let mut old = 0;
        for (a, n) in l { var(&mut self.rows, (a - old) as u64); old = a; var(&mut self.rows, n.wrapping_add(1) as u64); }
        let o = self.rows.len();
        self.rel.extend(rel.into_iter().map(|(p, t)| ((o + p) as u32, t)));
        self.rows.extend(b);
        true
    }
    /// What the rows of a batch refer to.
    pub fn refs(&self, b: &Batch) -> impl Iterator<Item = u32> + '_ { self.rel[self.rel_at(b.u0 as usize)..self.rel_at(b.u1 as usize)].iter().map(|r| r.1) }
    fn rel_at(&self, f: usize) -> usize { self.frs.get(f).map_or(self.rel.len(), |f| f.rel as usize) }
    /// The same for the code from `from` to `to`.
    pub fn refs_in(&self, from: u32, to: u32) -> impl Iterator<Item = u32> + '_ {
        let f = |at: u32| self.rel_at(self.frs.partition_point(|f| f.at < at));
        self.rel[f(from)..f(to).max(f(from))].iter().map(|r| r.1)
    }
    pub fn word_of(&self, at: u32) -> u32 { self.frs.binary_search_by_key(&at, |f| f.at).map_or(NONE, |i| self.frs[i].word) }
    /// Those of a batch.
    pub fn of(&self, b: &Batch) -> &[Fr] { &self.frs[b.u0 as usize..b.u1 as usize] }
    /// Is there anything to do in a frame of this batch?
    pub fn any(&self, b: &Batch) -> bool { !self.rows.is_empty() && self.of(b).iter().any(|f| f.rows != NONE) }
}

/// What the unwinder reads: `__unwind_info` of Mach-O, `.eh_frame` of ELF. Addresses are offsets from the start of the image.
pub struct Tables { /** First address, `Emit::word` and offset of the rows or 0; without neighbours that say the same. */ l: Vec<(u32, u32, u32)>, rows: Vec<u8>, /** Per entry of `rows` to fill in: its place, the target. */ rel: Vec<(usize, u32)>, /** Per batch its first entry in `l`, until `place`. */ first: Vec<u32>, end: u32 }
const LSDA: u32 = 0x4000_0000; const PERS: u32 = 1 << 28;
const PAGE: usize = 1021;
impl Tables {
    /// The addresses count from the start of each batch: `place` is to follow.
    pub fn new<C: Gen>(cgs: &[C], batches: &[Batch]) -> Tables {
        let mut c = Tables { l: vec![], rows: vec![], rel: vec![], first: Vec::with_capacity(batches.len()), end: 0 };
        for b in batches {
            c.first.push(c.l.len() as u32);
            let u = cgs[b.worker as usize].unw();
            let l = u.of(b);
            for f in l {
                let next = |x: Option<&Fr>, n: usize| x.map_or(n, |x| x.rel as usize);
                let at = f.at - b.start;
                if f.rows == NONE { c.push(at, f.word, 0); continue; }
                let k = (f as *const Fr as usize - u.frs.as_ptr() as usize) / std::mem::size_of::<Fr>();
                let to = u.frs[k + 1..].iter().find(|x| x.rows != NONE).map_or(u.rows.len(), |x| x.rows as usize);
                let o = c.rows.len();
                c.push(at, f.word, 1 + o as u32);
                c.rows.extend(&u.rows[f.rows as usize..to]);
                for &(p, t) in &u.rel[f.rel as usize..next(u.frs.get(k + 1), u.rel.len())] { c.rel.push((o + (p - f.rows) as usize, t)); }
            }
        }
        c
    }
    /// `bases`: where the batches are; `extra`: frames of code that the linker makes, behind them: address, word, rows or nothing.
    pub fn place(mut self, bases: &[usize], extra: &[(u32, u32, Vec<u8>)], end: u32) -> Tables {
        let c = &mut self;
        c.end = end;
        for (i, base) in bases.iter().enumerate() { let to = c.first.get(i + 1).map_or(c.l.len(), |x| *x as usize); for x in &mut c.l[c.first[i] as usize..to] { x.0 += *base as u32; } }
        for (at, w, r) in extra { if r.is_empty() { c.push(*at, *w, 0); } else { let o = c.rows.len() as u32; c.push(*at, *w, 1 + o); c.rows.extend(r); } }
        self
    }
    fn push(&mut self, at: u32, enc: u32, rows: u32) { if rows != 0 || self.l.last().is_none_or(|x| x.1 != enc || x.2 != 0) { self.l.push((at, enc, rows)); } }
    fn pages(&self) -> usize { self.l.len().div_ceil(PAGE) }
    fn nrows(&self) -> usize { self.l.iter().filter(|x| x.2 != 0).count() }
    /// Bytes that `compact` takes, at most, with `extra` more entries.
    pub fn room(&self, extra: usize) -> usize {
        let n = self.l.len() + extra;
        // Per entry at most itself, an encoding and a row; per page three words of the index and three of its own.
        28 + 4 + n * (4 + 4 + 8) + (n.div_ceil(PAGE) + 2) * 24 + self.rows.len() + 64
    }
    /// `__unwind_info`, which is to begin at `at`. `pers`: where the address of the personality fn is; `code`: the address of a target.
    pub fn compact(&self, at: usize, pers: u32, code: &dyn Fn(u32) -> usize) -> Vec<u8> {
        let mut encs: Vec<u32> = vec![];
        let enc = |x: &(u32, u32, u32)| if x.2 != 0 { x.1 | LSDA | PERS } else { x.1 };
        // The number of each, one more than that in `tab`, which is found by a hash: there may be as many entries as fns.
        let (mut tab, mut nth) = ([0u8; 512], Vec::with_capacity(self.l.len()));
        for x in &self.l {
            let e = enc(x); let mut h = (e.wrapping_mul(0x9e37_79b9) >> 23) as usize;
            while tab[h] != 0 && encs[tab[h] as usize - 1] != e { h = (h + 1) & 511; }
            if tab[h] == 0 { if encs.len() == 127 { encs.push(e); break; } encs.push(e); tab[h] = encs.len() as u8; }
            nth.push(tab[h] - 1);
        }
        // One byte says which it is; if there are too many of them all say it themselves.
        let short = encs.len() < 128;
        if !short { encs.clear(); }
        let (np, nr) = (self.pages(), self.nrows());
        let index = 28 + encs.len() * 4 + 4;
        let list = index + (np + 1) * 12;
        let mut page = list + nr * 8;
        let rows = page + if short { np * 12 + self.l.len() * 4 } else { np * 8 + self.l.len() * 8 };
        let mut o: Vec<u8> = Vec::with_capacity(rows + self.rows.len());
        let w = |o: &mut Vec<u8>, v: usize| o.extend((v as u32).to_le_bytes());
        for v in [1, 28, encs.len(), 28 + encs.len() * 4, 1, index, np + 1] { w(&mut o, v); }
        for e in &encs { w(&mut o, *e as usize); }
        w(&mut o, pers as usize);
        let mut seen = 0;
        for l in self.l.chunks(PAGE) { for v in [l[0].0 as usize, page, list + seen * 8] { w(&mut o, v); } seen += l.iter().filter(|x| x.2 != 0).count(); page += if short { 12 + l.len() * 4 } else { 8 + l.len() * 8 }; }
        for v in [self.end as usize, 0, list + nr * 8] { w(&mut o, v); }
        for x in &self.l { if x.2 != 0 { w(&mut o, x.0 as usize); w(&mut o, at + rows + x.2 as usize - 1); } }
        for (pg, l) in self.l.chunks(PAGE).enumerate() {
            if short { for v in [3, 12 | l.len() << 16, 12 + l.len() * 4] { w(&mut o, v); } } else { for v in [2, 8 | l.len() << 16] { w(&mut o, v); } }
            for (i, x) in l.iter().enumerate() { if short { let d = x.0 - l[0].0; if d >> 24 != 0 { fail(0, "unsupported: this much code with unwinding"); } w(&mut o, (d | (nth[pg * PAGE + i] as u32) << 24) as usize); } else { w(&mut o, x.0 as usize); w(&mut o, enc(x) as usize); } }
        }
        debug_assert_eq!(o.len(), rows);
        self.add_rows(&mut o, at, code);
        o
    }
    fn add_rows(&self, o: &mut Vec<u8>, at: usize, code: &dyn Fn(u32) -> usize) {
        let rows = o.len();
        o.extend(&self.rows);
        for &(p, t) in &self.rel { let d = code(t) as i64 - (at + rows + p) as i64; o[rows + p..rows + p + 4].copy_from_slice(&(d as i32).to_le_bytes()); }
    }
    /// For x86-64 ELF, to begin at `at`: `.eh_frame_hdr` with its sorted table, which `PT_GNU_EH_FRAME` points to and which has the length that comes with it, `.eh_frame`, the rows.
    /// `pers`: the address of the personality fn. Where the word is `NONE` there is no frame of ours.
    pub fn eh_frame(&self, at: usize, pers: usize, code: &dyn Fn(u32) -> usize) -> (Vec<u8>, usize) {
        let n = self.l.iter().filter(|x| x.1 != NONE).count();
        let hdr = 12 + 8 * n;
        let mut o: Vec<u8> = Vec::with_capacity(hdr + 64 + n * 36 + self.rows.len());
        let near = |o: &mut Vec<u8>, to: usize| { let d = to as i64 - (at + o.len()) as i64; o.extend((d as i32).to_le_bytes()); };
        // Version; how these are given: a distance from here, a number, distances from the beginning of this.
        o.extend([1, 0x1b, 3, 0x3b]); near(&mut o, at + hdr); o.extend((n as u32).to_le_bytes());
        o.resize(hdr, 0);
        // A record begins with its length, without that itself.
        let close = |o: &mut Vec<u8>, from: usize| { while o.len() % 4 != 0 { o.push(0); } let n = (o.len() - from - 4) as u32; o[from..from + 4].copy_from_slice(&n.to_le_bytes()); };
        let mut cie = [0; 2];
        for (i, c) in cie.iter_mut().enumerate() {
            *c = o.len();
            o.extend([0; 8]); o.push(1);
            if i == 0 { o.extend(b"zR\0"); } else { o.extend(b"zPLR\0"); }
            // The units of code and of the stack, -8; register 16 is the return address. Then how things are given: the personality fn, rows, code.
            o.extend([1, 0x78, 16]);
            if i == 0 { o.extend([1, 0x1b]); } else { o.extend([7, 0x1b]); near(&mut o, pers); o.extend([0x1b, 0x1b]); }
            // Before the first push: the frame of the caller ends 8 above rsp, the return address is right below that.
            o.extend([0x0c, 7, 8, 0x80 | 16, 1]);
            close(&mut o, *c);
        }
        let mut rows = vec![];
        let mut k = 0;
        for (i, x) in self.l.iter().enumerate() {
            if x.1 == NONE { continue; }
            let f = o.len();
            for (j, v) in [x.0 as i64 - at as i64, f as i64].into_iter().enumerate() { o[12 + k * 8 + j * 4..16 + k * 8 + j * 4].copy_from_slice(&(v as i32).to_le_bytes()); }
            k += 1;
            o.extend([0; 4]); let c = o.len() - cie[(x.2 != 0) as usize]; o.extend((c as u32).to_le_bytes());
            near(&mut o, x.0 as usize); o.extend((self.l.get(i + 1).map_or(self.end, |y| y.0) - x.0).to_le_bytes());
            if x.2 != 0 { o.push(4); rows.push((o.len(), x.2)); o.extend([0; 4]); } else { o.push(0); }
            let up = ((x.1 & 63).count_ones() + 1) as u64 * 8;
            if x.1 & 64 != 0 { o.extend([0x0c, 6]); var(&mut o, up); } else { o.push(0x0e); var(&mut o, up + (x.1 >> 7) as u64 * 8); }
            for (j, r) in [3, 6, 12, 13, 14, 15].into_iter().enumerate().filter(|r| x.1 >> r.0 & 1 != 0) { o.push(0x80 | r); var(&mut o, 2 + (x.1 & ((1 << j) - 1)).count_ones() as u64); }
            close(&mut o, f);
        }
        o.extend([0; 4]);
        let base = o.len();
        for (p, r) in rows { let d = (base + r as usize - 1 - p) as u32; o[p..p + 4].copy_from_slice(&d.to_le_bytes()); }
        self.add_rows(&mut o, at, code);
        (o, hdr)
    }
}

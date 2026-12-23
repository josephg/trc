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
    /// Drops what the rows say | catches: a varint has the distance of its landing pad from its beginning | the program ends.
    pub const TRY: u8 = 1; pub const ABORT: u8 = 2;
}
/// `rel`: at this byte of `rows` belongs the distance to what `Reloc::target` means.
#[derive(Default)]
pub struct Unw { pub frs: Vec<Fr>, pub rows: Vec<u8>, pub rel: Vec<(u32, u32)> }
impl Unw {
    #[inline]
    pub fn note(&mut self, at: u32, word: u32) { if word != NONE { self.frs.push(Fr { at, word, rows: NONE, rel: self.rel.len() as u32 }); } }
    /// The rows of what `note` has got last are only what kind of frame it is.
    pub fn kind(&mut self, k: u8) { if let Some(f) = self.frs.last_mut() { f.rows = self.rows.len() as u32; self.rows.push(k); } }
    pub fn word_of(&self, at: u32) -> u32 { self.frs.binary_search_by_key(&at, |f| f.at).map_or(NONE, |i| self.frs[i].word) }
    /// Those of a batch.
    pub fn of(&self, b: &Batch) -> &[Fr] { &self.frs[self.frs.partition_point(|f| f.at < b.start)..self.frs.partition_point(|f| f.at < b.end)] }
    /// Is there anything to do in a frame of this batch?
    pub fn any(&self, b: &Batch) -> bool { !self.rows.is_empty() && self.of(b).iter().any(|f| f.rows != NONE) }
}

/// `__unwind_info` of Mach-O. Addresses are offsets from the start of the image.
pub struct Compact { /** First address, encoding and offset of the rows or 0; without neighbours that say the same. */ l: Vec<(u32, u32, u32)>, rows: Vec<u8>, /** Per entry of `rows` to fill in: its place, the target. */ rel: Vec<(usize, u32)>, end: u32 }
const LSDA: u32 = 0x4000_0000; const PERS: u32 = 1 << 28;
const PAGE: usize = 1021;
impl Compact {
    /// `extra`: frames of code that the linker makes: address, encoding, rows or nothing.
    pub fn new<C: Gen>(cgs: &[C], batches: &[Batch], bases: &[usize], extra: &[(u32, u32, Vec<u8>)], end: u32) -> Compact {
        let mut c = Compact { l: vec![], rows: vec![], rel: vec![], end };
        for (b, base) in batches.iter().zip(bases) {
            let u = cgs[b.worker as usize].unw();
            let (l, base) = (u.of(b), *base as u32);
            for (i, f) in l.iter().enumerate() {
                let next = |x: Option<&Fr>, n: usize| x.map_or(n, |x| x.rel as usize);
                let at = f.at - b.start + base;
                if f.rows == NONE { c.push(at, f.word, 0); continue; }
                let k = (f as *const Fr as usize - u.frs.as_ptr() as usize) / std::mem::size_of::<Fr>();
                let _ = i;
                let to = u.frs[k + 1..].iter().find(|x| x.rows != NONE).map_or(u.rows.len(), |x| x.rows as usize);
                let o = c.rows.len();
                c.push(at, f.word | LSDA | PERS, 1 + o as u32);
                c.rows.extend(&u.rows[f.rows as usize..to]);
                for &(p, t) in &u.rel[f.rel as usize..next(u.frs.get(k + 1), u.rel.len())] { c.rel.push((o + (p - f.rows) as usize, t)); }
            }
        }
        for (at, w, r) in extra { if r.is_empty() { c.push(*at, *w, 0); } else { let o = c.rows.len() as u32; c.push(*at, *w | LSDA | PERS, 1 + o); c.rows.extend(r); } }
        c
    }
    fn push(&mut self, at: u32, enc: u32, rows: u32) { if rows != 0 || self.l.last().is_none_or(|x| x.1 != enc) { self.l.push((at, enc, rows)); } }
    fn pages(&self) -> usize { self.l.len().div_ceil(PAGE) }
    fn nrows(&self) -> usize { self.l.iter().filter(|x| x.2 != 0).count() }
    /// Bytes that it takes, at most, before it is known where things are.
    pub fn room<C: Gen>(cgs: &[C], batches: &[Batch], extra: usize) -> usize {
        let (mut n, mut r) = (extra, 64);
        for b in batches { let u = cgs[b.worker as usize].unw(); let l = u.of(b); n += l.len(); if let (Some(f), Some(e)) = (l.iter().find(|f| f.rows != NONE), l.iter().rev().find(|f| f.rows != NONE)) { r += (e.rows - f.rows) as usize; let k = (e as *const Fr as usize - u.frs.as_ptr() as usize) / std::mem::size_of::<Fr>(); r += u.frs[k + 1..].iter().find(|x| x.rows != NONE).map_or(u.rows.len(), |x| x.rows as usize) - e.rows as usize; } }
        // Per entry at most itself, an encoding and a row; per page three words of the index and three of its own.
        28 + 4 + n * (4 + 4 + 8) + (n.div_ceil(PAGE) + 2) * 24 + r
    }
    /// The section, which is to begin at `at`. `pers`: where the address of the personality fn is; `code`: the address of a target.
    pub fn bytes(&self, at: usize, pers: u32, code: &dyn Fn(u32) -> usize) -> Vec<u8> {
        let mut encs: Vec<u32> = vec![];
        for x in &self.l { if encs.len() < 128 && !encs.contains(&x.1) { encs.push(x.1); } }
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
        for l in self.l.chunks(PAGE) {
            if short { for v in [3, 12 | l.len() << 16, 12 + l.len() * 4] { w(&mut o, v); } } else { for v in [2, 8 | l.len() << 16] { w(&mut o, v); } }
            for x in l { if short { let d = x.0 - l[0].0; if d >> 24 != 0 { fail(0, "unsupported: this much code with unwinding"); } w(&mut o, (d | (encs.iter().position(|e| *e == x.1).unwrap() as u32) << 24) as usize); } else { w(&mut o, x.0 as usize); w(&mut o, x.1 as usize); } }
        }
        debug_assert_eq!(o.len(), rows);
        o.extend(&self.rows);
        for &(p, t) in &self.rel { let d = code(t) as i64 - (at + rows + p) as i64; o[rows + p..rows + p + 4].copy_from_slice(&(d as i32).to_le_bytes()); }
        o
    }
}

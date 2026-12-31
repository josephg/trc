//! What a panic needs to get up the stack: how the frame of each fn looks, and what there is to do in it. Design:
//! docs/design/unwind.md. Code generation makes a list per thread (`Unw`); from those that are in the program the
//! linker makes what the unwinder of the system reads.
use crate::plain::Written;
use crate::{cg::Gen, glob::*, link::Batch};

/// Of the code from `at` on: its frame, see `Emit::word`, or `NONE` if it is never in the middle of the stack when
/// something panics; where its rows begin in `Unw::rows`, or `NONE`, and what they refer to in `Unw::rel`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Fr {
    pub at: u32,
    pub word: u32,
    pub rows: u32,
    pub rel: u32,
}
crate::plain! {
    Fr { at word rows rel }
}
/// The fns of lib/intrins.rs that the code around a panic calls, in the order of `La`: indices into `G::unwind_fns`.
pub mod part {
    /// Goes on with a panic.
    pub const START: usize = 0;
    /// Takes one that `main` lets out.
    pub const MAIN: usize = 1;
    /// Is asked by the unwinder about each frame.
    pub const PERSONALITY: usize = 2;
    /// Takes the message.
    pub const MESSAGE: usize = 3;
}
/// The first byte of the rows of a fn, but for `BSD`.
pub mod kind {
    /// Drops what the rows say | catches: a varint has the distance of its landing pad from its beginning | rows, then
    /// the program ends | the same, for a drop on the way. Before it on FreeBSD, whose libunwind from 15 on complains
    /// on stderr about every table that does not begin like one of C++.
    pub const BSD: u8 = 0xff;
    pub const ROWS: u8 = 0;
    pub const TRY: u8 = 1;
    pub const ABORT: u8 = 2;
    pub const DROP: u8 = 3;
}

/// Where a value is: from a register, or from the stack pointer if that is `NONE`, the first offset on; then through a
/// pointer there for each further one.
#[derive(Clone, PartialEq)]
pub struct Seat {
    pub r: u32,
    pub off: Vec<i32>,
}
impl Seat {
    pub fn at(&self, o: i32) -> Seat {
        let mut p = self.clone();
        *p.off.last_mut().unwrap() += o;
        p
    }
    pub fn to(&self, o: i32) -> Seat {
        let mut p = self.clone();
        p.off.push(o);
        p
    }
}
#[derive(Clone, PartialEq)]
pub enum Do {
    /// Calls this for the value.
    Drop(CodeRef),
    /// The same for elements this many bytes apart, of which that place in a register says how many there are with the
    /// first one, where it came out | how many are not yet made from there on, of so many.
    Rest(Seat, u32, CodeRef),
    Made(Seat, u32, u32, CodeRef),
    /// Copies so many bytes there; none: the state of a coroutine at `at` becomes 2, `PANICKED`.
    Store(Seat, u32),
}
pub type Only = Vec<(Seat, u8, i64, u32, bool)>;
/// What one step of a panic does in a frame: `what`, if the flag (an offset from the stack pointer) is set and what is
/// at each place, of a kind, is one of so many values from one on, or none of them.
#[derive(Clone, PartialEq)]
pub struct Act {
    pub what: Do,
    pub at: Seat,
    pub flag: Option<i32>,
    pub only: Only,
    pub up: u32,
}
fn var(o: &mut Vec<u8>, mut v: u64) {
    while v >= 128 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}
fn sig(o: &mut Vec<u8>, v: i64) {
    var(o, (v << 1 ^ v >> 63) as u64);
}
fn spot(o: &mut Vec<u8>, p: &Seat) {
    o.push(p.r.wrapping_add(1) as u8);
    o.push(p.off.len() as u8);
    for x in &p.off {
        sig(o, *x as i64);
    }
}
/// `rel`: at this byte of `rows` belongs the distance to this code.
#[derive(Default)]
pub struct Unw {
    pub frs: Written<Fr>,
    pub rows: Written<u8>,
    pub rel: Written<(u32, CodeRef)>,
}
impl Unw {
    /// From an image.
    pub fn lent(r: &crate::pre::Raw) -> Unw {
        use crate::pre::list;
        Unw { frs: list(r.unw[0]).into(), rows: r.unw[1].into(), rel: list(r.unw[2]).into() }
    }
    /// Appends those of another, whose code begins at `at` now.
    pub fn absorb(&mut self, o: Unw, at: u32) {
        let (rows, rel) = (self.rows.len() as u32, self.rel.len() as u32);
        self.frs.to_mut().extend(o.frs.iter().map(|f| Fr {
            at: f.at + at,
            rows: if f.rows == NONE { NONE } else { f.rows + rows },
            rel: f.rel + rel,
            ..*f
        }));
        self.rel.to_mut().extend(o.rel.iter().map(|(p, t)| (p + rows, *t)));
        self.rows.to_mut().extend(&*o.rows);
    }
    #[inline]
    pub fn note(&mut self, at: u32, word: u32) {
        if word != NONE {
            self.frs.to_mut().push(Fr { at, word, rows: NONE, rel: self.rel.len() as u32 });
        }
    }
    /// What is due in the code that `note` has got last, which begins at `at`: from each offset on that step, or
    /// `NONE`. Gives if there is anything.
    pub fn due(&mut self, bsd: bool, k: u8, at: u32, rows: &[(u32, u32)], steps: &[Act]) -> bool {
        let Some(f) = self.frs.to_mut().last_mut() else {
            return false;
        };
        if k == kind::ROWS && rows.iter().all(|r| r.1 == NONE) {
            return false;
        }
        f.rows = self.rows.len() as u32;
        if bsd {
            self.rows.to_mut().push(kind::BSD);
        }
        self.rows.to_mut().push(k);
        // Only steps that somebody needs, each behind the one it goes on with.
        let (mut b, mut pos, mut rel): (Vec<u8>, _, Vec<(usize, CodeRef)>) = (vec![], vec![NONE; steps.len()], vec![]);
        for r in rows {
            let mut l = vec![];
            let mut i = r.1;
            while i != NONE && pos[i as usize] == NONE {
                l.push(i);
                i = steps[i as usize].up;
            }
            for i in l.into_iter().rev() {
                let s = &steps[i as usize];
                pos[i as usize] = b.len() as u32;
                let up = if s.up == NONE { 0 } else { pos[s.up as usize] as u64 + 1 };
                b.push(
                    match s.what {
                        Do::Drop(_) => 0,
                        Do::Rest(..) => 1,
                        Do::Made(..) => 2,
                        Do::Store(..) => 3,
                    } | (s.flag.is_some() as u8) << 2
                        | (s.only.len() as u8) << 3,
                );
                // First whether it is to be done: else what is there may be no pointer.
                var(&mut b, up);
                if let Some(f) = s.flag {
                    var(&mut b, f as u64);
                }
                for (p, k, v, n, not) in &s.only {
                    spot(&mut b, p);
                    b.push(*k & 3 | (*not as u8) << 7);
                    sig(&mut b, *v);
                    var(&mut b, *n as u64);
                }
                spot(&mut b, &s.at);
                match &s.what {
                    Do::Drop(_) => {}
                    Do::Rest(r, z, _) => {
                        spot(&mut b, r);
                        var(&mut b, *z as u64);
                    }
                    Do::Made(r, z, n, _) => {
                        spot(&mut b, r);
                        var(&mut b, *z as u64);
                        var(&mut b, *n as u64);
                    }
                    Do::Store(to, z) => {
                        spot(&mut b, to);
                        var(&mut b, *z as u64);
                    }
                }
                if let Do::Drop(t) | Do::Rest(_, _, t) | Do::Made(_, _, _, t) = s.what {
                    rel.push((b.len(), t));
                    b.extend([0; 4]);
                }
            }
        }
        let mut l: Vec<(u32, u32)> = vec![];
        for r in rows {
            let n = if r.1 == NONE { NONE } else { pos[r.1 as usize] };
            if l.last().map_or(NONE, |x| x.1) != n {
                l.push((r.0 - at, n));
            }
        }
        var(self.rows.to_mut(), l.len() as u64);
        let mut old = 0;
        for (a, n) in l {
            var(self.rows.to_mut(), (a - old) as u64);
            old = a;
            var(self.rows.to_mut(), n.wrapping_add(1) as u64);
        }
        let o = self.rows.len();
        self.rel.to_mut().extend(rel.into_iter().map(|(p, t)| ((o + p) as u32, t)));
        self.rows.to_mut().extend(b);
        true
    }
    /// What the rows of a batch refer to.
    pub fn refs(&self, b: &Batch) -> impl Iterator<Item = CodeRef> + '_ {
        self.rel[self.rel_at(b.first_frame as usize)..self.rel_at(b.end_frame as usize)]
            .iter()
            .map(|r| r.1)
    }
    fn rel_at(&self, f: usize) -> usize {
        self.frs.get(f).map_or(self.rel.len(), |f| f.rel as usize)
    }
    /// The same for the code from `from` to `to`.
    pub fn refs_in(&self, from: u32, to: u32) -> impl Iterator<Item = CodeRef> + '_ {
        let f = |at: u32| self.rel_at(self.frs.partition_point(|f| f.at < at));
        self.rel[f(from)..f(to).max(f(from))].iter().map(|r| r.1)
    }
    pub fn word_of(&self, at: u32) -> u32 {
        self.frs.binary_search_by_key(&at, |f| f.at).map_or(NONE, |i| self.frs[i].word)
    }
    /// Those of a batch.
    pub fn of(&self, b: &Batch) -> &[Fr] {
        &self.frs[b.first_frame as usize..b.end_frame as usize]
    }
    /// Is there anything to do in a frame of this batch?
    pub fn any(&self, b: &Batch) -> bool {
        !self.rows.is_empty() && self.of(b).iter().any(|f| f.rows != NONE)
    }
}

/// What the unwinder reads: `__unwind_info` of Mach-O, `.eh_frame` of ELF. Addresses are offsets from the start of the
/// image.
pub struct Tables {
    /// First address, `Emit::word` and offset of the rows or 0; without neighbours that say the same.
    l: Vec<(u32, u32, u32)>,
    rows: Vec<u8>,
    /// Per entry of `rows` to fill in: its place, the target.
    rel: Vec<(usize, CodeRef)>,
    /// Per batch its first entry in `l`, until `place`.
    first: Vec<u32>,
    end: u32,
}
const LSDA: u32 = 0x4000_0000;
const PERS: u32 = 1 << 28;
const PAGE: usize = 1021;
impl Tables {
    /// The addresses count from the start of each batch: `place` is to follow. `bare`: nothing is to be done in a
    /// frame.
    pub fn new<C: Gen>(cgs: &[C], batches: &[Batch], bare: bool) -> Tables {
        let mut c = Tables {
            l: vec![],
            rows: vec![],
            rel: vec![],
            first: Vec::with_capacity(batches.len()),
            end: 0,
        };
        for b in batches {
            c.first.push(c.l.len() as u32);
            let u = cgs[b.worker as usize].unw();
            let l = u.of(b);
            for f in l {
                let next = |x: Option<&Fr>, n: usize| x.map_or(n, |x| x.rel as usize);
                let at = f.at - b.start;
                if bare || f.rows == NONE {
                    c.push(at, f.word, 0);
                    continue;
                }
                let k = (f as *const Fr as usize - u.frs.as_ptr() as usize) / std::mem::size_of::<Fr>();
                let to = u.frs[k + 1..]
                    .iter()
                    .find(|x| x.rows != NONE)
                    .map_or(u.rows.len(), |x| x.rows as usize);
                let o = c.rows.len();
                c.push(at, f.word, 1 + o as u32);
                c.rows.extend(&u.rows[f.rows as usize..to]);
                for &(p, t) in &u.rel[f.rel as usize..next(u.frs.get(k + 1), u.rel.len())] {
                    c.rel.push((o + (p - f.rows) as usize, t));
                }
            }
        }
        c
    }
    /// `bases`: where the batches are; `extra`: frames of code that the linker makes, behind them: address, word, rows
    /// or nothing.
    pub fn place(mut self, bases: &[usize], extra: &[(u32, u32, Vec<u8>)], end: u32) -> Tables {
        let c = &mut self;
        c.end = end;
        for (i, base) in bases.iter().enumerate() {
            let to = c.first.get(i + 1).map_or(c.l.len(), |x| *x as usize);
            for x in &mut c.l[c.first[i] as usize..to] {
                x.0 += *base as u32;
            }
        }
        for (at, w, r) in extra {
            if r.is_empty() {
                c.push(*at, *w, 0);
            } else {
                let o = c.rows.len() as u32;
                c.push(*at, *w, 1 + o);
                c.rows.extend(r);
            }
        }
        self
    }
    fn push(&mut self, at: u32, enc: u32, rows: u32) {
        if rows != 0 || self.l.last().is_none_or(|x| x.1 != enc || x.2 != 0) {
            self.l.push((at, enc, rows));
        }
    }
    fn pages(&self) -> usize {
        self.l.len().div_ceil(PAGE)
    }
    fn nrows(&self) -> usize {
        self.l.iter().filter(|x| x.2 != 0).count()
    }
    /// Bytes that `compact` takes, at most, with `extra` more entries.
    pub fn room(&self, extra: usize) -> usize {
        let n = self.l.len() + extra;
        // Per entry at most itself, an encoding and a row; per page three words of the index and three of its own.
        28 + 4 + n * (4 + 4 + 8) + (n.div_ceil(PAGE) + 2) * 24 + self.rows.len() + 64
    }
    /// `__unwind_info`, which is to begin at `at`. `pers`: where the address of the personality fn is; `code`: the
    /// address of a target.
    pub fn compact(&self, at: usize, pers: u32, code: &dyn Fn(CodeRef) -> usize) -> Vec<u8> {
        let mut encs: Vec<u32> = vec![];
        let enc = |x: &(u32, u32, u32)| if x.2 != 0 { x.1 | LSDA | PERS } else { x.1 };
        // The number of each, one more than that in `tab`, which is found by a hash: there may be as many entries as
        // fns.
        let (mut tab, mut nth) = ([0u8; 512], Vec::with_capacity(self.l.len()));
        for x in &self.l {
            let e = enc(x);
            let mut h = (e.wrapping_mul(0x9e37_79b9) >> 23) as usize;
            while tab[h] != 0 && encs[tab[h] as usize - 1] != e {
                h = (h + 1) & 511;
            }
            if tab[h] == 0 {
                if encs.len() == 127 {
                    encs.push(e);
                    break;
                }
                encs.push(e);
                tab[h] = encs.len() as u8;
            }
            nth.push(tab[h] - 1);
        }
        // One byte says which it is; if there are too many of them all say it themselves.
        let short = encs.len() < 128;
        if !short {
            encs.clear();
        }
        let (np, nr) = (self.pages(), self.nrows());
        let index = 28 + encs.len() * 4 + 4;
        let list = index + (np + 1) * 12;
        let mut page = list + nr * 8;
        let rows = page
            + if short {
                np * 12 + self.l.len() * 4
            } else {
                np * 8 + self.l.len() * 8
            };
        let mut o: Vec<u8> = Vec::with_capacity(rows + self.rows.len());
        let w = |o: &mut Vec<u8>, v: usize| o.extend((v as u32).to_le_bytes());
        for v in [1, 28, encs.len(), 28 + encs.len() * 4, 1, index, np + 1] {
            w(&mut o, v);
        }
        for e in &encs {
            w(&mut o, *e as usize);
        }
        w(&mut o, pers as usize);
        let mut seen = 0;
        for l in self.l.chunks(PAGE) {
            for v in [l[0].0 as usize, page, list + seen * 8] {
                w(&mut o, v);
            }
            seen += l.iter().filter(|x| x.2 != 0).count();
            page += if short { 12 + l.len() * 4 } else { 8 + l.len() * 8 };
        }
        for v in [self.end as usize, 0, list + nr * 8] {
            w(&mut o, v);
        }
        for x in &self.l {
            if x.2 != 0 {
                w(&mut o, x.0 as usize);
                w(&mut o, at + rows + x.2 as usize - 1);
            }
        }
        for (pg, l) in self.l.chunks(PAGE).enumerate() {
            if short {
                for v in [3, 12 | l.len() << 16, 12 + l.len() * 4] {
                    w(&mut o, v);
                }
            } else {
                for v in [2, 8 | l.len() << 16] {
                    w(&mut o, v);
                }
            }
            for (i, x) in l.iter().enumerate() {
                if short {
                    let d = x.0 - l[0].0;
                    if d >> 24 != 0 {
                        crate::fail::unsupported(0, "unsupported: this much code with unwinding");
                    }
                    w(&mut o, (d | (nth[pg * PAGE + i] as u32) << 24) as usize);
                } else {
                    w(&mut o, x.0 as usize);
                    w(&mut o, enc(x) as usize);
                }
            }
        }
        debug_assert_eq!(o.len(), rows);
        self.add_rows(&mut o, at, code);
        o
    }
    fn add_rows(&self, o: &mut Vec<u8>, at: usize, code: &dyn Fn(CodeRef) -> usize) {
        let rows = o.len();
        o.extend(&self.rows);
        for &(p, t) in &self.rel {
            let d = code(t) as i64 - (at + rows + p) as i64;
            o[rows + p..rows + p + 4].copy_from_slice(&(d as i32).to_le_bytes());
        }
    }
}

/// The same for x86-64 ELF: `.eh_frame_hdr` with its sorted table, which `PT_GNU_EH_FRAME` points to, `.eh_frame`, the
/// rows. First how much room each part of the batches takes, then all threads write.
pub struct Eh<'a, C> {
    cgs: &'a [C],
    batches: &'a [Batch],
    bases: &'a [usize],
    extra: &'a [(u32, u32, Vec<u8>)],
    end: u32,
    /// Nothing is to be done in a frame.
    bare: bool,
    /// Per part, and at last for `extra`, what is before it; then of all.
    at: Vec<Room>,
    /// The first address of each of them.
    first: Vec<u32>,
}
/// Entries, bytes of their records, of rows.
#[derive(Clone, Copy, Default)]
struct Room {
    n: usize,
    recs: usize,
    rows: usize,
}
/// Batches in a part, always the same ones.
const PART: usize = 8;
const CIES: usize = 24 + 32;
/// Length of the record of a frame, see `Emit::word`.
fn eh_len(word: u32, rows: bool) -> usize {
    let regs = (word & 63).count_ones() as usize;
    let up = if word & 64 != 0 {
        3
    } else {
        let n = (regs + 1) * 8 + (word >> 7) as usize * 8;
        1 + (64 - (n as u64 | 1).leading_zeros() as usize).div_ceil(7)
    };
    (17 + rows as usize * 4 + up + 2 * regs).next_multiple_of(4)
}
impl<'a, C: Gen> Eh<'a, C> {
    /// `extra` as for `Tables::place`; where the word is `NONE` there is no frame of ours.
    pub fn new(
        cgs: &'a [C],
        batches: &'a [Batch],
        bases: &'a [usize],
        extra: &'a [(u32, u32, Vec<u8>)],
        end: u32,
        bare: bool,
        threads: usize,
    ) -> Self {
        let mut e = Eh { cgs, batches, bases, extra, end, bare, at: vec![], first: vec![] };
        let l = crate::par::map(
            threads,
            batches.len().div_ceil(PART) + 1,
            |_| (),
            |_, i| {
                let (mut r, mut first) = (Room::default(), NONE);
                e.each(i, |at, word, rows| {
                    if first == NONE {
                        first = at;
                    }
                    if word != NONE {
                        r.n += 1;
                        r.recs += eh_len(word, rows.is_some());
                        r.rows += rows.map_or(0, |r| r.0.len());
                    }
                });
                (r, first)
            },
        );
        let mut r = Room::default();
        for (x, first) in l {
            e.at.push(r);
            e.first.push(first);
            r = Room { n: r.n + x.n, recs: r.recs + x.recs, rows: r.rows + x.rows };
        }
        e.at.push(r);
        e
    }
    fn all(&self) -> Room {
        self.at[self.at.len() - 1]
    }
    /// How long the rows are, which come last.
    pub fn rows(&self) -> usize {
        self.all().rows
    }
    /// Of the header with its table, and of all.
    pub fn sizes(&self) -> (usize, usize) {
        let r = self.all();
        let h = 12 + 8 * r.n;
        (h, h + CIES + r.recs + 4 + r.rows)
    }
    /// The frames of part `i`, without those that say the same as the one before: address, word, rows with what they
    /// refer to and where that counts from.
    #[inline]
    #[allow(clippy::type_complexity)]
    fn each(&self, i: usize, mut f: impl FnMut(u32, u32, Option<(&[u8], &[(u32, CodeRef)], u32)>)) {
        let from = i * PART;
        if from >= self.batches.len() && i + 1 == self.batches.len().div_ceil(PART) + 1 {
            for (at, w, r) in self.extra {
                f(
                    *at,
                    *w,
                    if self.bare || r.is_empty() {
                        None
                    } else {
                        Some((r, &[], 0))
                    },
                );
            }
            return;
        }
        // Word of the last one, if it has no rows.
        let mut last = NONE;
        for j in from..(from + PART).min(self.batches.len()) {
            let b = &self.batches[j];
            let u = self.cgs[b.worker as usize].unw();
            let add = (self.bases[j] as u32).wrapping_sub(b.start);
            for k in b.first_frame as usize..b.end_frame as usize {
                let x = &u.frs[k];
                if self.bare || x.rows == NONE {
                    if x.word != last {
                        last = x.word;
                        f(x.at.wrapping_add(add), x.word, None);
                    }
                    continue;
                }
                last = NONE;
                let to = u.frs[k + 1..]
                    .iter()
                    .find(|x| x.rows != NONE)
                    .map_or(u.rows.len(), |x| x.rows as usize);
                f(
                    x.at.wrapping_add(add),
                    x.word,
                    Some((&u.rows[x.rows as usize..to], &u.rel[x.rel as usize..u.rel_at(k + 1)], x.rows)),
                );
            }
        }
    }
    /// Writes all to `out` in the image, whose address will be `at`. `pers`: that of the personality fn; `code`: where
    /// code is.
    pub fn write(
        &self,
        img: crate::memory::Stretch,
        out: usize,
        at: usize,
        pers: usize,
        code: &(dyn Fn(CodeRef) -> usize + Sync),
        threads: usize,
    ) {
        struct To(crate::memory::Stretch, usize);
        impl To {
            fn put(&self, b: &[u8], p: &mut usize) {
                self.0.put(self.1 + *p, b);
                *p += b.len();
            }
            fn w(&self, v: u32, p: &mut usize) {
                self.put(&v.to_le_bytes(), p);
            }
        }
        let (o, all, (hdr, size)) = (&To(img, out), self.all(), self.sizes());
        let (recs, rows) = (hdr + CIES, size - all.rows);
        // Version; how these are given: a distance from here, a number, distances from the beginning of this.
        let p = &mut 0;
        o.put(&[1, 0x1b, 3, 0x3b], p);
        o.w((hdr - 4) as u32, p);
        o.w(all.n as u32, p);
        // A record begins with its length, without that itself.
        let cie = [hdr, hdr + 24];
        for (i, c) in cie.into_iter().enumerate() {
            // The units of code and of the stack, -8; register 16 is the return address. Then how things are given: the
            // personality fn, rows, code.
            let mut b = vec![[20, 28][i], 0, 0, 0, 0, 0, 0, 0, 1];
            b.extend_from_slice([&b"zR\0"[..], b"zPLR\0"][i]);
            b.extend([1, 0x78, 16]);
            if i == 0 {
                b.extend([1, 0x1b]);
            } else {
                b.extend([7, 0x1b]);
                let d = pers as i64 - (at + c + b.len()) as i64;
                b.extend((d as i32).to_le_bytes());
                b.extend([0x1b, 0x1b]);
            }
            // Before the first push: the frame of the caller ends 8 above rsp, the return address is right below that.
            b.extend([0x0c, 7, 8, 0x80 | 16, 1]);
            let n = [24, 32][i];
            assert!(b.len() <= n && n - b.len() < 8);
            b.resize(n, 0);
            o.put(&b, &mut { c });
        }
        crate::par::map(
            threads,
            self.first.len(),
            |_| (),
            |_, i| {
                let r = self.at[i];
                let (mut h, mut p, mut q) = (12 + 8 * r.n, recs + r.recs, rows + r.rows);
                // The size in the last record is still missing.
                let mut open: Option<(usize, u32)> = None;
                let close = |open: &mut Option<(usize, u32)>, to: u32| {
                    if let Some((p, from)) = open.take() {
                        o.w(to - from, &mut { p });
                    }
                };
                self.each(i, |a, word, rw| {
                    close(&mut open, a);
                    if word == NONE {
                        return;
                    }
                    o.w((a as usize).wrapping_sub(at) as u32, &mut h);
                    o.w(p as u32, &mut h);
                    let n = eh_len(word, rw.is_some());
                    let from = p;
                    o.w(n as u32 - 4, &mut p);
                    o.w((p - cie[rw.is_some() as usize]) as u32, &mut p);
                    o.w((a as usize).wrapping_sub(at + p) as u32, &mut p);
                    open = Some((p, a));
                    p += 4;
                    if let Some((b, rel, base)) = rw {
                        o.put(&[4], &mut p);
                        o.w((q - p) as u32, &mut p);
                        let q0 = q;
                        o.put(b, &mut q);
                        for &(x, t) in rel {
                            let x = q0 + (x - base) as usize;
                            o.w(code(t).wrapping_sub(at + x) as u32, &mut { x });
                        }
                    } else {
                        o.put(&[0], &mut p);
                    }
                    let mut b = [0u8; 24];
                    let mut k = 0;
                    let mut push = |v: u8| {
                        b[k] = v;
                        k += 1;
                    };
                    let regs = word & 63;
                    let mut up = (regs.count_ones() + 1) as u64 * 8;
                    if word & 64 != 0 {
                        push(0x0c);
                        push(6);
                        push(up as u8);
                    } else {
                        push(0x0e);
                        up += (word >> 7) as u64 * 8;
                        while up > 127 {
                            push(up as u8 | 128);
                            up >>= 7;
                        }
                        push(up as u8);
                    }
                    let mut m = regs;
                    let mut at = 2;
                    while m != 0 {
                        push(0x80 | [3, 6, 12, 13, 14, 15][m.trailing_zeros() as usize]);
                        push(at);
                        at += 1;
                        m &= m - 1;
                    }
                    // What fills it up is 0: `DW_CFA_nop`.
                    o.put(&b[..n - (p - from)], &mut p);
                });
                close(&mut open, self.first[i + 1..].iter().copied().find(|x| *x != NONE).unwrap_or(self.end));
            },
        );
        o.w(0, &mut { recs + all.recs });
    }
}

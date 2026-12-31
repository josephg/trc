//! Per-function linear IR. 16-byte instructions; operands are tagged refs so locals, constants and
//! addresses never need instructions of their own.
pub use derust_ir::*;
use crate::plain::{bytes, bytes_of, list, read, Plain};
use crate::{
    glob::{t, Ty, FL, KF16, KF32},
    keys::CallableBits,
    lines::{Notes, NO_NOTES},
};
/// The drops of all `return`s with many values due, written once behind the body: see `tails.rs`.
#[derive(Default)]
pub struct Far {
    /// How they all end, and the locals with what they give.
    pub end: Option<Inst>,
    pub gives: Option<u32>,
    /// Instructions that jump to a drop.
    pub jumps: Vec<(u32, u32)>,
}
/// A way out of a body or a loop: its drops are the instructions from `start` to `end`, where it jumps or returns.
#[derive(Clone, Copy)]
pub struct Out {
    pub start: u32,
    pub end: u32,
}
/// Everything codegen needs about one function body; buffers are reused between functions.
#[derive(Default)]
pub struct Body {
    pub insts: Vec<Inst>,
    pub extra: Vec<u32>,
    pub locals: Vec<Local>,
    pub labels: Vec<Lab>,
    pub loops: Vec<LoopRange>,
    pub bigs: Vec<i64>,
    pub params: Vec<u32>,
    pub sret: u32,
    pub ret: Ty,
    pub ncalls: u32,
    pub unsorted: bool,
    /// Of a fn with `#[track_caller]`.
    pub track: bool,
    /// Where the fn begins, if `track`.
    pub def: u32,
    /// See `pre::NOCHK`.
    pub lib: u8,
    /// There is a `Note::DeadBranch`.
    pub deadb: bool,
    pub max_args: u32,
    /// See `inline.rs`.
    pub info: u32,
    pub frame: u32,
    pub cost: u32,
    /// Parameters (a bit for each of the first 16) that are compared with constants, and << 16 how often: see
    /// `Kept::least`.
    pub picks: u32,
    /// It has opaque types, which are known when all bodies are checked.
    pub late: bool,
    /// See `Fx::states`: it stops and goes on.
    pub stops: bool,
    /// `unwind::kind`: a panic must not get out of it.
    pub stop: u8,
    /// `Func::win`.
    pub win: bool,
    pub cabi: bool, // `extern "C"`: `params` has the local of each parameter that is not `()`, in memory for aggregates
    pub ltres: Vec<Ty>,
    slots: Vec<Ty>,
    pub bigcross: Vec<(u32, u32)>,
    /// Calls of generic fns: (fn, first type argument in `gargs`, count) or, in a kept body, (fn, tuple type of the
    /// arguments, `TUPLE`).
    pub gcalls: Vec<(CallableBits, u32, u32)>,
    pub gargs: Vec<Ty>,
    /// Where execution continues instead of (.0): from the end of one deferred argument to the next in the order
    /// written.
    pub hops: Vec<(u32, u32)>,
    /// In the order of the instructions; those that may panic and are not in it say nothing.
    pub at: Vec<At>,
    /// With `G::lines`: see `lines.rs`.
    pub notes: Notes,
    /// With unwinding: which of `nodes` is due from an instruction on that may panic, or `NONE`.
    pub due: Vec<(u32, u32)>,
    pub nodes: Vec<Node>,
    /// See `tails.rs`.
    pub outs: Vec<Out>,
    pub far: Far,
    /// See `Ir::open`.
    pub open: std::cell::RefCell<Vec<Ty>>,
    /// Array literals that may be constant, see `arrays.rs`.
    pub arrs: Vec<crate::arrays::Arr>,
    /// Values whose moves are tracked, the path + 1 of each local that is one, and how many of `ncalls` are `DROP`s.
    pub paths: Vec<Path>,
    pub lroot: Vec<u32>,
    /// Temporaries with a const that is not known yet, and its ACADDR.
    pub shared: Vec<(u32, Ref)>,
    pub ndrops: u32,
}
/// A finished body as codegen reads it. That of a generic fn is an exact copy in the shared arena, so that the buffers
/// it was built in stay with the body pass, already grown and mapped; its instances read it in place, with their own
/// `ltres` and `params`.
#[derive(Clone, Copy)]
pub struct Ir<'a> {
    pub insts: &'a [Inst],
    pub extra: &'a [u32],
    pub locals: &'a [Local],
    pub labels: &'a [Lab],
    pub loops: &'a [LoopRange],
    pub bigs: &'a [i64],
    pub params: &'a [u32],
    pub ltres: &'a [Ty],
    pub bigcross: &'a [(u32, u32)],
    pub gcalls: &'a [(CallableBits, u32, u32)],
    pub gargs: &'a [Ty],
    pub paths: &'a [Path],
    pub hops: &'a [(u32, u32)],
    pub at: &'a [At],
    pub notes: &'a Notes,
    pub due: &'a [(u32, u32)],
    pub nodes: &'a [Node],
    /// Associated types to which this body, a first one, has pointers, which it takes for thin: see `Fx::wide`.
    /// In a second body: types of values that it passes on as having no size.
    pub open: &'a [Ty],
    pub sret: u32,
    pub ret: Ty,
    pub ncalls: u32,
    pub max_args: u32,
    pub ndrops: u32,
    pub unsorted: bool,
    pub deadb: bool,
    pub cabi: bool,
    pub win: bool,
    pub track: bool,
    pub stop: u8,
    pub def: u32,
    pub lib: u8,
    pub late: bool,
    pub stops: bool,
    pub info: u32,
    pub frame: u32,
    pub cost: u32,
    pub picks: u32,
}
pub type Kept = Ir<'static>;
impl Ir<'_> {
    /// What is about left of `cost` where all parameters that decide something are constants, as the orders of
    /// `atomic_compare_exchange`: one of the ways through it.
    #[inline]
    pub fn least(&self) -> u32 {
        self.cost / ((self.picks >> 16) + 1)
    }
}
crate::plain! {
    Packed { n sret ret ncalls max_args ndrops def flags flat lines pad }
}
/// Room for what stays, in words, that one thread fills.
#[derive(Default)]
pub struct Shelf(&'static mut [u64]);
impl Shelf {
    pub fn new(room: &'static mut [u64]) -> Shelf {
        Shelf(room)
    }
    fn take(&mut self, words: usize) -> &'static mut [u64] {
        let (taken, rest) = std::mem::take(&mut self.0).split_at_mut(words);
        self.0 = rest;
        taken
    }
    /// A copy of this list there.
    #[inline]
    fn list<T: Copy>(&mut self, l: &[T]) -> &'static [T] {
        const { assert!(std::mem::align_of::<T>() <= 8) };
        let to = self.take(words(l)).as_mut_ptr() as *mut T;
        // SAFETY: so many words are there for it alone, and are aligned to 8.
        unsafe {
            std::ptr::copy_nonoverlapping(l.as_ptr(), to, l.len());
            std::slice::from_raw_parts(to, l.len())
        }
    }
    pub fn one<T: Copy>(&mut self, x: T) -> &'static T {
        &self.list(&[x])[0]
    }
}
#[inline]
fn words<T>(v: &[T]) -> usize {
    std::mem::size_of_val(v).div_ceil(8)
}
/// What an instance has of its own (see `Kept`); reused between instances.
#[derive(Default)]
pub struct Own {
    ltres: Vec<Ty>,
    params: Vec<u32>,
}
impl Body {
    /// Without checks for overflow?
    #[inline]
    pub fn nochk(&self, g: &crate::glob::G) -> bool {
        use crate::pre::*;
        self.lib & NOCHK != 0 || g.opt.has(crate::opt::WRAP) && self.lib & CHECKED == 0
    }
    /// Replaces inferred types by what they are, and moves every type that depends on generic parameters to a new
    /// `ltres`, one entry per distinct type. So an instance substitutes only what it needs.
    fn slot_types(&mut self, g: &crate::glob::G) {
        use crate::glob::{mods, res, Len, Ty};
        let old = std::mem::take(&mut self.ltres);
        let mut new = std::mem::take(&mut self.slots);
        new.clear();
        let mut memo = [(t::UNIT, 0u32); 32]; // direct-mapped: type -> its entry
        let mut slot = |t: &mut Ty| {
            if *t == Ty::NONE {
                return;
            }
            if t.is_local() {
                *t = res(g, &old, *t);
            }
            // Unresolved is fine where it does not matter.
            if !t.is_local() && !g.hasp(*t) {
                return;
            }
            let b = *t;
            let m = &mut memo[(b.bits() & 31) as usize];
            if m.0 != b {
                *m = (
                    b,
                    new.iter().position(|x| *x == b).unwrap_or_else(|| {
                        new.push(b);
                        new.len() - 1
                    }) as u32,
                );
            }
            // What kind of pointer it is can be asked of the number as before.
            *t = Ty::local_like(m.1, b);
        };
        for i in &mut self.insts {
            slot(&mut i.ty);
            if i.op().has_type_in_b() {
                let mut t = Ty::of_bits(i.b);
                slot(&mut t);
                i.b = t.bits();
            }
            if i.op() == op::CALLG {
                let x = i.b as usize;
                let n = (self.extra[x] & NARGS) as usize;
                for x in &mut self.extra[x + 2 + n..x + 2 + 2 * n] {
                    let mut t = Ty::of_bits(*x);
                    slot(&mut t);
                    *x = t.bits();
                }
            }
            if i.op() == op::FILL {
                let n = &mut self.extra[i.a as usize + 3];
                if let Some(mut t) = Len::of_bits(*n).ty() {
                    slot(&mut t);
                    *n = Len::of_ty(t).bits();
                }
            }
        }
        slot(&mut self.ret);
        for l in &mut self.locals {
            slot(&mut l.ty);
        }
        for p in &mut self.paths {
            slot(&mut p.ty);
        }
        for n in &mut self.nodes {
            slot(&mut n.ty);
        }
        for x in &mut self.notes.into {
            slot(&mut x.ty);
        }
        for c in &mut self.gcalls {
            let mut t = g.intern_tuple(&self.gargs[c.1 as usize..(c.1 + c.2) as usize]);
            slot(&mut t);
            *c = (c.0, t.bits(), TUPLE);
        }
        (self.ltres, self.slots) = (new, old);
    }
    /// For the body of a closure, whose inferred types are in the table of the fn it is in: makes all types global.
    pub fn settle(&mut self, g: &crate::glob::G) {
        use crate::glob::{res, Len};
        let lt = std::mem::take(&mut self.ltres);
        let f = |t: &mut Ty| {
            if t.is_local() && *t != Ty::NONE {
                *t = res(g, &lt, *t);
            }
        };
        for i in &mut self.insts {
            f(&mut i.ty);
            if i.op().has_type_in_b() {
                let mut t = Ty::of_bits(i.b);
                f(&mut t);
                i.b = t.bits();
            }
            if i.op() == op::CALLG {
                let x = i.b as usize;
                let n = (self.extra[x] & NARGS) as usize;
                for x in &mut self.extra[x + 2 + n..x + 2 + 2 * n] {
                    let mut t = Ty::of_bits(*x);
                    f(&mut t);
                    *x = t.bits();
                }
            }
            if i.op() == op::FILL {
                let n = &mut self.extra[i.a as usize + 3];
                if let Some(mut t) = Len::of_bits(*n).ty() {
                    f(&mut t);
                    *n = Len::of_ty(t).bits();
                }
            }
        }
        f(&mut self.ret);
        for l in &mut self.locals {
            f(&mut l.ty);
        }
        for p in &mut self.paths {
            f(&mut p.ty);
        }
        for n in &mut self.nodes {
            f(&mut n.ty);
        }
        self.ltres = lt;
    }
    pub fn keep(&mut self, g: &crate::glob::G) -> &'static Kept {
        self.slot_types(g);
        self.store(g)
    }
    pub fn store(&mut self, g: &crate::glob::G) -> &'static Kept {
        let head = std::mem::size_of::<Kept>() / 8;
        let n = head
            + words(&self.insts)
            + words(&self.extra)
            + words(&self.locals)
            + words(&self.labels)
            + words(&self.loops)
            + words(&self.bigs)
            + words(&self.params)
            + words(&self.ltres)
            + words(&self.bigcross)
            + words(&self.gcalls)
            + words(&self.paths)
            + words(&self.hops)
            + words(&self.at)
            + words(&self.due)
            + words(&self.nodes)
            + words(&self.open.borrow());
        // Each thread fills a part of its own, so that their page faults do not meet.
        const PART: usize = 16 << 10;
        // In which arena, for which compilation: a thread may go from one to another.
        thread_local!(static ROOM: std::cell::RefCell<(usize, Shelf)> = const {
            std::cell::RefCell::new((0, Shelf(&mut [])))
        });
        let whose = if g.win.no == 0 { g.id } else { usize::MAX };
        ROOM.with_borrow_mut(|(of, shelf)| {
            if *of != whose || shelf.0.len() < n {
                let n = n.max(PART);
                let room = g.arena.room(n);
                crate::memory::soon_written(bytes(room));
                (*of, *shelf) = (whose, Shelf(room));
            }
            self.put_on(shelf)
        })
    }
    fn put_on(&self, p: &mut Shelf) -> &'static Kept {
        let r = Kept {
            insts: p.list(&self.insts),
            extra: p.list(&self.extra),
            locals: p.list(&self.locals),
            labels: p.list(&self.labels),
            loops: p.list(&self.loops),
            bigs: p.list(&self.bigs),
            params: p.list(&self.params),
            ltres: p.list(&self.ltres),
            bigcross: p.list(&self.bigcross),
            gcalls: p.list(&self.gcalls),
            gargs: &[],
            paths: p.list(&self.paths),
            hops: p.list(&self.hops),
            at: p.list(&self.at),
            notes: if self.notes.lines.is_empty() {
                &NO_NOTES
            } else {
                self.notes.kept()
            },
            due: p.list(&self.due),
            nodes: p.list(&self.nodes),
            open: p.list(&self.open.borrow()),
            ndrops: self.ndrops,
            sret: self.sret,
            ret: self.ret,
            ncalls: self.ncalls,
            max_args: self.max_args,
            unsorted: self.unsorted,
            deadb: self.deadb,
            cabi: self.cabi,
            win: self.win,
            track: self.track,
            stop: self.stop,
            def: self.def,
            lib: self.lib,
            late: self.late,
            stops: self.stops,
            info: self.info,
            frame: self.frame,
            cost: self.cost,
            picks: self.picks,
        };
        p.one(r)
    }
    pub fn clear(&mut self) {
        self.stops = false;
        self.outs.clear();
        if !self.far.jumps.is_empty() {
            self.far = Default::default();
        }
        self.insts.clear();
        self.extra.clear();
        self.locals.clear();
        self.labels.clear();
        self.loops.clear();
        self.bigs.clear();
        self.params.clear();
        self.bigcross.clear();
        self.gcalls.clear();
        self.gargs.clear();
        self.hops.clear();
        self.at.clear();
        self.notes.lines.clear();
        self.notes.into.clear();
        self.due.clear();
        self.nodes.clear();
        self.open.get_mut().clear();
        if self.ndrops != 0 || !self.paths.is_empty() {
            self.paths.clear();
            self.lroot.clear();
            self.ndrops = 0;
        }
        self.shared.clear();
        self.arrs.clear();
        self.sret = NOREF;
        self.ret = t::UNIT;
        self.ncalls = 0;
        self.unsorted = false;
        self.deadb = false;
        (self.cabi, self.win) = (false, false);
        self.track = false;
        self.stop = 0;
        self.def = 0;
        self.lib = 0;
        self.max_args = 0;
        self.labels.push(Lab { refs: 0, alias: 0 });
        self.loops.push(LoopRange { start: 0, end: 0, calls: 0 });
    }
    /// Forgets the instructions from `n` on.
    #[inline]
    pub fn ir(&self) -> Ir<'_> {
        Ir {
            insts: &self.insts,
            extra: &self.extra,
            locals: &self.locals,
            labels: &self.labels,
            loops: &self.loops,
            bigs: &self.bigs,
            params: &self.params,
            ltres: &self.ltres,
            bigcross: &self.bigcross,
            gcalls: &self.gcalls,
            gargs: &self.gargs,
            paths: &self.paths,
            hops: &self.hops,
            at: &self.at,
            notes: &self.notes,
            due: &self.due,
            nodes: &self.nodes,
            open: &[],
            ndrops: self.ndrops,
            sret: self.sret,
            ret: self.ret,
            ncalls: self.ncalls,
            max_args: self.max_args,
            unsorted: self.unsorted,
            deadb: self.deadb,
            cabi: self.cabi,
            win: self.win,
            track: self.track,
            stop: self.stop,
            def: self.def,
            lib: self.lib,
            late: self.late,
            stops: self.stops,
            info: self.info,
            frame: self.frame,
            cost: self.cost,
            picks: self.picks,
        }
    }
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> {
        cval(&self.bigs, r)
    }
}
/// The mark that all instances have whose code is for a crate with other checks for overflow than the program. One with
/// `NOCHK` still has none, but can take in what has them.
fn other_overflow(g: &crate::glob::G) -> u8 {
    if !crate::pre::other().overflow {
        0
    } else if g.checks_overflow() {
        crate::pre::CHECKED
    } else {
        crate::pre::NOCHK
    }
}
/// How a `Kept` lies in an image: how long its lists are, and the rest of it. The lists follow, in this order, each
/// from a new word on.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Packed {
    n: [u32; 16],
    sret: u32,
    ret: Ty,
    ncalls: u32,
    max_args: u32,
    ndrops: u32,
    def: u32,
    // one bit each, `lib` from bit 8 on, `stop` from bit 16 on
    flags: u32,
    // how far before it the one with small callees in it is (`flat.rs`), or 0
    flat: u32,
    // where `lines` and `into` are in a list of their own, which only `-g` reads, or 0
    lines: u32,
    pad: u32,
}
impl Ir<'_> {
    /// `st` is what is left of a value, see `DF_OPEN`: paths from the root down with their states. The parts of path
    /// `q` of it: field and place in `st`, in the order of the fields.
    pub fn parts_of(&self, st: &[(u32, u32)], q: usize) -> Vec<(u32, usize)> {
        let par = |k: usize| self.paths[st[k].0 as usize].par;
        // They come right behind it.
        if q + 1 == st.len() || par(q + 1) != st[q].0 {
            return vec![];
        }
        let mut l: Vec<_> = (q + 1..st.len())
            .filter(|&k| par(k) == st[q].0)
            .map(|k| (self.paths[st[k].0 as usize].fld, k))
            .collect();
        l.sort();
        l
    }
    /// Without checks for overflow?
    #[inline]
    pub fn nochk(&self, g: &crate::glob::G) -> bool {
        use crate::pre::*;
        self.lib & NOCHK != 0 || g.opt.has(crate::opt::WRAP) && self.lib & CHECKED == 0
    }
    /// Appends it to `out`, for an image. The place where it is.
    pub fn pack(&self, out: &mut Vec<u64>, told: &mut Vec<u64>, flat: u32) -> u32 {
        fn put<T: Plain>(out: &mut Vec<u64>, l: &[T]) -> u32 {
            const { assert!(std::mem::align_of::<T>() <= 8) };
            let (whole, rest) = bytes(l).as_chunks::<8>();
            out.extend(whole.iter().map(|w| u64::from_le_bytes(*w)));
            if !rest.is_empty() {
                let mut last = [0; 8];
                last[..rest.len()].copy_from_slice(rest);
                out.push(u64::from_le_bytes(last));
            }
            l.len() as u32
        }
        const HEAD: usize = std::mem::size_of::<Packed>() / 8;
        // Every field is named, so that a new one is not forgotten.
        let Ir {
            insts,
            extra,
            locals,
            labels,
            loops,
            bigs,
            params,
            ltres,
            bigcross,
            gcalls,
            gargs: _,
            paths,
            hops,
            at,
            notes,
            due,
            nodes,
            open,
            sret,
            ret,
            ncalls,
            max_args,
            ndrops,
            unsorted,
            deadb,
            cabi,
            win,
            track,
            stop,
            def,
            lib,
            late,
            stops,
            // only of finished bodies, which are not kept
            info: _,
            frame: _,
            cost: _,
            picks: _,
        } = *self;
        let start = out.len();
        out.resize(start + HEAD, 0);
        let flags = unsorted as u32
            | (deadb as u32) << 1
            | (cabi as u32) << 2
            | (track as u32) << 3
            | (late as u32) << 4
            | (stops as u32) << 5
            | (win as u32) << 6
            | (stop as u32) << 16
            | (lib as u32) << 8;
        let mut h = Packed {
            sret,
            ret,
            ncalls,
            max_args,
            ndrops,
            def,
            flags,
            flat: if flat != 0 { start as u32 - flat } else { 0 },
            lines: 0,
            pad: 0,
            n: [0; 16],
        };
        if !notes.lines.is_empty() {
            h.lines = told.len() as u32;
            told.push((notes.lines.len() as u64) << 32 | notes.into.len() as u64);
            put(told, &notes.lines);
            put(told, &notes.into);
        }
        h.n[0] = put(out, insts);
        h.n[1] = put(out, extra);
        h.n[2] = put(out, locals);
        h.n[3] = put(out, labels);
        h.n[4] = put(out, loops);
        h.n[5] = put(out, bigs);
        h.n[6] = put(out, params);
        h.n[7] = put(out, ltres);
        h.n[8] = put(out, bigcross);
        h.n[9] = put(out, gcalls);
        h.n[10] = put(out, paths);
        h.n[11] = put(out, hops);
        h.n[12] = put(out, at);
        h.n[13] = put(out, open);
        h.n[14] = put(out, due);
        h.n[15] = put(out, nodes);
        for (to, word) in out[start..start + HEAD].iter_mut().zip(bytes_of(&h).as_chunks::<8>().0) {
            *to = u64::from_le_bytes(*word);
        }
        start as u32
    }
    /// See `Packed::flat`.
    pub fn flat_of(b: &[u64]) -> usize {
        read::<Packed>(bytes(b)).flat as usize
    }
    /// The one that `pack` has put at the beginning of `b`.
    pub fn unpack(b: &'static [u64], told: Option<&'static [u64]>) -> Kept {
        fn get<T: Plain>(b: &mut &'static [u64], n: u32) -> &'static [T] {
            let l = list(&bytes(b)[..n as usize * std::mem::size_of::<T>()]);
            *b = &b[words(l)..];
            l
        }
        let h: Packed = read(bytes(b));
        let (mut b, n) = (&b[std::mem::size_of::<Packed>() / 8..], h.n);
        let notes: &'static Notes = match told {
            Some(l) if h.lines != 0 => {
                let mut l = &l[h.lines as usize..];
                let n = l[0];
                l = &l[1..];
                let lines = get(&mut l, (n >> 32) as u32);
                Box::leak(Box::new(Notes { lines: lines.to_vec(), into: get(&mut l, n as u32).to_vec() }))
            }
            _ => &NO_NOTES,
        };
        let b = &mut b;
        Kept {
            insts: get(b, n[0]),
            extra: get(b, n[1]),
            locals: get(b, n[2]),
            labels: get(b, n[3]),
            loops: get(b, n[4]),
            bigs: get(b, n[5]),
            params: get(b, n[6]),
            ltres: get(b, n[7]),
            bigcross: get(b, n[8]),
            gcalls: get(b, n[9]),
            gargs: &[],
            paths: get(b, n[10]),
            hops: get(b, n[11]),
            at: get(b, n[12]),
            notes,
            open: get(b, n[13]),
            due: get(b, n[14]),
            nodes: get(b, n[15]),
            sret: h.sret,
            ret: h.ret,
            ncalls: h.ncalls,
            max_args: h.max_args,
            ndrops: h.ndrops,
            def: h.def,
            unsorted: h.flags & 1 != 0,
            deadb: h.flags & 2 != 0,
            cabi: h.flags & 4 != 0,
            win: h.flags & 64 != 0,
            track: h.flags & 8 != 0,
            late: h.flags & 16 != 0,
            stops: h.flags & 32 != 0,
            info: 0,
            frame: 0,
            cost: 0,
            picks: 0,
            stop: (h.flags >> 16) as u8,
            lib: (h.flags >> 8) as u8,
        }
    }
}
#[inline]
fn cval(bigs: &[i64], r: Ref) -> Option<i64> {
    match rk(r) {
        IMM => Some(((r << 3) as i32 >> 3) as i64),
        BIG => Some(bigs[ri(r)]),
        _ => None,
    }
}
impl<'a> Ir<'a> {
    /// Prints the body, for looking at what is made (env `DUMP`).
    #[cold]
    pub fn dump(&self, g: &crate::glob::G, name: &str) {
        use crate::glob::{res, Tk};
        let _ = |t: Tk| t;
        let r = |r: Ref| {
            if r == NOREF {
                "-".to_string()
            } else {
                match rk(r) {
                    TMP => format!("%{}", ri(r)),
                    LOC => format!("l{}", ri(r)),
                    IMM | BIG => format!("{}", self.cval(r).unwrap()),
                    ADDR => format!("&l{}", ri(r)),
                    _ => format!("obj{}", ri(r)),
                }
            }
        };
        let ty = |t: Ty| {
            if t == Ty::NONE {
                "?".into()
            } else {
                // Of a closure whose fn is still read there are none.
                let is_open = t.is_local() && t.local_number() as usize >= self.ltres.len();
                let t = if is_open { t } else { res(g, self.ltres, t) };
                if t.is_local() {
                    format!("?{:x}", t.bits())
                } else {
                    g.tyname(t)
                }
            }
        };
        let mut s = format!("fn {name} -> {} params {:?} sret {}\n", ty(self.ret), self.params, r(self.sret));
        for (i, l) in self.locals.iter().enumerate() {
            s += &format!("  l{i}: {} {}..{} w{} f{}\n", ty(l.ty), l.start, l.end as i32, l.weight, l.flags);
        }
        for (i, x) in self.insts.iter().enumerate() {
            let n = format!("{:?}", x.op());
            s += &format!("  %{i} {n}.{} {}", x.uses, ty(x.ty));
            s += &match x.op() {
                op::CALL | op::CALLG => {
                    let e = &self.extra[x.b as usize..];
                    let k = (e[0] & NARGS) as usize;
                    let f = if x.a & GENF != 0 {
                        let c = self.gcalls[(x.a & !GENF) as usize];
                        format!(
                            "{}<{}>",
                            if c.0.is_closure() {
                                "closure".into()
                            } else {
                                g.name(g.fns[c.0.expect_fn()].name).to_string()
                            },
                            if c.2 == TUPLE {
                                ty(Ty::of_bits(c.1))
                            } else {
                                self.gargs[c.1 as usize..(c.1 + c.2) as usize]
                                    .iter()
                                    .map(|t| ty(*t))
                                    .collect::<Vec<_>>()
                                    .join(",")
                            }
                        )
                    } else {
                        g.name(g.fns[crate::keys::FnId::at(x.a)].name).to_string()
                    };
                    format!(
                        " {f}({}) sret {}{}",
                        e[2..2 + k]
                            .iter()
                            .enumerate()
                            .map(|(j, a)| if x.op() == op::CALLG && e[2 + k + j] != u32::MAX {
                                format!("{}:{}", r(*a), ty(Ty::of_bits(e[2 + k + j])))
                            } else {
                                r(*a)
                            })
                            .collect::<Vec<_>>()
                            .join(", "),
                        r(e[1]),
                        if e[0] & GRET != 0 { " gret" } else { "" }
                    )
                }
                op::LABEL | op::JMP => format!(" L{}", x.a),
                op::BRT | op::BRF => format!(" {} L{}", r(x.a), x.b),
                op::WHEN => format!(" {}", r(x.a)),
                op::LOAD => format!(" [{} + {}]", r(x.a), x.b),
                op::STORE => format!(" [{} + {}] = {}", r(x.a), x.offset(), r(x.b)),
                op::PADD => format!(" {} + {}", r(x.a), x.b),
                op::ISVAR | op::DISC | op::SETVAR => format!(" {} v{}", r(x.a), x.b),
                op::FIELD => format!(" {} .{}", r(x.a), x.b),
                op::CAST => format!(" {} from {}", r(x.a), ty(Ty::of_bits(x.b))),
                op::SET => format!(" l{} = {}", x.a, r(x.b)),
                op::COPY => {
                    let e = &self.extra[x.a as usize..];
                    format!(" [{} + {}] = [{} + {}]", r(e[0]), e[1], r(e[2]), e[3])
                }
                op::RET | op::RETG => format!(" {} {}", r(x.a), r(x.b)),
                _ if matches!(x.op(), op::binary!()) || x.op() == op::ELEM || matches!(x.op(), op::check!()) => {
                    format!(" {} {}", r(x.a), r(x.b))
                }
                _ => format!(" {:x} {:x}", x.a, x.b),
            };
            if x.x != Mode::NONE && x.op() != op::STORE {
                s += &format!("   x{:x}", x.x.bits());
            }
            s += "\n";
        }
        eprint!("{s}");
    }
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> {
        cval(self.bigs, r)
    }
    /// Is `r` surely below `n`, a power of two: the outcome of an `&` with a constant below it?
    pub fn below(&self, r: Ref, n: u32) -> bool {
        rk(r) == TMP && r != NOREF && {
            let i = self.insts[ri(r)];
            i.op() == op::AND && self.cval(i.b).is_some_and(|v| (0..n as i64).contains(&v))
        }
    }
    /// Evaluates what follows a `Note::DeadBranch`: that may fail.
    #[cold]
    #[inline(never)]
    pub fn required(&self, g: &crate::glob::G) {
        if g.strict.peek() {
            crate::mention::note(g, self);
        }
        let mut on = false;
        for i in self.insts {
            match i.op() {
                op::NOP if i.note() == Note::DeadBranch => on = true,
                op::LABEL | op::JMP | op::RET | op::RETG | op::TRAP => on = false,
                op::ACONST | op::ACADDR if on => {
                    crate::ceval::inst(
                        g,
                        crate::keys::ConstId::at(i.a),
                        crate::glob::res(g, self.ltres, Ty::of_bits(i.b)),
                    );
                }
                _ => {}
            }
        }
    }
    /// Is there anything to drop, given what its types are?
    #[inline(never)]
    pub fn drops(&self, g: &crate::glob::G) -> bool {
        self.insts
            .iter()
            .any(|i| i.op() == op::DROP && g.needs_drop(crate::glob::res(g, self.ltres, i.ty)))
    }
    /// The instance that `instance` has put in `own`, but for the number of calls.
    pub fn with<'b>(&self, own: &'b Own) -> Ir<'b>
    where
        'a: 'b,
    {
        Ir { ltres: &own.ltres, params: &own.params, ..*self }
    }
    /// The instance of this generic body for `args`. All types that depend on parameters sit in `ltres` (see `keep`),
    /// so nothing else needs a look: codegen resolves them as it does inferred types.
    pub fn instance(&self, g: &crate::glob::G, targs: Ty, own: &'a mut Own) -> Ir<'a> {
        use crate::glob::{mods, res, Tk};
        let a = g.all_of(targs);
        let args = g.list(a);
        // Passing on all of one's own arguments is common: the other methods of an impl.
        let own_args = |t| g.canon(t) && matches!(g.itself(t), Some(Tk::Tuple(k)) if k.len() == a.len());
        own.ltres.clear();
        own.params.clear();
        for &t in self.ltres {
            own.ltres.push(if t.is_local() {
                t
            } else if own_args(t) {
                targs
            } else {
                g.subst(t, args)
            });
        }
        let b = Ir { ltres: &own.ltres, lib: self.lib | other_overflow(g), ..*self };
        for &p in self.params {
            if p >> 30 != PM_PTR {
                own.params.push(p);
                continue;
            }
            let l = p & !PARAMT;
            let t = g.inner(res(g, b.ltres, b.locals[l as usize].ty));
            let y = g.layout(t);
            if mods(t) != 0 && g.is_fat(t) {
                own.params.extend([l | PM_LO << 30, l | PM_HI << 30]);
            } else if y.kind != 0 {
                own.params.push(l | PM_LO << 30);
            } else if !g.is_unit(t) {
                own.params.push(l | PM_PTR << 30);
            }
        }
        // If nothing it drops needs that, and it calls nothing else, it is a leaf.
        let still = self.ndrops != 0 && self.ndrops == self.ncalls && !b.drops(g);
        Ir { params: &own.params, ncalls: if still { 0 } else { b.ncalls }, ..b }
    }
}
/// Truncates `v` to scalar kind `k` and re-extends: the canonical constant form.
#[inline]
pub fn wrap(v: i64, k: u8) -> i64 {
    let sh = 64 - (8 << (k & 3));
    if k & 4 != 0 {
        v << sh >> sh
    } else {
        ((v as u64) << sh >> sh) as i64
    }
}
/// The bits of a float. Arithmetic makes one NaN only: which one is up to the machine, and the output must not depend
/// on the host.
pub fn bits(v: f64, k: u8) -> i64 {
    if k == KF16 {
        return crate::fx::soft::half_of(v);
    }
    (if k == KF32 {
        (if v.is_nan() { f32::NAN } else { v as f32 }).to_bits() as u64
    } else {
        if v.is_nan() { f64::NAN } else { v }.to_bits()
    }) as i64
}
fn value(v: i64, k: u8) -> f64 {
    if k == KF16 {
        crate::fx::soft::half(v)
    } else if k == KF32 {
        f32::from_bits(v as u32) as f64
    } else {
        f64::from_bits(v as u64)
    }
}
/// Folds an operation on floats. That of `f32` may be done in `f64` and rounded once more: for these five that is
/// exact.
#[cold]
fn ffold(o: Op, a: i64, b: i64, k: u8) -> Option<i64> {
    let (x, y) = (value(a, k), value(b, k));
    let r = match o {
        op::MUL => x * y,
        op::ADD => x + y,
        op::SUB => x - y,
        op::DIV => x / y,
        op::REM => x % y,
        op::EQ => return Some((x == y) as i64),
        op::NE => return Some((x != y) as i64),
        op::LT => return Some((x < y) as i64),
        op::GT => return Some((x > y) as i64),
        op::LE => return Some((x <= y) as i64),
        op::GE => return Some((x >= y) as i64),
        _ => return None,
    };
    Some(bits(r, k))
}
/// `v`, of kind `from`, as kind `to`.
pub fn fcast(v: i64, from: u8, to: u8) -> i64 {
    if (from | to) & FL == 0 {
        return wrap(v, to);
    }
    if from & FL == 0 {
        return if to == KF32 {
            (if from & 4 != 0 { v as f32 } else { v as u64 as f32 }).to_bits() as i64
        } else {
            bits(if from & 4 != 0 { v as f64 } else { v as u64 as f64 }, to)
        };
    }
    let x = value(v, from);
    if to & FL != 0 {
        return bits(x, to);
    }
    match to & 7 {
        0 => x as u8 as i64,
        1 => x as u16 as i64,
        2 => x as u32 as i64,
        3 => x as u64 as i64,
        4 => x as i8 as i64,
        5 => x as i16 as i64,
        6 => x as i32 as i64,
        _ => x as i64,
    }
}
/// Why `fold` gives nothing for these operands of type `ty`, in the words of rustc.
#[cold]
pub fn unfolded(o: Op, a: i64, b: i64, k: u8, ty: &str) -> String {
    let signed = k & 4 != 0;
    let bits = 8u32 << (k & 3);
    let value = |v: i64| {
        let v = if signed {
            v as i128
        } else {
            v as u64 as i128 & ((1i128 << bits) - 1)
        };
        let (min, max) = if signed {
            (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1)
        } else {
            (0, (1i128 << bits) - 1)
        };
        if v == max {
            format!("`{ty}::MAX`")
        } else if signed && v == min {
            format!("`{ty}::MIN`")
        } else {
            format!("`{v}_{ty}`")
        }
    };
    let is_negated = o == op::NEG || o == op::SUB && signed && a == 0 && b < 0;
    failure(o, b == 0, is_negated, (value(a), value(b)), b)
}
/// Why operation `o` of `x` and `y` fails. `by_zero`: `y` is 0. `shift`: how far is shifted, if it is.
#[cold]
fn failure(o: Op, by_zero: bool, is_negated: bool, (x, y): (String, String), shift: i64) -> String {
    match o {
        op::DIV if by_zero => format!("attempt to divide {x} by zero"),
        op::REM if by_zero => format!("attempt to calculate the remainder of {x} with a divisor of zero"),
        op::NEG => format!("attempt to negate {x}, which would overflow"),
        _ if is_negated => format!("attempt to negate {y}, which would overflow"),
        op::SHL => format!("attempt to shift left by `{shift}`, which would overflow"),
        op::SHR => format!("attempt to shift right by `{shift}`, which would overflow"),
        _ => {
            let sign = match o {
                op::MUL => "*",
                op::ADD => "+",
                op::SUB => "-",
                op::DIV => "/",
                op::REM => "%",
                _ => return "constant evaluation overflows or panics".into(),
            };
            format!("attempt to compute `{} {sign} {}`, which would overflow", x.trim_matches('`'), y.trim_matches('`'))
        }
    }
}
/// Folds a checked integer operation, or one on floats; None if it would panic.
pub fn fold(o: Op, a: i64, b: i64, k: u8) -> Option<i64> {
    if k & FL != 0 {
        return ffold(o, a, b, k);
    }
    let ext = |v: i64| if k & 4 != 0 { v as i128 } else { v as u64 as i128 };
    let (x, y) = (ext(a), ext(b));
    let bits = 8i64 << (k & 3);
    let r = match o {
        op::MUL => x * y,
        op::ADD => x + y,
        op::SUB => x - y,
        op::DIV => x.checked_div(y)?,
        op::REM => {
            if y == 0 || (y == -1 && x == -(1i128 << (bits - 1))) {
                return None;
            }
            x % y
        }
        op::SHL | op::SHR => {
            if !(0..bits).contains(&b) {
                return None;
            }
            return Some(if o == op::SHL {
                wrap(a.wrapping_shl(b as u32), k)
            } else {
                wrap((x >> b) as i64, k)
            });
        }
        op::AND => return Some(a & b),
        op::OR => return Some(a | b),
        op::XOR => return Some(a ^ b),
        op::WMUL => return Some(wrap(a.wrapping_mul(b), k)),
        op::WADD => return Some(wrap(a.wrapping_add(b), k)),
        op::WSUB => return Some(wrap(a.wrapping_sub(b), k)),
        op::EQ => (x == y) as i128,
        op::NE => (x != y) as i128,
        op::LT => (x < y) as i128,
        op::GT => (x > y) as i128,
        op::LE => (x <= y) as i128,
        op::GE => (x >= y) as i128,
        _ => return None,
    };
    if o.is_comparison() {
        return Some(r as i64);
    }
    let v = r as i64;
    if ext(wrap(v, k)) == r {
        Some(v)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_body() -> Body {
        let mut b = Body {
            bigs: vec![1 << 40, 7],
            params: vec![3, 4],
            sret: 5,
            stop: 2,
            late: true,
            ..Body::default()
        };
        b.hops.push((1, 2));
        b
    }
    #[test]
    fn it_lies_in_an_image_as_it_is() {
        let (mut out, mut told) = (vec![], vec![]);
        let (body, open) = (a_body(), [Ty::at(9)]);
        let at = Ir { open: &open, ..body.ir() }.pack(&mut out, &mut told, 0) as usize;
        let k = Ir::unpack(&out.leak()[at..], None);
        assert_eq!(
            (k.bigs, k.params, k.open, k.hops),
            (&[1 << 40, 7][..], &[3, 4][..], &[Ty::at(9)][..], &[(1, 2)][..])
        );
        assert_eq!((k.sret, k.stop, k.late), (5, 2, true));
    }
}

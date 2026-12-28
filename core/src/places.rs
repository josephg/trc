//! What a panic says, and where. The code of a check that fails only calls the panic routine (`cg::RPANIC`): the
//! address behind that call finds the message and the place in a table, which is all that both cost. It is made here;
//! `rt_report` of core/src/lib/routines.rs reads it. Design: docs/design/panics.md.
use crate::plain::Written;
use crate::{glob::*, ir::*, load::File};

/// Kinds of messages. Up to `EXPLICIT` they are in `TEXTS`, from `INDEX` on with operands.
pub mod pn {
    /// By the operator.
    pub const OP: u32 = 0;
    pub const ADD: u32 = 1;
    pub const SUB: u32 = 2;
    pub const MUL: u32 = 3;
    pub const NEG: u32 = 4;
    pub const SHL: u32 = 5;
    pub const SHR: u32 = 6;
    /// `ZERO` more: by zero.
    pub const DIV: u32 = 7;
    pub const REM: u32 = 8;
    pub const ZERO: u32 = 2;
    pub const EXPLICIT: u32 = 11;
    pub const INDEX: u32 = 12;
    pub const END: u32 = 13;
    pub const START: u32 = 14;
    pub const ORDER: u32 = 15;
    /// The text stands there: all of it | what `assert!` was given.
    pub const TEXT: u32 = 18;
    pub const COND: u32 = 19;
    /// See `ubchk.rs`: these end the program, and nobody can catch them. The operands of `ALIGN` are the address,
    /// rotated right by the lowest bits, which have to be 0, and 1 less, which makes the largest number of null; and
    /// the largest that it may be: this is even, or 1 more and odd if it was to be a reference.
    pub const NULL: u32 = 20;
    pub const NULLREF: u32 = 21;
    pub const ALIGN: u32 = 22;
    pub const ENUM: u32 = 23;
    /// No panic: a call of a fn with `#[track_caller]`, whose panics tell this place.
    pub const CALL: u32 = 24;
    /// The same if that is what the fn turns out to be: it is known by its trait. Not in the table.
    pub const MAY: u32 = 25;
    /// In place of a type: the operand is told in hexadecimal | those of `ALIGN`.
    pub const HEX: u32 = 64;
    pub const ROT: u32 = 65;
}
/// With a kind: although the fn has `#[track_caller]`, this tells its own place and not that of its caller, as it is
/// from a fn without that was taken in.
pub const HERE: u32 = 1 << 8;
/// By kind: with the operands in place of the bytes 1 and 2; then the other parts of the message.
const TEXTS: [&str; 31] = [
    "",
    "attempt to add with overflow",
    "attempt to subtract with overflow",
    "attempt to multiply with overflow",
    "attempt to negate with overflow",
    "attempt to shift left with overflow",
    "attempt to shift right with overflow",
    "attempt to divide with overflow",
    "attempt to calculate the remainder with overflow",
    "attempt to divide by zero",
    "attempt to calculate the remainder with a divisor of zero",
    "explicit panic",
    "index out of bounds: the len is \x02 but the index is \x01",
    "range end index \x01 out of range for slice of length \x02",
    "range start index \x01 out of range for slice of length \x02",
    "slice index starts at \x01 but ends at \x02",
    "",
    "",
    "",
    "assertion failed: ",
    "null pointer dereference occurred",
    "null reference produced",
    "misaligned pointer dereference: address must be a multiple of 0x\x02 but is 0x\x01",
    "trying to construct an enum from an invalid value 0x\x01",
    "",
    "",
    "\nthread 'main' panicked at ",
    ":\n",
    "\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n",
    "\nthread panicked while processing panic. aborting.\n",
    "thread caused non-unwinding panic. aborting.\n",
];

/// Where an operand of a check is when it fails.
#[derive(Clone, Copy, PartialEq)]
pub enum Opnd {
    No,
    Reg(u32),
    Imm(i64),
    Slot(i32),
}
/// A call of the panic routine, or of a fn that wants to know its caller. `i`: the instruction, `BY0` if it is the
/// check for zero.
#[derive(Clone, Copy)]
pub struct Site {
    pub at: u32,
    pub i: u32,
    pub x: Opnd,
    pub y: Opnd,
}
pub const BY0: u32 = 1 << 31;
/// Code from `at` on, whose records are from `rec` on.
#[derive(Clone, Copy)]
struct Part {
    at: u32,
    rec: u32,
    file: u32,
    flags: u32,
}
crate::plain! {
    Part { at rec file flags }
}
/// The place is that of the caller | and the fn, which calls nothing, has pushed the address behind the call | a
/// routine | one that only overflows.
const TRACK: u32 = 1;
const LEAF: u32 = 2;
const ROUTINE: u32 = 4;
const OVER: u32 = 8;
/// Without records, so its file means nothing. Not in the table.
const BARE: u32 = 16;
/// The part of the table for what one thread compiles.
#[derive(Default)]
pub struct Sites {
    /// Of the fn being compiled.
    pub raw: Vec<Site>,
    rec: Written<u8>,
    parts: Written<Part>,
    /// Not looked for yet in those of an image.
    files: Vec<(Option<&'static File>, u32)>,
}

fn var(o: &mut Vec<u8>, mut v: u64) {
    while v > 127 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}
fn zig(v: i64) -> u64 {
    (v << 1 ^ v >> 63) as u64
}
fn opnd(o: &mut Vec<u8>, x: Opnd) {
    match x {
        Opnd::No => o.push(66),
        Opnd::Reg(r) => o.push(r as u8),
        Opnd::Slot(n) => {
            o.push(64);
            var(o, n as u64);
        }
        Opnd::Imm(v) => {
            o.push(65);
            var(o, v as u64);
        }
    }
}
/// The type argument `i` of `FCALL`, if `ins` calls a value that way.
fn value_called(g: &G, b: &Ir, ins: &Inst, i: usize) -> Option<Ty> {
    if ins.a & GENF == 0 {
        return None;
    }
    let (f, s, n) = b.gcalls[(ins.a & !GENF) as usize];
    if f != FCALL {
        return None;
    }
    if n == TUPLE {
        g.tuple_of(res(g, b.ltres, Ty::of_bits(s))).get(i).copied()
    } else {
        (i < n as usize).then(|| res(g, b.ltres, b.gargs[s as usize + i]))
    }
}
/// Is a `MAY` at instruction `ins`, which calls `target`, one that counts: does the fn ask for its caller?
pub fn is_asked(g: &G, b: &Ir, ins: &Inst, target: CodeRef) -> bool {
    if let Some(t) = value_called(g, b, ins, 0) {
        return g.asks_for_caller(t);
    }
    let instance = || target.as_instance().and_then(|i| g.told_of(i).as_fn());
    target.as_fn().or_else(instance).is_some_and(|f| g.fns[f].track)
}
/// The token whose place note `a` of instruction `ins` tells. For a call of a value that only this instance knows it
/// is that of a method of core, by the type of the value.
fn told_place(g: &G, b: &Ir, a: &At, ins: &Inst) -> u32 {
    if a.what() != pn::MAY {
        return a.tok;
    }
    let argument = |i| value_called(g, b, ins, i);
    match (argument(0), argument(2).and_then(CallBy::of_tag)) {
        (Some(t), Some(by)) if g.asks_for_caller(t) => g.place_of_method(t, by),
        _ => a.tok,
    }
}
impl Sites {
    /// The code of a fn, from `start` on, is there. `up`: how far above the stack pointer its return address is, or
    /// `None` if it was pushed right before the call.
    pub fn end(&mut self, g: &G, b: &Ir, start: u32, up: Option<u32>) {
        let mut raw = std::mem::take(&mut self.raw);
        let (mut cur, mut line, mut at) = (None, 0, start);
        for s in &raw {
            let Ok(a) = b.at.binary_search_by_key(&(s.i & !BY0), |a| a.i) else {
                continue;
            };
            let (a, ins) = (b.at[a], b.insts[(s.i & !BY0) as usize]);
            let q = g.srcpos(told_place(g, b, &a, &ins));
            let Some(c) = g.cut(q) else { continue };
            let file = self.file(c.file, q);
            let here = b.track && a.here();
            if here {
                // Only the address behind the call is in a part of its own: what else is called around it still asks
                // for the caller.
                if cur.is_none() {
                    self.rest(g, b, at, up);
                }
                self.parts.to_mut().push(Part {
                    at: s.at - 1,
                    rec: self.rec.len() as u32,
                    file: file as u32,
                    flags: 0,
                });
                (cur, line, at) = (None, 0, s.at - 1);
            } else if cur != Some(file) {
                self.parts.to_mut().push(Part {
                    at,
                    rec: self.rec.len() as u32,
                    file: file as u32,
                    flags: if !b.track {
                        0
                    } else if up.is_none() {
                        TRACK | LEAF
                    } else {
                        TRACK
                    },
                });
                line = if b.track { self.tracked(g, b, up) } else { 0 };
                cur = Some(file);
            }
            let (l, col) = g.place(q);
            var(self.rec.to_mut(), (s.at - at) as u64);
            let kind = match a.what() {
                pn::OP => op_kind(ins.op()) + if s.i & BY0 != 0 { pn::ZERO } else { 0 },
                pn::MAY => pn::CALL,
                k => k,
            };
            self.rec.to_mut().push(if kind == pn::COND { pn::TEXT } else { kind } as u8);
            var(self.rec.to_mut(), zig(l as i64 - line));
            var(self.rec.to_mut(), col as u64);
            (line, at) = (l as i64, s.at);
            match kind {
                pn::INDEX..=pn::ORDER => {
                    opnd(self.rec.to_mut(), s.x);
                    opnd(self.rec.to_mut(), s.y);
                }
                pn::ALIGN | pn::ENUM => {
                    opnd(self.rec.to_mut(), s.x);
                    opnd(self.rec.to_mut(), s.y);
                }
                pn::TEXT => {
                    let t = &g.ob(ins.a as usize).bytes;
                    var(self.rec.to_mut(), t.len() as u64);
                    self.rec.to_mut().extend(t);
                }
                // The whole message, as a text: it is what the panic has to carry, and has to stay.
                pn::COND => {
                    let mut t = TEXTS[pn::COND as usize].to_string();
                    g.write_text(ins.a, ins.b, &mut t);
                    var(self.rec.to_mut(), t.len() as u64);
                    self.rec.to_mut().extend(t.as_bytes());
                }
                _ => {}
            }
        }
        // What is called from there may be a fn whose panics tell the place of the caller of this one.
        if b.track && cur.is_none() {
            self.rest(g, b, at, up);
        }
        raw.clear();
        self.raw = raw;
    }
    /// From `at` on there are no records of a fn that tells the place of its caller.
    fn rest(&mut self, g: &G, b: &Ir, at: u32, up: Option<u32>) {
        let (file, flags) = g.cut(b.def).map_or((0, BARE), |c| (self.file(c.file, b.def) as u32, 0));
        self.parts.to_mut().push(Part {
            at,
            rec: self.rec.len() as u32,
            file,
            flags: flags | TRACK | if up.is_none() { LEAF } else { 0 },
        });
        self.tracked(g, b, up);
    }
    fn file(&mut self, f: &'static File, q: u32) -> usize {
        self.files
            .iter()
            .position(|x| x.0.is_some_and(|x| std::ptr::eq(x, f)))
            .unwrap_or_else(|| {
                self.files.push((Some(f), q));
                self.files.len() - 1
            })
    }
    /// What stands before the records of a fn that tells the place of its caller: `up`, and the place of the fn itself,
    /// which counts if it was called through a pointer: such calls have no record. It is taken to be in the file of the
    /// records. Gives its line.
    fn tracked(&mut self, g: &G, b: &Ir, up: Option<u32>) -> i64 {
        let (l, col) = if b.def == 0 { (0, 0) } else { g.place(b.def) };
        var(self.rec.to_mut(), up.unwrap_or(0) as u64);
        var(self.rec.to_mut(), l as u64);
        var(self.rec.to_mut(), col as u64);
        l as i64
    }
    /// Code that says nothing starts at `at`.
    #[inline]
    pub fn none(&mut self, at: u32) {
        if self.parts.last().is_some_and(|p| p.flags & TRACK != 0) {
            self.parts
                .to_mut()
                .push(Part { at, rec: self.rec.len() as u32, file: 0, flags: BARE });
        }
    }
    /// `up` of the fn that starts at `at`.
    pub fn up_of(&self, at: u32) -> u32 {
        let Some(p) = self.parts.iter().find(|p| p.at == at) else {
            return 0;
        };
        if p.flags & TRACK == 0 {
            return 0;
        }
        if p.flags & LEAF != 0 {
            return NONE;
        }
        let (mut v, mut s) = (0, 0);
        for b in &self.rec[p.rec as usize..] {
            v |= (*b as u32 & 127) << s;
            s += 7;
            if *b < 128 {
                break;
            }
        }
        v
    }
    /// Appends those of another, whose code begins at `at` now.
    pub fn absorb(&mut self, o: &Sites, at: u32) {
        let by: Vec<u32> = o.files.iter().map(|f| self.file(f.0.unwrap(), f.1) as u32).collect();
        let rec = self.rec.len() as u32;
        self.parts.to_mut().extend(o.parts.iter().map(|p| Part {
            at: p.at + at,
            rec: p.rec + rec,
            file: if p.flags & BARE != 0 {
                p.file
            } else {
                by[p.file as usize]
            },
            flags: p.flags,
        }));
        self.rec.to_mut().extend(&*o.rec);
    }
    pub fn count(&self) -> u32 {
        self.parts.len() as u32
    }
    /// For an image, and from one.
    pub fn raw(&self) -> (&[u8], &[u8], Vec<u32>) {
        (crate::pre::bytes(&self.parts), &self.rec, self.files.iter().map(|f| f.1).collect())
    }
    pub fn lent(r: &crate::pre::Raw) -> Sites {
        use crate::pre::list;
        Sites {
            raw: vec![],
            rec: r.rec.into(),
            parts: list(r.parts).into(),
            files: r.files.iter().map(|q| (None, *q)).collect(),
        }
    }
    /// The code of routine `n` starts at `at`.
    pub fn routine(&mut self, n: u32, at: u32, up: u32) {
        self.parts.to_mut().push(Part {
            at,
            rec: self.rec.len() as u32,
            file: 0,
            flags: BARE
                | TRACK
                | ROUTINE
                | if up == NONE { LEAF } else { 0 }
                | if matches!(n, crate::routines::PANIC | crate::routines::REMI) {
                    OVER
                } else {
                    0
                },
        });
        var(self.rec.to_mut(), if up == NONE { 0 } else { up as u64 });
    }
}

/// A `panic::Location`: that of the token at `q`; and the object with the name of its file, which it begins with a
/// pointer to.
pub fn location(g: &G, q: u32) -> (Vec<u8>, u32) {
    g.objs.has_room();
    let (file, line, col) = g.cut(q).map_or((0, 0, 0), |c| {
        let o = *g.paths.lock().unwrap().entry(c.file.s as u64).or_insert_with(|| {
            if let Some(o) = g.made([crate::pre::PATH, 0, c.file.s as u32, 0]) {
                o
            } else {
                text(g, (g.shown_path(&c.file.path, q) + "\0").into_bytes())
            }
        });
        let (l, n) = g.place(q);
        (o, l as u32, n as u32)
    });
    // Behind it is a 0, for `Location::file_as_c_str`.
    let n = g.ob(file as usize).bytes.len() as u64 - 1;
    let mut b = vec![0; g.pw as usize];
    b.extend(&n.to_le_bytes()[..g.pw as usize]);
    b.extend(line.to_le_bytes());
    b.extend(col.to_le_bytes());
    (b, file)
}
/// What `Location::caller` returns for that at `q`.
#[cold]
pub fn caller(g: &G, q: u32) -> u32 {
    let (bytes, file) = location(g, q);
    let o = g.obj(Obj {
        unset: vec![],
        bytes,
        relocs: vec![(0, file, 0)],
        align: g.pw,
        cst: false,
        own: None,
        var: false,
        val: false,
    });
    if g.win.no != 0 {
        g.located.lock().unwrap().push((o, q));
    }
    o
}
/// Files were changed, and with them the lines that some objects tell: those of tokens for which `is` holds.
pub fn follow(g: &G, is: impl Fn(u32) -> bool) {
    let put = |o: u32, q: u32| {
        // Pointer and length of the name stay, as the file does.
        let (new, _) = location(g, q);
        // Others may be looking at the old one.
        let mut changed = g.ob(o as usize).clone();
        let (n, from) = (new.len(), 2 * g.pw as usize);
        changed.bytes[from..n].copy_from_slice(&new[from..]);
        // Behind the text of the message, see `record`, there may be the same for another one.
        if changed.bytes.len() > 2 * n {
            changed.bytes[n + 8 + from..n + 8 + n].copy_from_slice(&new[from..]);
        }
        if changed.bytes != g.ob(o as usize).bytes {
            crate::ceval::fill(g, o, changed);
        }
    };
    for (o, q) in g.located.lock().unwrap().iter().filter(|x| is(x.1)) {
        put(*o, *q);
    }
    for (k, o) in g.recs.lock().unwrap().iter().filter(|x| is(x.0 .0)) {
        put(*o, k.0);
    }
}
/// What `__dso_handle` stands for: one for all, kept among the paths, of which none has such a number.
#[cold]
pub fn dso_handle(g: &G) -> u32 {
    g.objs.has_room();
    *g.paths
        .lock()
        .unwrap()
        .entry(1 << 32)
        .or_insert_with(|| g.made([crate::pre::PATH, 1, 0, 0]).unwrap_or_else(|| text(g, vec![0; 8])))
}
fn text(g: &G, bytes: Vec<u8>) -> u32 {
    g.new_obj(Obj {
        unset: vec![],
        bytes,
        relocs: vec![],
        align: 1,
        cst: false,
        own: None,
        var: false,
        val: false,
    })
}
/// What wasm has in place of the table, where no program sees its return address: an object with the place of
/// instruction `i`, and unless that is a call what it says when it panics: the text, its length, and in the upper bits
/// the type of the operands in it, 0 if there are none. A routine that is called for the instruction has two such
/// messages: also that for overflow. `zero`: it is the check for that. Nothing for the runtime.
pub fn record(g: &G, b: &Ir, i: usize, zero: bool) -> Option<u32> {
    let a = &b.at[b.at.binary_search_by_key(&(i as u32), |a| a.i).ok()?];
    let (ins, q) = (b.insts[i], g.srcpos(told_place(g, b, a, &b.insts[i])));
    if g.cut(q)
        .is_some_and(|c| c.file.rank.load(std::sync::atomic::Ordering::Relaxed) == crate::load::RUNTIME)
        || g.crate_at(q).name == crate::wasmlink::CRATE
    {
        return None;
    }
    let call = a.what() >= pn::CALL;
    let kind = match a.what() {
        pn::OP => op_kind(ins.op()) + if zero { pn::ZERO } else { 0 },
        k => k,
    };
    let ty = if (pn::INDEX..=pn::ORDER).contains(&kind) {
        t::USIZE.bits()
    } else if kind == pn::ALIGN {
        pn::ROT
    } else if (pn::NULL..=pn::ENUM).contains(&kind) {
        pn::HEX
    } else {
        0
    };
    let own = if kind == pn::TEXT || kind == pn::COND { ins.a } else { 0 };
    // The same place may be compiled with the routine and, for a number that is known, without.
    let two = !call && matches!(ins.op(), op::CALL | op::CALLG);
    let key = (q, kind << 8 | ty | (two as u32) << 16, own);
    if let Some(o) = g.recs.lock().unwrap().get(&key) {
        return Some(*o);
    }
    if let Some(o) = g.made([crate::pre::REC, key.0, key.1, key.2]) {
        return Some(o);
    }
    let (mut l, file) = location(g, q);
    let mut rel = vec![(0, file, 0)];
    if !call {
        let place = l.clone();
        for k in &[
            kind,
            if kind > pn::REM && kind < pn::EXPLICIT {
                kind - pn::ZERO
            } else {
                kind
            },
        ][..1 + two as usize]
        {
            if !rel.is_empty() && l.len() > place.len() {
                rel.push((l.len() as u32, file, 0));
                l.extend(&place);
            }
            let o = match *k {
                pn::TEXT => ins.a,
                pn::COND => {
                    let mut t = TEXTS[pn::COND as usize].to_string();
                    g.write_text(ins.a, ins.b, &mut t);
                    text(g, t.into_bytes())
                }
                k => *g.paths.lock().unwrap().entry(2 << 40 | k as u64).or_insert_with(|| {
                    if let Some(o) = g.made([crate::pre::PATH, 2 << 8, k, 0]) {
                        o
                    } else {
                        text(g, TEXTS[k as usize].as_bytes().to_vec())
                    }
                }),
            };
            rel.push((l.len() as u32, o, 0));
            l.extend(0u32.to_le_bytes());
            l.extend(((g.ob(o as usize).bytes.len() as u32).min(0x1ff_ffff) | ty << 25).to_le_bytes());
        }
    }
    let mut m = g.recs.lock().unwrap();
    Some(*m.entry(key).or_insert_with(|| {
        g.new_obj(Obj {
            unset: vec![],
            bytes: l,
            relocs: rel,
            align: g.pw,
            cst: false,
            own: None,
            var: false,
            val: false,
        })
    }))
}
/// What message instruction `i`, with `BY0` or without, panics with, and that instruction.
pub fn kind_at<'a>(b: &'a Ir, i: u32) -> Option<(u32, &'a Inst)> {
    let a = &b.at[b.at.binary_search_by_key(&(i & !BY0), |a| a.i).ok()?];
    let ins = &b.insts[a.i as usize];
    Some((
        match a.what() {
            pn::OP => op_kind(ins.op()) + if i & BY0 != 0 { pn::ZERO } else { 0 },
            k => k,
        },
        ins,
    ))
}
/// What the operator does when it fails.
fn op_kind(o: Op) -> u32 {
    match o {
        op::ADD => pn::ADD,
        op::SUB => pn::SUB,
        op::MUL => pn::MUL,
        op::NEG => pn::NEG,
        op::SHL => pn::SHL,
        op::SHR => pn::SHR,
        o => pn::DIV + (o == op::REM) as u32,
    }
}

/// The table: `base` + 0: number of parts, 4: offset of the texts, each with its length before it, 8: of the names of
/// files, likewise, 12: 0 on arm64; from 16 on for each part how far before the table it begins, the offset of its
/// records, its file and flags. The records of a part begin, if its fn is `TRACK`, with where the return address is,
/// and unless it is a routine line and column of the fn, from which the lines go on. A record: how far behind the one
/// before the call ends, the kind, line (difference to the one before) and column, operands or text.
pub struct Table {
    pub b: Vec<u8>,
    /// Batch and offset of each part.
    parts: Vec<(u32, u32)>,
}
pub const HEAD: usize = 16;
impl Table {
    pub fn new<C: crate::cg::Gen>(g: &G, cgs: &[C], batches: &[crate::link::Batch]) -> Option<Table> {
        if !g.loud {
            return None;
        }
        let (mut parts, mut idx, mut rec, mut files): (
            Vec<(u32, u32)>,
            Vec<[u32; 3]>,
            Vec<u8>,
            Vec<(&'static File, u32)>,
        ) = (vec![], vec![], vec![], vec![]);
        for (i, b) in batches.iter().enumerate() {
            let s = cgs[b.worker as usize].sites();
            let (mut from, to) = (b.first_site as usize, b.end_site as usize);
            // The end of what this thread compiled before says nothing here: which that was is chance.
            if from < to && s.parts[from].at == b.start && s.parts[from].flags == BARE {
                from += 1;
            }
            if from == to {
                continue;
            }
            let (r0, end) = (s.parts[from].rec, s.parts.get(to).map_or(s.rec.len(), |p| p.rec as usize));
            // The other fns of the batch are not in the table. That one that tells the place of its caller has ended
            // has to be there.
            if s.parts[from].at == b.start
                && i != 0
                && parts
                    .last()
                    .is_some_and(|p| *p == (i as u32 - 1, batches[i - 1].end - batches[i - 1].start))
            {
                parts.pop();
                idx.pop();
            }
            for p in &s.parts[from..to] {
                let file = if p.flags & BARE != 0 {
                    0
                } else {
                    let (f, q) = s.files[p.file as usize];
                    let f = (f.unwrap_or_else(|| g.cut(q).unwrap().file), q);
                    files.iter().position(|x| x.0.path == f.0.path).unwrap_or_else(|| {
                        files.push(f);
                        files.len() - 1
                    })
                };
                parts.push((i as u32, p.at - b.start));
                idx.push([0, p.rec - r0 + rec.len() as u32, (file as u32) << 5 | p.flags & 15]);
            }
            rec.extend(&s.rec[r0 as usize..end]);
            if s.parts[to - 1].flags & TRACK != 0 {
                parts.push((i as u32, b.end - b.start));
                idx.push([0, rec.len() as u32, 0]);
            }
        }
        if parts.is_empty() {
            return None;
        }
        let mut b = vec![0; HEAD + parts.len() * 12 + 12];
        let texts = b.len() as u32;
        for t in TEXTS {
            var(&mut b, t.len() as u64);
            b.extend(t.as_bytes());
        }
        let names = b.len() as u32;
        // An empty name between them: a 0 for `Location::file_as_c_str`.
        for (f, q) in files {
            let t = g.shown_path(&f.path, q);
            var(&mut b, t.len() as u64);
            b.extend(t.as_bytes());
            b.push(0);
        }
        let n = b.len() as u32;
        idx.push([0, rec.len() as u32, 0]);
        b.extend(rec);
        for (i, v) in [parts.len() as u32, texts, names, g.target.arch as u32].iter().enumerate() {
            b[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (i, x) in idx.iter().enumerate() {
            for (j, v) in [x[0], x[1] + n, x[2]].iter().enumerate() {
                let o = HEAD + i * 12 + j * 4;
                b[o..o + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        Some(Table { b, parts })
    }
    /// Fills in the distances, now that the table is at `end` and the batches at `bases`.
    pub fn place(&mut self, bases: &[usize], end: usize) {
        for (i, p) in self.parts.iter().enumerate() {
            let o = HEAD + i * 12;
            self.b[o..o + 4].copy_from_slice(&((end - bases[p.0 as usize] - p.1 as usize) as u32).to_le_bytes());
        }
    }
}

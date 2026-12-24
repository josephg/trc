//! The lines of the program (docs/design/debuginfo.md): with `-g` a backtrace, a debugger or a profiler learns from them which line of which file an instruction comes from, and which fns
//! were taken in there. A body has notes of that (`Ir::lines`), the code generators make rows of them (`Lines`), an image keeps those of its code, and the linkers write them as DWARF.
use crate::{cg::Gen, glob::*, ir::Ir, link::{Batch, Img}, load::X0, mac::PTOKS, par, symbols::{Symbol, Symbols}, HashMap};

/// A place in the source: where the text of its file begins, which says which file it is, and line and column.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Spot { pub file: u32, lc: u32 }
const COL: u32 = 10;
impl Spot {
    fn new(file: usize, line: usize, col: usize) -> Spot { Spot { file: file as u32, lc: (line.min((1 << (32 - COL)) - 1) << COL | col.min((1 << COL) - 1)) as u32 } }
    pub fn line(self) -> u32 { self.lc >> COL }
    pub fn col(self) -> u32 { self.lc & ((1 << COL) - 1) }
}
/// From instruction `i` on the code comes from `spot`; `into`: number + 1 of the callee that was taken in and has it, or 0.
#[derive(Clone, Copy)]
pub struct Line { pub i: u32, pub spot: Spot, pub into: u32 }
/// Fn or closure `f` was taken in, with the tuple `ty` of its type arguments, for a call at `spot` in the callee `up`: number + 1, or 0.
#[derive(Clone, Copy)]
pub struct Into { pub up: u32, pub spot: Spot, pub f: u32, pub ty: Ty }
/// Appends a note, or changes the last one if no instruction has come since.
#[inline]
pub fn note(l: &mut Vec<Line>, i: usize, spot: Spot, into: u32) {
    if let Some(x) = l.last_mut() {
        if x.i == i as u32 { (x.spot, x.into) = (spot, into); return; }
        if (x.spot, x.into) == (spot, into) { return; }
    }
    l.push(Line { i: i as u32, spot, into });
}

/// What one thread compiled: the notes by place in the code instead of instruction, and what they name.
#[derive(Default)]
pub struct Lines { pub rows: Vec<Line>, pub into: Vec<Into>, /** Of the fn that is compiled now: its first of each. */ from: (usize, usize) }
pub static NO_LINES: Lines = Lines { rows: vec![], into: vec![], from: (0, 0) };
impl Lines {
    /// Fn `b` starts at `at`.
    #[cold]
    #[inline(never)]
    pub fn begin(&mut self, g: &G, b: &Ir, at: u32) {
        self.from = (self.rows.len(), self.into.len());
        let n = self.into.len() as u32;
        self.into.extend(b.into.iter().map(|x| Into { up: if x.up == 0 { 0 } else { n + x.up }, ty: res(g, b.ltres, x.ty), ..*x }));
        if let Some(l) = b.lines.first() { self.rows.push(Line { i: at, spot: l.spot, into: 0 }); }
    }
    /// It is compiled once more.
    #[cold]
    pub fn undo(&mut self) { self.rows.truncate(self.from.0); self.into.truncate(self.from.1); }
    /// What note `l` says holds from `at` on.
    #[cold]
    #[inline(never)]
    pub fn row(&mut self, l: &Line, at: u32) { note(&mut self.rows, at as usize, l.spot, if l.into == 0 { 0 } else { self.from.1 as u32 + l.into }); }
    /// Instruction `i` goes on at `at`, away from those around it.
    #[cold]
    #[inline(never)]
    pub fn far(&mut self, b: &Ir, i: u32, at: u32) { let k = b.lines.partition_point(|l| l.i <= i); if k != 0 { self.row(&b.lines[k - 1], at); } }
    /// Appends those of another, whose code begins at `at` now.
    pub fn absorb(&mut self, o: &Lines, at: u32) {
        let n = self.into.len() as u32;
        let to = |x: u32| if x == 0 { 0 } else { x + n };
        self.rows.extend(o.rows.iter().map(|l| Line { i: l.i + at, into: to(l.into), ..*l }));
        self.into.extend(o.into.iter().map(|x| Into { up: to(x.up), ..*x }));
    }
    /// For an image, and from one.
    pub fn raw(&self) -> [&[u8]; 2] { [crate::pre::bytes(&self.rows), crate::pre::bytes(&self.into)] }
    pub fn lent(r: &crate::pre::Raw) -> Lines { use crate::pre::{lent, list}; Lines { rows: lent(list(r.lines[1])), into: lent(list(r.lines[2])), from: (0, 0) } }
}

impl G {
    /// Where the code of the token `q` is said to come from. As with rustc that is not always the place that a panic tells: what a macro of this crate has written is there and not at its call.
    #[cold]
    #[inline(never)]
    pub fn spot(&self, q: u32) -> Option<Spot> {
        if q == NONE || q == 0 { return None; }
        let q = if q < X0 { q } else { self.seen_at(q) };
        if q >= X0 - PTOKS as u32 { return None; }
        let c = self.cut(q)?;
        let (l, col) = self.place(q);
        Some(Spot::new(c.file.s, l, col))
    }
}

/// The sections of DWARF 4, whose numbers all fit into 32 bits: `.debug_abbrev`, `.debug_info` and `.debug_line`, each in pieces.
pub struct Tables { pub parts: [Vec<Vec<u8>>; 3] }
pub const SECTIONS: [&str; 3] = ["debug_abbrev", "debug_info", "debug_line"];
/// What one thread finds first in a share of the symbols: the files and the callees taken in, as they occur.
#[derive(Default)]
struct Names { files: Vec<u32>, fns: Vec<(u32, Ty)> }

/// The numbers of entries in `.debug_abbrev`: the program, the name of a fn that is taken in somewhere, a fn, one in which others were taken in, such a one.
const UNIT: u8 = 1; const NAMED: u8 = 2; const PLAIN: u8 = 3; const HOLDS: u8 = 4; const INLINED: u8 = 5;
/// Each: number, tag, whether others are in it, and attributes with their forms.
const ABBREV: &[u8] = &[
    // DW_TAG_compile_unit: producer, language, name, comp_dir, stmt_list, low_pc, high_pc.
    UNIT, 0x11, 1, 0x25, 8, 0x13, 5, 3, 8, 0x1b, 8, 0x10, 0x17, 0x11, 1, 0x12, 6, 0, 0,
    // DW_TAG_subprogram: name, inline (inlined).
    NAMED, 0x2e, 0, 3, 8, 0x20, 11, 0, 0,
    // The same: name, low_pc, high_pc (its length).
    PLAIN, 0x2e, 0, 3, 8, 0x11, 1, 0x12, 6, 0, 0,
    HOLDS, 0x2e, 1, 3, 8, 0x11, 1, 0x12, 6, 0, 0,
    // DW_TAG_inlined_subroutine: abstract_origin, low_pc, high_pc, call_file, call_line, call_column.
    INLINED, 0x1d, 1, 0x31, 0x13, 0x11, 1, 0x12, 6, 0x58, 15, 0x59, 15, 0x57, 15, 0, 0,
    0,
];
const VERSION: u16 = 4; const LANG_RUST: u16 = 0x1c; const HEAD: usize = 11;
/// Special opcodes of `.debug_line` stand for a step in the code and one of `BASE..BASE + RANGE` in lines at once.
const BASE: i64 = -5; const RANGE: i64 = 14; const OPS: u8 = 13;
fn leb(o: &mut Vec<u8>, mut v: u32) { while v > 127 { o.push(v as u8 | 128); v >>= 7; } o.push(v as u8); }
fn sleb(o: &mut Vec<u8>, mut v: i64) { loop { let b = v as u8 & 127; v >>= 7; if v == 0 && b & 64 == 0 || v == -1 && b & 64 != 0 { o.push(b); return; } o.push(b | 128); } }
fn text(o: &mut Vec<u8>, s: &str) { o.extend(s.as_bytes()); o.push(0); }

/// The rows of a symbol with where each is in the program.
struct Code<'a> { rows: &'a [Line], into: &'a [Into], /** What makes a place in the program of one in the code of its thread. */ by: u32 }
impl<'a> Code<'a> {
    fn of<C: Gen>(cgs: &'a [C], batches: &[Batch], bases: &[usize], s: &Symbol) -> Code<'a> {
        let none = Code { rows: &[], into: &[], by: 0 };
        // What is no code of a batch has no lines.
        let k = bases.partition_point(|b| *b <= s.at as usize);
        if k == 0 { return none; }
        let (b, base) = (&batches[k - 1], bases[k - 1] as u32);
        if s.at >= base + (b.end - b.start) { return none; }
        let (l, by) = (cgs[b.worker as usize].lines(), base.wrapping_sub(b.start));
        let at = |a: u32| l.rows.partition_point(|x| x.i < a.wrapping_sub(by));
        Code { rows: &l.rows[at(s.at)..at(s.end)], into: &l.into, by }
    }
    fn at(&self, l: &Line) -> u32 { l.i.wrapping_add(self.by) }
}

struct Writer<'a> { /** Number of each file in the table. */ files: &'a HashMap<u32, u32>, /** Where the name of each callee is in `.debug_info`. */ fns: &'a HashMap<(u32, Ty), u32>, base: u64, info: Vec<u8>, line: Vec<u8> }
impl Writer<'_> {
    /// The rows of one fn, which are a sequence of their own.
    fn rows(&mut self, s: &Symbol, code: &Code) {
        if code.rows.is_empty() { return; }
        let o = &mut self.line;
        // DW_LNE_set_address
        o.extend([0, 9, 2]); o.extend((self.base + s.at as u64).to_le_bytes());
        let (mut at, mut file, mut line, mut col) = (s.at, 1, 1, 0);
        for r in code.rows {
            let (f, to) = (self.files[&r.spot.file], code.at(r));
            // DW_LNS_set_file, DW_LNS_set_column
            if f != file { o.push(4); leb(o, f); file = f; }
            if r.spot.col() != col { col = r.spot.col(); o.push(5); leb(o, col); }
            let (mut far, mut up) = ((to - at) as i64, r.spot.line() as i64 - line);
            // DW_LNS_advance_line, DW_LNS_advance_pc
            if !(BASE..BASE + RANGE).contains(&up) { o.push(3); sleb(o, up); up = 0; }
            if up - BASE + RANGE * far + OPS as i64 > 255 { o.push(2); leb(o, far as u32); far = 0; }
            o.push((up - BASE + RANGE * far) as u8 + OPS);
            (at, line) = (to, r.spot.line() as i64);
        }
        // Then DW_LNE_end_sequence.
        o.push(2); leb(o, s.end - at); o.extend([0, 1, 1]);
    }
    fn range(&mut self, at: u32, len: u32) { self.info.extend((self.base + at as u64).to_le_bytes()); self.info.extend(len.to_le_bytes()); }
    /// The entry of one fn; in it, for each stretch of code of a callee that was taken in, one that says who called it from where.
    fn entry(&mut self, s: &Symbol, name: &[u8], code: &Code, open: &mut Vec<(u32, usize)>, way: &mut Vec<u32>) {
        let holds = code.rows.iter().any(|r| r.into != 0);
        self.info.push(if holds { HOLDS } else { PLAIN });
        self.info.extend(name); self.info.push(0);
        self.range(s.at, s.end - s.at);
        if !holds { return; }
        // Closes all but the first `n`, whose code ends at `at`.
        let close = |info: &mut Vec<u8>, open: &mut Vec<(u32, usize)>, n: usize, at: u32| for (_, p) in open.drain(n..).rev() {
            let from = u32::from_le_bytes(info[p..p + 4].try_into().unwrap());
            info[p..p + 4].copy_from_slice(&(at - from).to_le_bytes());
            info.push(0);
        };
        for r in code.rows {
            way.clear();
            let mut x = r.into;
            while x != 0 { way.push(x); x = code.into[x as usize - 1].up; }
            way.reverse();
            let same = open.iter().zip(way.iter()).take_while(|(a, b)| a.0 == **b).count();
            let at = code.at(r);
            close(&mut self.info, open, same, at);
            for &x in &way[same..] {
                let c = &code.into[x as usize - 1];
                self.info.push(INLINED);
                self.info.extend(self.fns[&(c.f, c.ty)].to_le_bytes());
                // In place of its length for now: where it begins.
                self.range(at, at);
                open.push((x, self.info.len() - 4));
                for v in [self.files[&c.spot.file], c.spot.line(), c.spot.col()] { leb(&mut self.info, v); }
            }
        }
        close(&mut self.info, open, 0, s.end);
        self.info.push(0);
    }
}

/// The tables for all `symbols`. The program is loaded at `base`.
#[cold]
#[inline(never)]
pub fn tables<C: Gen>(g: &G, cgs: &[C], batches: &[Batch], bases: &[usize], symbols: &Symbols, base: u64, threads: usize) -> Tables {
    let n = symbols.shares.len();
    let found = par::map(threads, n, |_| (), |_, i| {
        let mut r = Names::default();
        let (mut last, mut seen, mut had) = (NONE, HashMap::<u32, ()>::default(), HashMap::<(u32, Ty), ()>::default());
        let mut file = |r: &mut Names, f: u32| if f != last { last = f; if seen.insert(f, ()).is_none() { r.files.push(f); } };
        for s in &symbols.shares[i].all {
            let code = Code::of(cgs, batches, bases, s);
            for l in code.rows {
                file(&mut r, l.spot.file);
                let mut x = l.into;
                // Who called it was met before, unless it is met now.
                while x != 0 { let c = &code.into[x as usize - 1]; file(&mut r, c.spot.file); if had.insert((c.f, c.ty), ()).is_none() { r.fns.push((c.f, c.ty)); } x = c.up; }
            }
        }
        r
    });
    let (mut files, mut paths) = (HashMap::<u32, u32>::default(), vec![]);
    let (mut fns, mut callees) = (HashMap::<(u32, Ty), u32>::default(), vec![]);
    for r in &found {
        for f in &r.files { files.entry(*f).or_insert_with(|| { paths.push(*f); paths.len() as u32 }); }
        for c in &r.fns { fns.entry(*c).or_insert_with(|| { callees.push(*c); 0 }); }
    }
    // The unit begins with the names of the callees, at which the entries behind them point.
    let root = *g.crates.last().map(|c| &c.tok).unwrap();
    let here = std::env::current_dir().map_or(String::new(), |p| g.shown_path(&p.to_string_lossy(), root));
    let mut unit = vec![0; 4];
    unit.extend(VERSION.to_le_bytes()); unit.extend(0u32.to_le_bytes()); unit.push(8);
    debug_assert_eq!(unit.len(), HEAD);
    unit.push(UNIT);
    text(&mut unit, "derust"); unit.extend(LANG_RUST.to_le_bytes());
    text(&mut unit, &g.cut(root).map_or(String::new(), |c| g.shown_path(&c.file.path, root))); text(&mut unit, &here);
    unit.extend(0u32.to_le_bytes());
    let (from, to) = symbols.shares.iter().flat_map(|s| &s.all).fold((u32::MAX, 0), |a, s| (a.0.min(s.at), a.1.max(s.end)));
    unit.extend((base + from as u64).to_le_bytes()); unit.extend((to - from).to_le_bytes());
    const MANY: usize = 64;
    let named = par::map(threads, callees.len().div_ceil(MANY), |_| crate::symbols::Writer::new(g), |w, i| {
        let mut ends = vec![];
        for c in &callees[i * MANY..((i + 1) * MANY).min(callees.len())] {
            w.out.push(NAMED); w.of(c.0, c.1);
            // DW_INL_inlined
            w.out.extend([0, 1]);
            ends.push(w.out.len());
        }
        w.clear();
        (std::mem::take(&mut w.out), ends)
    });
    let mut at = unit.len();
    for (i, (b, ends)) in named.iter().enumerate() {
        let mut from = 0;
        for (j, e) in ends.iter().enumerate() { fns.insert(callees[i * MANY + j], (at + from) as u32); from = *e; }
        at += b.len();
    }
    let done = par::map(threads, n, |_| (vec![], vec![]), |(open, way), i| {
        let mut w = Writer { files: &files, fns: &fns, base, info: vec![], line: vec![] };
        let share = &symbols.shares[i];
        for (j, s) in share.all.iter().enumerate() {
            let code = Code::of(cgs, batches, bases, s);
            let end = share.all.get(j + 1).map_or(share.text.len(), |x| x.name as usize) - 1;
            w.entry(s, &share.text[s.name as usize..end], &code, open, way);
            w.rows(s, &code);
        }
        (w.info, w.line)
    });
    // Of `.debug_line`: version, length of what follows up to the program, shortest instruction, operations in one, every row begins a statement, then what opcodes mean.
    let mut head = vec![0; 4];
    head.extend(VERSION.to_le_bytes()); head.extend([0; 4]);
    head.extend([1, 1, 1, BASE as u8, RANGE as u8, OPS, 0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1]);
    // No directories: names are whole. Without them, as they are written, or relative to that of the unit.
    head.push(0);
    let path: HashMap<u32, (&str, u32)> = g.files.all().iter().map(|c| (c.file.s as u32, (&*c.file.path, c.base))).collect();
    for f in &paths { let (p, q) = path[f]; text(&mut head, &g.shown_path(p, q)); head.extend([0; 3]); }
    head.push(0);
    let len = (head.len() - 10) as u32; head[6..10].copy_from_slice(&len.to_le_bytes());
    let (mut info, mut line) = (vec![unit], vec![head]);
    info.extend(named.into_iter().map(|x| x.0));
    for (i, l) in done { info.push(i); line.push(l); }
    // The end of the unit.
    info.push(vec![0]);
    for l in [&mut info, &mut line] {
        let n = l.iter().map(|p| p.len()).sum::<usize>() as u32 - 4;
        l[0][..4].copy_from_slice(&n.to_le_bytes());
    }
    Tables { parts: [vec![ABBREV.to_vec()], info, line] }
}
impl Tables {
    /// The lengths of the sections, which stand one behind the other.
    pub fn sizes(&self) -> [usize; 3] { std::array::from_fn(|i| self.parts[i].iter().map(|p| p.len()).sum()) }
    pub fn size(&self) -> usize { self.sizes().iter().sum() }
    /// Writes them to `at` of the image.
    pub fn write(&self, img: &Img, mut at: usize, threads: usize) {
        let l: Vec<(usize, &Vec<u8>)> = self.parts.iter().flatten().map(|p| { let x = (at, p); at += p.len(); x }).collect();
        par::map(threads, l.len(), |_| (), |_, i| { let (at, p) = l[i]; unsafe { std::ptr::copy_nonoverlapping(p.as_ptr(), img.0.add(at), p.len()) } });
    }
}

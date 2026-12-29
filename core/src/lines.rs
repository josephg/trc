//! The lines of the program (docs/design/debuginfo.md): with `-g` a backtrace, a debugger or a profiler learns from
//! them which line of which file an instruction comes from, and which fns were taken in there. A body has notes of that
//! (`Ir::lines`), the code generators make rows of them (`Lines`), an image keeps those of its code, and the linkers
//! write them as DWARF.
use crate::lex::Token;
use crate::{
    cg::Gen,
    fx::Fx,
    glob::*,
    ir::*,
    lex::{k, odd},
    link::Batch,
    load::X0,
    mac::PTOKS,
    memory::Stretch,
    par,
    places::pn,
    side::Origin,
    symbols::{Symbol, Symbols},
    HashMap,
};
use std::sync::Mutex;

/// A place in the source: where the text of its file begins, which says which file it is, and line and column.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Spot {
    pub file: u32,
    lc: u32,
}
const COL: u32 = 10;
impl Spot {
    fn new(file: usize, line: usize, col: usize) -> Spot {
        Spot {
            file: file as u32,
            lc: (line.min((1 << (32 - COL)) - 1) << COL | col.min((1 << COL) - 1)) as u32,
        }
    }
    pub fn line(self) -> u32 {
        self.lc >> COL
    }
    /// The default one is none: of a fn that nobody wrote, which is then told as its caller.
    pub fn or(self, o: Option<Spot>) -> Spot {
        if self.lc == 0 {
            o.unwrap_or(self)
        } else {
            self
        }
    }
    pub fn col(self) -> u32 {
        self.lc & ((1 << COL) - 1)
    }
}
/// From instruction `i` on the code comes from `spot`; `into`: number + 1 of the callee that was taken in and has it,
/// or 0.
#[derive(Clone, Copy, Default)]
pub struct Line {
    pub i: u32,
    pub spot: Spot,
    pub into: u32,
}
/// Fn or closure `f` was taken in, with the tuple `ty` of its type arguments, for a call at `spot` in the callee `up`:
/// number + 1, or 0.
#[derive(Clone, Copy)]
pub struct Into {
    pub up: u32,
    pub spot: Spot,
    pub f: u32,
    pub ty: Ty,
}
crate::plain! {
    Spot { file lc }
    Line { i spot into }
    Into { up spot f ty }
}
/// What a body has of these. Most have none, and these share one.
#[derive(Default, Clone)]
pub struct Notes {
    pub lines: Vec<Line>,
    pub into: Vec<Into>,
}
pub static NO_NOTES: Notes = Notes { lines: vec![], into: vec![] };
impl Notes {
    #[cold]
    pub fn kept(&self) -> &'static Notes {
        Box::leak(Box::new(self.clone()))
    }
}
/// Appends a note, or changes the last one if no instruction has come since.
#[inline]
pub fn note(l: &mut Vec<Line>, i: usize, spot: Spot, into: u32) {
    if let Some(x) = l.last_mut() {
        if x.i == i as u32 {
            (x.spot, x.into) = (spot, into);
            return;
        }
        if (x.spot, x.into) == (spot, into) {
            return;
        }
    }
    l.push(Line { i: i as u32, spot, into });
}

/// What one thread compiled: the notes by place in the code instead of instruction, and what they name.
#[derive(Default)]
pub struct Lines {
    pub rows: Vec<Line>,
    pub into: Vec<Into>,
    /// Of the fn that is compiled now: its first of each.
    from: (usize, usize),
    /// In place of all that: of code from an image.
    ready: Option<Ready>,
}
pub static NO_LINES: Lines = Lines { rows: vec![], into: vec![], from: (0, 0), ready: None };
impl Lines {
    /// Fn `b` starts at `at`.
    #[cold]
    #[inline(never)]
    pub fn begin(&mut self, g: &G, b: &Ir, at: u32) {
        self.end(at);
        self.from = (self.rows.len(), self.into.len());
        let n = self.into.len() as u32;
        // What stands for `FnOnce::call_once` is there.
        let own = g.of_core().calls[0];
        self.into.extend(b.notes.into.iter().map(|x| Into {
            up: if x.up == 0 { 0 } else { n + x.up },
            spot: x.spot.or(own),
            ty: res(g, b.ltres, x.ty),
            ..*x
        }));
        if let Some(l) = b.notes.lines.first() {
            self.rows.push(Line { i: at, spot: l.spot.or(own), into: 0 });
        }
    }
    /// The code before `at` has ended: what would have held from there on belongs to nothing.
    pub fn end(&mut self, at: u32) {
        while self.rows.last().is_some_and(|l| l.i >= at) {
            self.rows.pop();
        }
    }
    /// It is compiled once more.
    #[cold]
    pub fn undo(&mut self) {
        self.rows.truncate(self.from.0);
        self.into.truncate(self.from.1);
    }
    /// What note `l` says holds from `at` on.
    #[cold]
    #[inline(never)]
    pub fn row(&mut self, l: &Line, at: u32) {
        let old = self.rows.last().map(|x| x.spot);
        note(&mut self.rows, at as usize, l.spot.or(old), if l.into == 0 { 0 } else { self.from.1 as u32 + l.into });
    }
    /// Instruction `i` goes on at `at`, away from those around it.
    #[cold]
    #[inline(never)]
    pub fn far(&mut self, b: &Ir, i: u32, at: u32) {
        let k = b.notes.lines.partition_point(|l| l.i <= i);
        if k != 0 {
            self.row(&b.notes.lines[k - 1], at);
        }
    }
    /// Appends those of another, whose code begins at `at` now.
    pub fn absorb(&mut self, o: &Lines, at: u32) {
        // What would have held behind its last fn is not of the first one of the other.
        self.end(at);
        let n = self.into.len() as u32;
        let to = |x: u32| if x == 0 { 0 } else { x + n };
        self.rows
            .extend(o.rows.iter().map(|l| Line { i: l.i + at, into: to(l.into), ..*l }));
        self.into.extend(o.into.iter().map(|x| Into { up: to(x.up), ..*x }));
    }
    /// Of an image.
    pub fn lent(r: &crate::pre::Raw) -> Lines {
        Lines { ready: Some(Ready::of(r.lines[1])), ..Default::default() }
    }
}

/// What the compiler does itself and rustc has fns of core for, which its backtraces show: where these are.
pub struct Known {
    /// `drop_glue`.
    pub glue: Option<Spot>,

    /// The methods of `FnOnce`, `FnMut` and `Fn`, and where those of `&F` and of `&mut F` call them.
    calls: [Option<Spot>; 3],
    refs: [[Option<Spot>; 3]; 2],
    /// Of a box.
    boxes: [Option<Spot>; 3],

    /// What the panic routine goes on with stands for `panic_fmt`: where that calls the handler.
    start: Option<Spot>,

    /// By name: the fn, and where in it the panic goes on.
    checks: HashMap<String, (u32, Option<Spot>)>,
}
/// By kind of a panic from `ADD` on, up to `INDEX`.
const CHECKS: [&str; 12] = [
    "panic_const_add_overflow",
    "panic_const_sub_overflow",
    "panic_const_mul_overflow",
    "panic_const_neg_overflow",
    "panic_const_shl_overflow",
    "panic_const_shr_overflow",
    "panic_const_div_overflow",
    "panic_const_rem_overflow",
    "panic_const_div_by_zero",
    "panic_const_rem_by_zero",
    "panic",
    "panic_bounds_check",
];
/// Texts that a macro without arguments panics with, by `panic`, and the fn that it calls for that.
const PLAINLY: [(&[u8], &str); 3] = [
    (b"not implemented", "unimplemented_default_msg"),
    (b"not yet implemented", "todo_default_msg"),
    (b"internal error: entered unreachable code", "unreachable_default_msg"),
];
impl Known {
    fn new(g: &G) -> Known {
        let mut r = Known {
            glue: None,
            calls: [None; 3],
            refs: [[None; 3]; 2],
            boxes: [None; 3],
            start: None,
            checks: HashMap::default(),
        };
        // The last token in the body of `f` that is one of these names and calls something, also a macro.
        let calls = |f: &Func, names: &[&str]| {
            if !f.has_body() {
                return None;
            }
            let at = (f.body()..f.body() + g.tok(f.body()).payload()).rev().find(|q| {
                let t = g.tok(*q);
                matches!(t.kind(), k::IDENT | k::MACID)
                    && g.tok(*q + 1) != k::EQ
                    && names.contains(&g.name(t.payload()))
            });
            // An image does not say from where a macro has a token: it is the next one like it in the text of that.
            let at = at.map(|q| {
                if q < X0 || g.source_of(q) != 0 {
                    q
                } else {
                    let p = g.written(q);
                    (p..p + 200).find(|p| g.tok(*p) == g.tok(q)).unwrap_or(q)
                }
            });
            at.and_then(|q| g.spot(q))
        };
        for i in g
            .old
            .parts
            .iter()
            .flat_map(|p| crate::pre::list::<u32>(p.raw.lines[2]).iter().map(|f| FnId::at(*f)))
            .chain(if g.old.parts.is_empty() || g.old.making {
                g.asked(g.old.fns())
            } else {
                vec![]
            })
        {
            let f = &g.fns[i];
            let (name, module) = (g.name(f.name), g.name(g.modules[f.module].name));
            if let Some(j) = METHODS.iter().position(|m| *m == name) {
                let tr = FN_TRAITS[j];
                if f.home.as_trait() == Some(tr) {
                    r.calls[j] = g.spot(g.fn_start(f));
                } else if f.home.is_impl()
                    && module == "impls"
                    && g.timpls[f.home.expect_impl()].tr == tr
                    && mods(f.self_ty) != 0
                {
                    r.refs[(g.deref(f.self_ty).0 == MUTREF) as usize][j] = calls(f, &METHODS);
                } else if f.home.is_impl()
                    && module == "boxed"
                    && g.timpls[f.home.expect_impl()].tr == tr
                    && f.has_body()
                {
                    r.boxes[j] = g.spot(f.body() + 1);
                }
                continue;
            }
            match (module, name) {
                ("ptr", "drop_glue") => r.glue = g.spot(g.fn_start(f)),
                ("panicking", "panic_fmt") => r.start = calls(f, &["panic_impl"]),
                ("panicking" | "panic_const", _)
                    if name.starts_with("panic_") || name == "panic" || name.ends_with("_default_msg") =>
                {
                    r.checks
                        .insert(name.to_string(), (i.bits(), calls(f, &["panic_fmt", "panic", "panic_nounwind_fmt"])));
                }
                _ => {}
            }
        }
        r
    }
    /// The fns that a check of this kind goes through before `panic_fmt`; `said` is what a macro says.
    fn through(&self, kind: u32, said: &[u8]) -> Vec<(u32, Ty, Spot)> {
        let plain = if kind == pn::TEXT {
            PLAINLY.iter().find(|x| x.0 == said)
        } else {
            None
        };
        if let Some(x) = plain {
            return self.way(&[x.1, "panic"]);
        }
        self.way(match kind {
            pn::EXPLICIT => &["panic_default_msg", "panic"],
            pn::ADD..=pn::INDEX => &CHECKS[kind as usize - 1..kind as usize],
            pn::COND => &["panic"],
            pn::NULL => &["panic_null_pointer_dereference"],
            pn::NULLREF => &["panic_null_reference_constructed"],
            pn::ALIGN => &["panic_misaligned_pointer_dereference"],
            pn::ENUM => &["panic_invalid_enum_construction"],
            _ => &[],
        })
    }
    /// These fns, from the outermost on, and where each calls the next one.
    fn way(&self, l: &[&str]) -> Vec<(u32, Ty, Spot)> {
        l.iter()
            .filter_map(|n| {
                let (f, at) = self.checks.get(*n)?;
                Some((*f, t::UNIT, (*at)?))
            })
            .collect()
    }
}
/// What an image has of `.debug_info` and `.debug_line` for each piece of its code, as if that stood at 0: so that a
/// program has only to copy it and to put in where things are. `starts`: where the pieces begin in the code, in order;
/// `at`: for each, and behind the last, where it begins in `line`, `info`, `steps` and `calls`, see `Share`, and the
/// line and the place of its last row; `files` and `fns`: what the numbers there stand for, `fns` in order; `ends`:
/// where the name of each of these ends in `names`.
#[derive(Clone, Copy)]
pub struct Ready {
    starts: &'static [u32],
    at: &'static [[u32; 6]],
    line: &'static [u8],
    info: &'static [u8],
    steps: &'static [u32],
    calls: &'static [u32],
    files: &'static [u32],
    fns: &'static [(CallableBits, Ty)],
    ends: &'static [u32],
    names: &'static [u8],
}
impl Ready {
    fn of(b: &'static [u8]) -> Ready {
        use crate::pre::list;
        // First how long each list is.
        let (lens, mut b) = b.split_at(if b.is_empty() { 0 } else { 40 });
        let lens = list::<u32>(lens);
        let l: [&'static [u8]; 10] = std::array::from_fn(|i| {
            let n = lens.get(i).map_or(0, |n| *n as usize);
            let (x, y) = b.split_at(n.next_multiple_of(4));
            b = y;
            &x[..n]
        });
        Ready {
            starts: list(l[0]),
            at: list(l[1]),
            line: l[2],
            info: l[3],
            steps: list(l[4]),
            calls: list(l[5]),
            files: list(l[6]),
            fns: list(l[7]),
            ends: list(l[8]),
            names: l[9],
        }
    }
    fn name(&self, i: usize) -> &'static [u8] {
        &self.names[if i == 0 { 0 } else { self.ends[i - 1] as usize }..self.ends[i] as usize]
    }
    fn find(&self, f: CallableBits, ty: Ty) -> Option<usize> {
        self.fns.binary_search(&(f, ty)).ok()
    }
    /// Of the code `cg`, which has the instances from `from` on.
    #[cold]
    pub fn make<C: Gen>(g: &G, cg: &C, from: usize, threads: usize) -> Vec<u8> {
        let all = &cg.lines();
        let mut pieces: Vec<(u32, u32)> = (from..g.insts.len())
            .map(|i| (g.pbatch[i].start, g.pbatch[i].end))
            .filter(|x| x.0 < x.1)
            .collect();
        pieces.sort_unstable();
        pieces.dedup_by_key(|x| x.0);
        let mut w = Writer::new(0);
        let (mut at, mut next) = (vec![], 0);
        for (start, end) in &pieces {
            at.push(w.ends());
            while all.rows.get(next).is_some_and(|x| x.i < *start) {
                next += 1;
            }
            let first = next;
            while all.rows.get(next).is_some_and(|x| x.i < *end) {
                next += 1;
            }
            let code = Code { rows: &all.rows[first..next], into: &all.into, by: start.wrapping_neg() };
            debug_assert!(
                code.rows.is_sorted_by(|a, b| a.i < b.i),
                "two lines for the same place in the code: one is of the fn before"
            );
            w.inside(end - start, &code);
            // One whose first instruction has no row has none.
            if code.rows.first().is_some_and(|r| code.at(r) == 0) {
                w.row = Row::new(true, 0);
                w.rows(0, &code);
                let last: &mut [u32; 6] = at.last_mut().unwrap();
                (last[4], last[5]) = (w.row.line, w.row.at);
            }
        }
        at.push(w.ends());
        let mut share = w.share;
        // All instances have a name too, and these are put in order.
        for i in from..g.insts.len() {
            let x = g.inst(i);
            if g.pbatch[i].start < g.pbatch[i].end {
                share.fns.of((x.f, x.args));
            }
        }
        let mut order: Vec<u32> = (0..share.fns.all.len() as u32).collect();
        order.sort_unstable_by_key(|i| share.fns.all[*i as usize]);
        let mut place = vec![0u32; order.len()];
        for (i, o) in order.iter().enumerate() {
            place[*o as usize] = i as u32;
        }
        for p in &share.calls {
            let b = &mut share.info[*p as usize..][..4];
            let c = u32::from_le_bytes((&*b).try_into().unwrap());
            b.copy_from_slice(&place[c as usize].to_le_bytes());
        }
        let fns: Vec<(CallableBits, Ty)> = order.iter().map(|i| share.fns.all[*i as usize]).collect();
        let (mut names, mut ends) = (vec![], vec![]);
        for (text, l) in named(g, &fns, threads) {
            let n = names.len() as u32;
            ends.extend(l.iter().map(|e| n + e));
            names.extend(text);
        }
        let starts: Vec<u32> = pieces.iter().map(|x| x.0).collect();
        use crate::pre::bytes;
        let l: [&[u8]; 10] = [
            bytes(&starts),
            bytes(&at),
            &share.line,
            &share.info,
            bytes(&share.steps),
            bytes(&share.calls),
            bytes(&share.files.all),
            bytes(&fns),
            bytes(&ends),
            &names,
        ];
        let mut out = vec![];
        for x in l {
            out.extend((x.len() as u32).to_le_bytes());
        }
        for x in l {
            out.extend(x);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        out
    }
}
/// The names of these, a chunk at a time, and where each ends in its chunk.
fn named(g: &G, fns: &[(CallableBits, Ty)], threads: usize) -> Vec<(Vec<u8>, Vec<u32>)> {
    const MANY: usize = 64;
    par::map(
        threads,
        fns.len().div_ceil(MANY),
        |_| crate::symbols::Writer::new(g),
        |w, i| {
            let ends = fns[i * MANY..((i + 1) * MANY).min(fns.len())]
                .iter()
                .map(|c| {
                    match g.ready_name(c.0, c.1) {
                        Some(n) => w.out.extend(n),
                        None => w.of(c.0, c.1),
                    }
                    w.out.len() as u32
                })
                .collect();
            w.clear();
            (std::mem::take(&mut w.out), ends)
        },
    )
}
/// Of `FnOnce`, `FnMut` and `Fn`.
pub const METHODS: [&str; 3] = ["call_once", "call_mut", "call"];
impl Lines {
    /// The code from `at` on is as if these had been taken in there, one in the other. Gives what is to be put back
    /// behind it with `back`.
    fn through(&mut self, at: u32, l: impl IntoIterator<Item = (u32, Ty, Spot)>) -> Option<Line> {
        if self.rows.len() == self.from.0 {
            return None;
        }
        let was = *self.rows.last()?;
        let (mut spot, mut up) = (was.spot, was.into);
        for (f, ty, to) in l {
            self.into.push(Into { up, spot, f, ty });
            (spot, up) = (to, self.into.len() as u32);
        }
        if up == was.into {
            return None;
        }
        note(&mut self.rows, at as usize, spot, up);
        Some(was)
    }
    /// The code goes on at `at` as before.
    pub fn back(&mut self, at: u32, was: Option<Line>) {
        if let Some(l) = was {
            note(&mut self.rows, at as usize, l.spot, l.into);
        }
    }
    /// The code that drops a value starts at `at`.
    #[cold]
    pub fn glue(&mut self, g: &G, at: u32) {
        self.end(at);
        self.from = (self.rows.len(), self.into.len());
        if let Some(spot) = g.of_core().glue {
            self.rows.push(Line { i: at, spot, into: 0 });
        }
    }
    /// At `at` a value of type `t` is dropped: `G::drop_target` has skipped the glue of some types.
    #[cold]
    #[inline(never)]
    pub fn drops(&mut self, g: &G, at: u32, t: Ty) -> Option<Line> {
        let spot = g.of_core().glue?;
        self.through(at, g.skipped(t).into_iter().map(|u| (FDROP.bits(), u, spot)))
    }
    /// The value called at `at` is a fn that a generic one was given: see `G::shimmed`.
    #[cold]
    #[inline(never)]
    pub fn shim(&mut self, g: &G, b: &Ir, at: u32, c: u32) -> Option<Line> {
        let (f, s, n) = b.gcalls[(c & !GENF) as usize];
        if f != FCALL {
            return None;
        }
        let l: Vec<Ty> = if n == TUPLE {
            g.tuple_of(res(g, b.ltres, Ty::of_bits(s))).to_vec()
        } else {
            b.gargs[s as usize..(s + n) as usize]
                .iter()
                .map(|t| res(g, b.ltres, *t))
                .collect()
        };
        self.through(at, g.shimmed(&l))
    }
    /// At `at` instruction `i` jumps to the panic routine.
    #[cold]
    #[inline(never)]
    pub fn fails(&mut self, g: &G, b: &Ir, at: u32, i: u32) -> Option<Line> {
        let (kind, ins) = crate::places::kind_at(b, i)?;
        let said: &[u8] = if kind == pn::TEXT {
            &g.ob(ins.a as usize).bytes
        } else {
            &[]
        };
        self.through(at, g.of_core().through(kind, said))
    }
}
impl G {
    /// The name of a fn with these arguments if an image has it.
    #[cold]
    pub fn ready_name(&self, f: CallableBits, ty: Ty) -> Option<&'static [u8]> {
        self.ready_lines
            .get_or_init(|| self.old.parts.iter().map(|p| Ready::of(p.raw.lines[1])).collect())
            .iter()
            .find_map(|r| r.find(f, ty).map(|i| r.name(i)))
    }
    /// The fns from number `from` on that `Known` looks at: few programs have more of them than an image names.
    #[cold]
    pub fn asked(&self, from: FnId) -> Vec<FnId> {
        let kind = |m: ModId| match self.name(self.modules[m].name) {
            "impls" | "boxed" | "function" => 1,
            "ptr" | "panicking" | "panic_const" if self.in_core(m) => 2,
            _ => 0,
        };
        // Those of a module lie together.
        let last = std::cell::Cell::new((None, 0u8));
        let is = |f: &Func| match {
            if last.get().0 != Some(f.module) {
                last.set((Some(f.module), kind(f.module)));
            }
            last.get().1
        } {
            0 => false,
            1 => METHODS.contains(&self.name(f.name)),
            _ => {
                let n = self.name(f.name);
                n.starts_with("panic") || n.ends_with("_default_msg") || n == "drop_glue"
            }
        };
        self.all(&self.fns).filter(|f| *f >= from && is(&self.fns[*f])).collect()
    }
    /// Where the bodies of the fns from number `from` on begin, in order, and whose they are.
    #[cold]
    pub fn starts(&self, from: FnId) -> Vec<(u32, FnId)> {
        let mut l: Vec<(u32, FnId)> = self
            .all(&self.fns)
            .filter(|f| *f >= from)
            .map(|f| (self.fns[f].body(), f))
            .filter(|x| x.0 != 0)
            .collect();
        // Most are in order already, of which only a stable sort makes use.
        l.sort();
        l
    }
    /// The innermost fn whose body has the token `at`.
    #[cold]
    pub fn fn_with(&self, at: u32) -> Option<FnId> {
        let own = self.bodies.get_or_init(|| self.starts(self.old.fns()));
        // Fns in fns begin later; what a macro wrote is where it was called.
        let find = |l: &[(u32, FnId)]| {
            l[..l.partition_point(|x| x.0 <= at)]
                .iter()
                .rev()
                .take(32)
                .find(|x| at <= x.0 + self.tok(x.0).payload())
                .map(|x| x.1)
        };
        find(own).or_else(|| self.old.parts.iter().find_map(|p| find(crate::pre::list(p.raw.lines[3]))))
    }
    /// The fn in whose body the block `m` is, or which has it as its body.
    #[cold]
    pub fn fn_around_block(&self, m: ModId) -> Option<FnId> {
        let block = &self.modules[m];
        let mut at = if block.veiled { self.tok(block.tok) } else { block.tok };
        loop {
            let f = self.fn_with(at);
            if f.is_some() || at < X0 || at == NONE {
                return f;
            }
            // What a macro wrote is where it was called.
            at = match self.origin(at) {
                Origin::Place(from) => from,
                Origin::Body(c) => self.call_of(c),
            };
        }
    }
    #[cold]
    pub fn of_core(&self) -> &Known {
        self.told.get_or_init(|| Box::new(Known::new(self)))
    }
    /// The types whose glue `drop_target` skips on its way.
    fn skipped(&self, t: Ty) -> Vec<Ty> {
        let (mut u, mut r) = (t, vec![]);
        loop {
            if self.is_box(u) {
                r.push(u);
                return r;
            }
            if self.coro(u).is_some() {
                return r;
            }
            if let Some(Tk::Array(e, n)) = self.itself(u) {
                if n != Len::of(1) {
                    return r;
                }
                r.push(u);
                u = e;
                continue;
            }
            let l = self.drop_fields(u);
            if self.adt(u).is_some_and(|a| a.drop.is_some()) {
                if l.is_empty() {
                    r.push(u);
                }
                return r;
            }
            if l.len() != 1 || l[0].0.is_some() || self.layout(l[0].2).lg > self.packed_to(u) {
                return r;
            }
            r.push(u);
            u = l[0].2;
        }
    }
    /// `l`: the type arguments of `FCALL` in generic code. If that calls a fn or fn pointer, or through references,
    /// rustc has methods of `FnOnce`, `FnMut` or `Fn` in between: `FSHIM` for each, its type arguments, and where it
    /// is.
    pub fn shimmed(&self, l: &[Ty]) -> Vec<(u32, Ty, Spot)> {
        let mut r = vec![];
        let &[mut t, args, kind] = l else { return r };
        let Some(mut by) = CallBy::of_tag(kind) else {
            return r;
        };
        let x = self.of_core();
        loop {
            let to = mods(t) != 0;
            let is_mut = to && self.deref(t).0 == MUTREF;
            if !to && !matches!(self.itself(t), Some(Tk::FnDef(..) | Tk::FnPtr(_, _))) {
                return r;
            }
            if let Some(s) = if to {
                x.refs[is_mut as usize][by as usize]
            } else {
                x.calls[by as usize]
            } {
                r.push((FSHIM.bits(), self.intern_tuple(&[t, args, by.tag()]), s));
            }
            if !to {
                return r;
            }
            t = self.deref(t).1;
            by = if is_mut { CallBy::FnMut } else { CallBy::Fn };
        }
    }
    /// Where the expression begins that is called at `p`, where the arguments are.
    #[cold]
    pub fn callee_start(&self, p: u32) -> u32 {
        let closes = |t: u32| matches!(t.kind(), k::RP | k::RB | k::RC | k::NTC);
        let mut q = p - 1;
        loop {
            if closes(self.tok(q)) {
                let mut depth = 0;
                loop {
                    let t = self.tok(q);
                    if closes(t) {
                        depth += 1;
                    } else if crate::mac::opens(t) {
                        depth -= 1;
                    }
                    if depth == 0 {
                        break;
                    }
                    if matches!(t.kind(), k::EOF) {
                        return p - 1;
                    }
                    q -= 1;
                }
                let t = self.tok(q - 1);
                if t.kind() != k::IDENT && !closes(t) && t != odd::QUEST {
                    return q;
                }
                q -= 1;
            } else if self.tok(q) == odd::QUEST {
                q -= 1;
            } else {
                match self.tok(q - 1) {
                    k::DOT => q -= 2,
                    k::PATH => {
                        q -= 1;
                        if self.tok(q - 1).kind() != k::IDENT && self.tok(q - 1).kind() != k::KW {
                            return q;
                        }
                        q -= 1;
                    }
                    _ => return q,
                }
            }
        }
    }
    /// Has the compiler added the token `q` to core?
    fn of_ours(&self, q: u32) -> bool {
        self.cut(self.srcpos(q))
            .is_some_and(|c| c.file.rank.load(std::sync::atomic::Ordering::Relaxed) == crate::load::RUNTIME)
    }
    /// Is `f`, also a closure, such a fn? Then a backtrace has its code in the one that it was taken into.
    #[cold]
    pub fn unseen_fn(&self, f: CallableBits, ty: Ty) -> bool {
        // What leads to an impl of `FnOnce`, `FnMut` or `Fn` is ours.
        if f == FSHIM && self.callable(self.tuple_of(ty)[0]).is_none() {
            return true;
        }
        match f.get() {
            Callable::Closure(c) => self.of_ours(self.clos[c].tok),
            Callable::Fn(f) => f >= NBF && self.of_ours(self.fns[f].sig),
        }
    }
}
impl Fx<'_> {
    /// The body of fn `f` begins.
    #[cold]
    #[inline(never)]
    pub fn first_line(&mut self, f: FnId) {
        self.ends.clear();
        let x = &self.g.fns[f];
        if self.g.name(x.name) == "__unwind_start" && self.g.of_ours(x.sig) {
            self.all_from(self.g.of_core().start);
        }
    }
    /// The body calls something of type `t`, as method `k` of `METHODS`.
    #[cold]
    #[inline(never)]
    pub fn shim_line(&mut self, t: Ty, by: CallBy) {
        let (x, k) = (self.g.of_core(), by as usize);
        self.all_from(if self.g.is_box(t) {
            x.boxes[k].or(x.calls[k])
        } else if mods(t) == 0 {
            x.calls[k]
        } else {
            x.refs[(self.g.deref(t).0 == MUTREF) as usize][k].or(x.calls[k])
        });
    }
    fn all_from(&mut self, s: Option<Spot>) {
        if let Some(s) = s {
            let i = self.pos();
            note(&mut self.b.notes.lines, i as usize, s, 0);
        }
    }
    /// Entry `i` of the values that are due is dropped now: that belongs to the end of its scope, as with rustc.
    #[cold]
    #[inline(never)]
    pub fn drop_line(&mut self, i: usize) {
        let q = match self.ends.iter().rev().find(|x| x.0 as usize <= i).or(self.ends.first()) {
            Some(&(m, s0, close)) if i < s0 as usize || i < m as usize => close,
            _ => match self.p.checked_sub(1) {
                Some(q) => q,
                // A body that nobody wrote has no lines.
                None => return,
            },
        };
        let at = self.pos();
        self.line(q, at);
    }
}
impl G {
    /// An expression that a macro begins with something it was given, as in `$t::new()`, is where the macro has that,
    /// and not where it was given. Then this is where what follows stands.
    fn led_by(&self, q: u32) -> Option<u32> {
        let (a, b) = (self.source_of(q), self.source_of(q + 1));
        (b > 2 && a + 1 != b && b < X0 && self.tok(b - 2) == odd::DOLLAR && self.tok(b - 1).kind() == k::IDENT)
            .then_some(b)
    }
    /// Where the code of the token `q` is said to come from. As with rustc that is not always the place that a panic
    /// tells: what a macro of this crate has written is there and not at its call.
    #[cold]
    #[inline(never)]
    pub fn spot(&self, q: u32) -> Option<Spot> {
        if q == NONE || q == 0 {
            return None;
        }
        let q = if q < X0 {
            q
        } else {
            match self.led_by(q) {
                Some(s) => {
                    let p = self.seen_at(q + 1);
                    if p == s {
                        s - 2
                    } else {
                        p
                    }
                }
                None => self.seen_at(q),
            }
        };
        // What the compiler has made stands nowhere.
        if q == NONE {
            return None;
        }
        let q = self.newest(q);
        if q >= X0 - PTOKS as u32 {
            return None;
        }
        // Mostly in the piece that the last one was in.
        thread_local! {
            static LAST: std::cell::Cell<(usize, Option<&'static crate::load::Cut>)> = const {
                std::cell::Cell::new((0, None))
            };
        }
        let c = match LAST.get() {
            (of, Some(c)) if of == self.id && q.wrapping_sub(c.base) < c.n => c,
            _ => {
                let c = self.cut(q)?;
                LAST.set((self.id, Some(c)));
                c
            }
        };
        if c.file.rank.load(std::sync::atomic::Ordering::Relaxed) == crate::load::RUNTIME {
            return None;
        }
        // A macro is called at the start of its path.
        let mut q = q;
        if self.tok(q).kind() == k::MACID {
            while self.tok(q - 1).kind() == k::PATH {
                q -= 1;
                if matches!(self.tok(q - 1).kind(), k::IDENT | k::KW) {
                    q -= 1;
                }
            }
            if self.tok(q - 1) == odd::DOLLAR {
                q -= 1;
            }
        }
        let (l, col) = self.old_spot(q).unwrap_or_else(|| self.place_in(c, q));
        Some(Spot::new(c.file.s, l, col))
    }
}

/// The sections of DWARF 4, whose numbers all fit into 32 bits: `.debug_abbrev`, `.debug_info` and `.debug_line`, each
/// in pieces.
pub struct Tables {
    pub parts: [Vec<Vec<u8>>; 3],
}
pub const SECTIONS: [&str; 3] = ["debug_abbrev", "debug_info", "debug_line"];
/// The numbers of entries in `.debug_abbrev`: the program, the name of a fn that is taken in somewhere, a fn in which
/// others were taken in, with the place of its name in the symbol table or with the name itself, and one that was taken
/// in. A fn without such has no entry: its name is in the symbol table, where a reader looks for it then, and its lines
/// are in `.debug_line`.
const UNIT: u8 = 1;
const NAMED: u8 = 2;
const HOLDS: u8 = 3;
const TOLD: u8 = 4;
const INLINED: u8 = 5;
/// Each: number, tag, whether others are in it, and attributes with their forms.
const ABBREV: &[u8] = &[
    // DW_TAG_compile_unit: producer, language, name, comp_dir, stmt_list, low_pc, high_pc.
    UNIT, 0x11, 1, 0x25, 8, 0x13, 5, 3, 8, 0x1b, 8, 0x10, 0x17, 0x11, 1, 0x12, 6, 0, 0,
    // DW_TAG_subprogram: name, inline (inlined).
    NAMED, 0x2e, 0, 3, 8, 0x20, 11, 0, 0,
    // The same: name (a place in `.debug_str`), low_pc, high_pc (its length).
    HOLDS, 0x2e, 1, 3, 14, 0x11, 1, 0x12, 6, 0, 0, TOLD, 0x2e, 1, 3, 8, 0x11, 1, 0x12, 6, 0, 0,
    // DW_TAG_inlined_subroutine: abstract_origin, low_pc, high_pc, call_file, call_line, call_column.
    INLINED, 0x1d, 1, 0x31, 0x13, 0x11, 1, 0x12, 6, 0x58, 15, 0x59, 15, 0x57, 15, 0, 0, 0,
];
const VERSION: u16 = 4;
const LANG_RUST: u16 = 0x1c;
const HEAD: usize = 11;
/// Special opcodes of `.debug_line` stand for a step in the code and one of `BASE..BASE + RANGE` in lines at once.
const BASE: i64 = -5;
const RANGE: i64 = 14;
const OPS: u8 = 13;
fn leb(o: &mut Vec<u8>, mut v: u32) {
    while v > 127 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}
fn sleb(o: &mut Vec<u8>, mut v: i64) {
    loop {
        let b = v as u8 & 127;
        v >>= 7;
        if v == 0 && b & 64 == 0 || v == -1 && b & 64 != 0 {
            o.push(b);
            return;
        }
        o.push(b | 128);
    }
}
fn text(o: &mut Vec<u8>, s: &str) {
    o.extend(s.as_bytes());
    o.push(0);
}

/// Finds the rows of one symbol after the other, whose code is in order.
struct Finder<'a, C> {
    cgs: &'a [C],
    batches: &'a [Batch],
    bases: &'a [usize],
    /// The number of the batch looked at last + 1, and the row of its thread that comes next.
    k: usize,
    next: usize,
}
/// `into`: of the thread; `by`: what makes a place in the program of one in the code of its thread.
struct Code<'a> {
    rows: &'a [Line],
    into: &'a [Into],
    by: u32,
}
impl<'a, C: Gen> Finder<'a, C> {
    /// The other is the number of the image that has the code, and that of its piece there.
    fn code(&mut self, s: &Symbol) -> (Code<'a>, Option<(usize, usize)>) {
        let none = (Code { rows: &[], into: &[], by: 0 }, None);
        let old = self.k;
        if old == 0 {
            self.k = self.bases.partition_point(|b| *b <= s.at as usize);
        }
        while self.bases.get(self.k).is_some_and(|b| *b <= s.at as usize) {
            self.k += 1;
        }
        // What is no code of a batch has no lines.
        if self.k == 0 {
            return none;
        }
        let (b, base) = (&self.batches[self.k - 1], self.bases[self.k - 1] as u32);
        if s.at >= base + (b.end - b.start) {
            return none;
        }
        let (l, by) = (self.cgs[b.worker as usize].lines(), base.wrapping_sub(b.start));
        let (from, to) = (s.at.wrapping_sub(by), s.end.wrapping_sub(by));
        if let Some(r) = &l.ready {
            return (none.0, r.starts.binary_search(&from).ok().map(|i| (b.worker as usize, i)));
        }
        if self.k != old {
            self.next = l.rows.partition_point(|x| x.i < from);
        }
        while l.rows.get(self.next).is_some_and(|x| x.i < from) {
            self.next += 1;
        }
        let first = self.next;
        while l.rows.get(self.next).is_some_and(|x| x.i < to) {
            self.next += 1;
        }
        (Code { rows: &l.rows[first..self.next], into: &l.into, by }, None)
    }
}
impl Code<'_> {
    /// Was anything taken in there?
    fn holds(&self) -> bool {
        self.rows.iter().any(|r| r.into != 0)
    }
    fn at(&self, l: &Line) -> u32 {
        l.i.wrapping_add(self.by)
    }
}

/// Numbers things as they occur.
struct Numbers<T> {
    all: Vec<T>,
    by: HashMap<T, u32, Bh>,
    last: Option<(T, u32)>,
}
impl<T: Copy + Eq + std::hash::Hash> Numbers<T> {
    fn new() -> Self {
        Numbers { all: vec![], by: HashMap::default(), last: None }
    }
    fn of(&mut self, x: T) -> u32 {
        if let Some((y, n)) = self.last {
            if x == y {
                return n;
            }
        }
        let n = *self.by.entry(x).or_insert_with(|| {
            self.all.push(x);
            self.all.len() as u32 - 1
        });
        self.last = Some((x, n));
        n
    }
}
/// What one share of the symbols has in `.debug_info` and `.debug_line`. The files and callees in it have numbers of
/// its own until those of the program are known: `calls` are the places of callees in `info`, behind each of which is a
/// file at `FILE`, and `steps` the places of files in `line`. All of them have a fixed width. `ready`: the pieces of
/// images in it, and where they begin in `line` and `info`.
struct Share {
    info: Vec<u8>,
    line: Vec<u8>,
    calls: Vec<u32>,
    steps: Vec<u32>,
    files: Numbers<u32>,
    fns: Numbers<(CallableBits, Ty)>,
    ready: Vec<((usize, usize), usize, usize)>,
}
const FILE: usize = 16;
/// A file is an LEB128 of two bytes, though many would do with one.
const WIDE: usize = 2;
/// The last of them stands for all that come after it.
const FILES: u32 = (1 << (7 * WIDE)) - 1;
fn put_file(o: &mut [u8], n: u32) {
    let n = n.min(FILES);
    o[..WIDE].copy_from_slice(&[n as u8 | 128, (n >> 7) as u8]);
}
struct Writer {
    base: u64,
    share: Share,
    /// The callees that the code is in, and where in `info` the lengths of these are.
    open: Vec<(u32, usize)>,
    way: Vec<u32>,
    row: Row,
}
/// What the rows have come to, if a sequence of them is open.
#[derive(Clone, Copy)]
struct Row {
    open: bool,
    at: u32,
    file: u32,
    line: u32,
    col: u32,
}
impl Row {
    fn new(open: bool, at: u32) -> Row {
        Row { open, at, file: NONE, line: 1, col: NONE }
    }
}
impl Writer {
    fn new(base: u64) -> Writer {
        Writer {
            base,
            share: Share {
                info: vec![],
                line: vec![],
                calls: vec![],
                steps: vec![],
                files: Numbers::new(),
                fns: Numbers::new(),
                ready: vec![],
            },
            open: vec![],
            way: vec![],
            row: Row::new(false, 0),
        }
    }
    fn ends(&self) -> [u32; 6] {
        let s = &self.share;
        let l = [s.line.len(), s.info.len(), s.steps.len(), s.calls.len()].map(|n| n as u32);
        [l[0], l[1], l[2], l[3], 0, 0]
    }
    /// The code from `at` on belongs to the rows that come: does a sequence end before it, does another begin?
    fn start(&mut self, at: u32) {
        if self.row.open {
            return;
        }
        // DW_LNE_set_address
        self.share.line.extend([0, 9, 2]);
        self.share.line.extend((self.base + at as u64).to_le_bytes());
        self.row = Row::new(true, at);
    }
    /// The sequence ends at `at`: DW_LNS_advance_pc, DW_LNE_end_sequence.
    fn stop(&mut self, at: u32) {
        if !self.row.open {
            return;
        }
        let o = &mut self.share.line;
        o.push(2);
        leb(o, at - self.row.at);
        o.extend([0, 1, 1]);
        self.row.open = false;
    }
    /// The rows of one fn, whose code is at `from..end`. Those of the next one go on in the same sequence, unless this
    /// has none for its first instruction.
    fn rows(&mut self, from: u32, code: &Code) {
        let Some(first) = code.rows.first() else {
            return self.stop(from);
        };
        if code.at(first) != from {
            self.stop(from);
        }
        self.start(code.at(first));
        let share = &mut self.share;
        let o = &mut share.line;
        o.reserve(24 * code.rows.len());
        let Row { mut at, mut file, mut line, mut col, .. } = self.row;
        for r in code.rows {
            let to = code.at(r);
            // DW_LNS_set_file, DW_LNS_set_column
            if r.spot.file != file {
                file = r.spot.file;
                o.push(4);
                share.steps.push(o.len() as u32);
                let mut b = [0; WIDE];
                put_file(&mut b, share.files.of(file));
                o.extend(b);
            }
            if r.spot.col() != col {
                col = r.spot.col();
                o.push(5);
                leb(o, col);
            }
            step(o, to - at, r.spot.line() as i64 - line as i64);
            (at, line) = (to, r.spot.line());
        }
        self.row = Row { open: true, at, file, line, col };
    }
    /// The entry of one fn, but for what is in it. `name`: its place in `.debug_str`, if there is one, or `text`.
    fn entry(&mut self, s: &Symbol, name: Option<u32>, text: &[u8]) {
        let info = &mut self.share.info;
        match name {
            Some(n) => {
                info.push(HOLDS);
                info.extend(n.to_le_bytes());
            }
            None => {
                info.push(TOLD);
                info.extend(text);
                info.push(0);
            }
        }
        info.extend((self.base + s.at as u64).to_le_bytes());
        info.extend((s.end - s.at).to_le_bytes());
    }
    /// What is in the entry of a fn whose code goes up to `end`: for each stretch of code of a callee that was taken
    /// in, one that says who called it from where.
    fn inside(&mut self, end: u32, code: &Code) {
        if !code.holds() {
            return;
        }
        let (base, share, open, way) = (self.base, &mut self.share, &mut self.open, &mut self.way);
        let info = &mut share.info;
        // Closes all but the first `n`, whose code ends at `at`.
        let close = |info: &mut Vec<u8>, open: &mut Vec<(u32, usize)>, n: usize, at: u32| {
            for (_, p) in open.drain(n..).rev() {
                let from = u32::from_le_bytes(info[p..p + 4].try_into().unwrap());
                info[p..p + 4].copy_from_slice(&(at - from).to_le_bytes());
                info.push(0);
            }
        };
        let mut last = 0;
        for r in code.rows {
            if r.into == last {
                continue;
            }
            last = r.into;
            way.clear();
            let mut x = r.into;
            // Up to one that is open: what that is in is open too.
            let mut same = 0;
            while x != 0 {
                if let Some(i) = open.iter().rposition(|o| o.0 == x) {
                    same = i + 1;
                    break;
                }
                way.push(x);
                x = code.into[x as usize - 1].up;
            }
            let at = code.at(r);
            close(info, open, same, at);
            for &x in way.iter().rev() {
                let c = &code.into[x as usize - 1];
                info.reserve(48);
                info.push(INLINED);
                share.calls.push(info.len() as u32);
                info.extend(share.fns.of((CallableBits::of_bits(c.f), c.ty)).to_le_bytes());
                // In place of its length for now: where it begins.
                info.extend((base + at as u64).to_le_bytes());
                info.extend(at.to_le_bytes());
                open.push((x, info.len() - 4));
                let mut b = [0; WIDE];
                put_file(&mut b, share.files.of(c.spot.file));
                info.extend(b);
                leb(info, c.spot.line());
                leb(info, c.spot.col());
            }
        }
        close(info, open, 0, end);
        info.push(0);
    }
    /// Copies piece `i` of image `r` for the code at `at`.
    fn ready(&mut self, r: &Ready, (nth, i): (usize, usize), at: u32) {
        let (a, b) = (r.at[i], r.at[i + 1]);
        // They count from line 1 and the start of the code, and say file and column first.
        if a[0] == b[0] {
            self.stop(at);
        } else {
            self.start(at);
            let (o, row) = (&mut self.share.line, &mut self.row);
            if row.line != 1 {
                o.push(3);
                sleb(o, 1 - row.line as i64);
            }
            if row.at != at {
                o.push(2);
                leb(o, at - row.at);
            }
            *row = Row { open: true, at: at + a[5], file: NONE, line: a[4], col: NONE };
        }
        let share = &mut self.share;
        let to = self.base + at as u64;
        let part = |k: usize| a[k] as usize..b[k] as usize;
        let (line, info) = (share.line.len(), share.info.len());
        share.line.extend(&r.line[part(0)]);
        share.info.extend(&r.info[part(1)]);
        share.ready.push(((nth, i), line, info));
        for p in &r.calls[part(3)] {
            let at = &mut share.info[info + (p - a[1]) as usize + 4..][..8];
            let x = to + u64::from_le_bytes((&*at).try_into().unwrap());
            at.copy_from_slice(&x.to_le_bytes());
        }
    }
}
/// The next row is `far` further in the code and `up` lines further: a special opcode, after DW_LNS_advance_line and
/// DW_LNS_advance_pc if they are needed.
#[inline]
fn step(o: &mut Vec<u8>, far: u32, mut up: i64) {
    let mut far = far as i64;
    if !(BASE..BASE + RANGE).contains(&up) {
        o.push(3);
        sleb(o, up);
        up = 0;
    }
    if up - BASE + RANGE * far + OPS as i64 > 255 {
        o.push(2);
        leb(o, far as u32);
        far = 0;
    }
    o.push((up - BASE + RANGE * far) as u8 + OPS);
}
fn number(b: &[u8]) -> usize {
    (b[0] & 127) as usize | (b[1] as usize) << 7
}

/// The tables for all `symbols`. The program is loaded at `base`. `strings`: the names in the symbol table are
/// `.debug_str` too.
#[cold]
#[inline(never)]
pub fn tables<C: Gen>(
    g: &G,
    cgs: &[C],
    batches: &[Batch],
    bases: &[usize],
    symbols: &Symbols,
    base: u64,
    strings: bool,
    threads: usize,
) -> Tables {
    let images: Vec<&Ready> = cgs.iter().map_while(|c| c.lines().ready.as_ref()).collect();
    // Where the names of each share are in the table of them, which begins with a 0.
    let texts: Vec<u32> = symbols
        .shares
        .iter()
        .scan(1, |n, s| {
            let at = *n;
            *n += s.text.len() as u32;
            Some(at)
        })
        .collect();
    let shares: Vec<Mutex<Share>> = par::map(
        threads,
        symbols.shares.len(),
        |_| (),
        |_, i| {
            let share = &symbols.shares[i];
            let mut w = Writer::new(base);
            let mut finder = Finder { cgs, batches, bases, k: 0, next: 0 };
            for s in &share.all {
                let (code, ready) = finder.code(s);
                let ready = ready.map(|x| (images[x.0], x));
                if ready.map_or(code.holds(), |(r, (_, i))| r.at[i][1] != r.at[i + 1][1]) {
                    let text = &share.text[s.name as usize..];
                    w.entry(s, strings.then(|| texts[i] + s.name), text.split(|c| *c == 0).next().unwrap_or(text));
                }
                if let Some((r, x)) = ready {
                    w.ready(r, x, s.at);
                    continue;
                }
                w.inside(s.end, &code);
                w.rows(s.at, &code);
            }
            if let Some(s) = share.all.last() {
                w.stop(s.end);
            }
            Mutex::new(w.share)
        },
    );
    crate::subt("  made");
    // The numbers in the program of the files and callees that each share names, and each image: in the order in which
    // the program needs them, since an image does not have them in the same order each time.
    let (mut files, mut callees) = (Numbers::new(), Numbers::new());
    let mut old: Vec<[Vec<u32>; 2]> = images
        .iter()
        .map(|r| [vec![NONE; r.files.len()], vec![NONE; r.fns.len()]])
        .collect();
    let numbers: Vec<[Vec<u32>; 2]> = shares
        .iter()
        .map(|s| {
            let s = s.lock().unwrap();
            for ((k, i), ..) in &s.ready {
                let (r, [of, oc]) = (images[*k], &mut old[*k]);
                let (a, b) = (r.at[*i], r.at[i + 1]);
                let mut file = |b: &[u8]| {
                    let n = number(b);
                    if of[n] == NONE {
                        of[n] = files.of(r.files[n]);
                    }
                };
                for p in &r.steps[a[2] as usize..b[2] as usize] {
                    file(&r.line[*p as usize..]);
                }
                for p in &r.calls[a[3] as usize..b[3] as usize] {
                    let b = &r.info[*p as usize..][..FILE + WIDE];
                    file(&b[FILE..]);
                    let c = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
                    if oc[c] == NONE {
                        oc[c] = callees.of(r.fns[c]);
                    }
                }
            }
            [s.files.all.iter().map(|f| files.of(*f)).collect(), s.fns.all.iter().map(|c| callees.of(*c)).collect()]
        })
        .collect();
    let callees = callees.all;
    crate::subt("  numbered");
    // The unit begins with the names of the callees, at which the entries behind them point.
    let root = *g.crates.last().map(|c| &c.tok).unwrap();
    let here = g.shown_path(&g.dir(), root);
    let mut unit = vec![0; 4];
    unit.extend(VERSION.to_le_bytes());
    unit.extend(0u32.to_le_bytes());
    unit.push(8);
    debug_assert_eq!(unit.len(), HEAD);
    unit.push(UNIT);
    text(&mut unit, "derust");
    unit.extend(LANG_RUST.to_le_bytes());
    text(&mut unit, &g.cut(root).map_or(String::new(), |c| g.shown_path(&c.file.path, root)));
    text(&mut unit, &here);
    unit.extend(0u32.to_le_bytes());
    let (from, to) = symbols
        .shares
        .iter()
        .flat_map(|s| &s.all)
        .fold((u32::MAX, 0), |a, s| (a.0.min(s.at), a.1.max(s.end)));
    unit.extend((base + from as u64).to_le_bytes());
    unit.extend((to - from).to_le_bytes());
    let texts = named(g, &callees, threads);
    // Where the name of each is.
    let (mut names, mut places) = (vec![], Vec::with_capacity(callees.len()));
    for (text, ends) in &texts {
        let mut from = 0;
        for e in ends {
            places.push((unit.len() + names.len()) as u32);
            names.push(NAMED);
            names.extend(&text[from..*e as usize]); // DW_INL_inlined

            names.extend([0, 1]);
            from = *e as usize;
        }
    }
    crate::subt("  names");
    // Of `.debug_line`: version, length of what follows up to the program, shortest instruction, operations in one,
    // every row begins a statement, then what opcodes mean.
    let mut head = vec![0; 4];
    head.extend(VERSION.to_le_bytes());
    head.extend([0; 4]);
    head.extend([1, 1, 1, BASE as u8, RANGE as u8, OPS, 0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1]);
    // No directories: names are whole. Without them, as they are written, or relative to that of the unit.
    head.push(0);
    if files.all.len() > FILES as usize {
        files.all.truncate(FILES as usize);
    }
    for (path, q) in g.files.named(&files.all) {
        text(&mut head, &g.shown_path(path, q));
        head.extend([0; 3]);
    }
    head.push(0);
    let len = (head.len() - 10) as u32;
    head[6..10].copy_from_slice(&len.to_le_bytes());
    crate::subt("  files");
    let done = par::map(
        threads,
        shares.len(),
        |_| (),
        |_, i| {
            let s = &mut *shares[i].lock().unwrap();
            let [files, fns] = &numbers[i];
            let call = |b: &mut [u8], files: &[u32], fns: &[u32]| {
                let c = u32::from_le_bytes(b[..4].try_into().unwrap());
                b[..4].copy_from_slice(&places[fns[c as usize] as usize].to_le_bytes());
                let f = files[number(&b[FILE..])];
                put_file(&mut b[FILE..], f + 1);
            };
            for p in &s.calls {
                call(&mut s.info[*p as usize..], files, fns);
            }
            for p in &s.steps {
                let b = &mut s.line[*p as usize..];
                let f = files[number(b)];
                put_file(b, f + 1);
            }
            for ((k, i), line, info) in &s.ready {
                let (r, [files, fns]) = (images[*k], &old[*k]);
                let (a, b) = (r.at[*i], r.at[i + 1]);
                for p in &r.steps[a[2] as usize..b[2] as usize] {
                    let b = &mut s.line[line + (p - a[0]) as usize..];
                    let f = files[number(b)];
                    put_file(b, f + 1);
                }
                for p in &r.calls[a[3] as usize..b[3] as usize] {
                    call(&mut s.info[info + (p - a[1]) as usize..], files, fns);
                }
            }
            (std::mem::take(&mut s.info), std::mem::take(&mut s.line))
        },
    );
    crate::subt("  filled in");
    let (mut info, mut line) = (vec![unit], vec![head]);
    info.push(names);
    for (i, l) in done {
        info.push(i);
        line.push(l);
    }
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
    pub fn sizes(&self) -> [usize; 3] {
        std::array::from_fn(|i| self.parts[i].iter().map(|p| p.len()).sum())
    }
    pub fn size(&self) -> usize {
        self.sizes().iter().sum()
    }
    /// Writes them to `at` of the image.
    pub fn write(&self, img: Stretch, mut at: usize, threads: usize) {
        let l: Vec<(usize, &Vec<u8>)> = self
            .parts
            .iter()
            .flatten()
            .map(|p| {
                let x = (at, p);
                at += p.len();
                x
            })
            .collect();
        par::map(
            threads,
            l.len(),
            |_| (),
            |_, i| {
                let (at, p) = l[i];
                img.put(at, p)
            },
        );
    }
}

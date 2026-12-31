//! Code generation for wasm32, which is no register machine: operands sit on a stack that knows their types, and
//! control flow nests.
//!  The IR is in evaluation order, so most temporaries can stay on the stack ("pending") until they are used. One that
//! is used twice, or in another order, moves to a wasm local. Locals are wasm locals, or are in a frame in memory if
//! they have an address. Blocks and loops are recovered from the order of the labels, see `nest`. Everything is LEB128
//! of minimal size, except what only the linker knows, which has a fixed size, so that code can be made in parallel and
//! does not depend on who makes it.
use crate::op::Gives;
use crate::plain::Written;
use crate::{
    cabi::{callee, classify, sig_of, By, CSig, Pass},
    cg::*,
    glob::*,
    ir::*,
    memory::Stretch,
    places::pn,
};
use std::sync::Mutex;
#[path = "wasmtree.rs"]
mod tree;

/// Relocation targets beside those of `cg`: types of indirect calls, from `isigs`; `RPANIC` is one of `HELP`.
pub const RSIG: u32 = RPANIC | 1 << 29;
/// Fns of the runtime that generated code calls, but for the first and the last, which are ours: they panic with what
/// is in the globals `WHAT` and `WHERE`, the last for overflow.
pub const HELP: [&str; 9] =
    ["__trap", "__umul", "__smul", "__fail", "__report", "__panic", "__locate", "__over", "__bounds"];
const FAIL: CodeRef = CodeRef::routine(3);
const REPORT: CodeRef = CodeRef::routine(4);
const QUIET: CodeRef = CodeRef::routine(5);
const LOCATE: CodeRef = CodeRef::routine(6);
const OVER: CodeRef = CodeRef::routine(7);
const BOUNDS: CodeRef = CodeRef::routine(8);
/// Globals: the place that a fn with `track_caller` was called from; what a routine says if it panics, see
/// `places::record`.
pub const CALLER: u8 = 1;
pub const WHAT: u8 = 2;
pub const WHERE: u8 = 3;
pub const I32: u8 = 0;
const I64: u8 = 1;
const F32: u8 = 2;
/// Parameters and results of a function: result (0 none, 1 + type, 5 two i32) in 3 bits, number of parameters in 5,
/// then 2 bits for each: its type. With more than `SMAX` parameters: `1 << 63` and a place in `MANY`, where that is for
/// the first of them, and the types of the others.
pub type Sig = u64;
const SMAX: usize = 27;
pub const TWO: u64 = 5;
static MANY: Mutex<Vec<(Sig, Vec<u8>)>> = Mutex::new(vec![]);
/// Appends a parameter to `s`.
#[inline]
fn add(s: &mut (Sig, Vec<u8>), i: usize, ty: u8) {
    if i < SMAX {
        s.0 = s.0 + 8 | (ty as u64) << (8 + 2 * i);
    } else {
        s.1.push(ty);
    }
}
#[inline]
fn sig(s: (Sig, Vec<u8>)) -> Sig {
    if s.1.is_empty() {
        return s.0;
    }
    if s.1.len() > 1000 - SMAX {
        fail(0, "unsupported: more than 1000 parameters on wasm");
    }
    let mut m = MANY.lock().unwrap();
    1 << 63
        | m.iter().position(|x| *x == s).unwrap_or_else(|| {
            m.push(s);
            m.len() - 1
        }) as u64
}
/// Result, as in `Sig`, and types of the parameters.
pub fn parts(s: Sig) -> (u64, Vec<u8>) {
    let (s, more) = if s >> 63 != 0 {
        MANY.lock().unwrap()[(s & !(1 << 63)) as usize].clone()
    } else {
        (s, vec![])
    };
    (s & 7, (0..s >> 3 & 31).map(|i| (s >> (8 + 2 * i) & 3) as u8).chain(more).collect())
}
/// Fn `f` of the program only declares `to`: a call works only with the types that it has.
#[cold]
pub fn same_types(g: &G, f: FnId, to: FnId) {
    if imported(g, f) != imported(g, to) {
        fail(
            g.fns[f].sig,
            format!(
                "`{}` has another signature elsewhere, or in the library: not possible on wasm",
                g.link_name(&g.fns[to])
            ),
        );
    }
}
/// The signature of an imported fn.
pub fn imported(g: &G, f: FnId) -> Sig {
    let (ps, rt) = sig_of(g, f, &[]);
    let c = classify(g, &ps, rt);
    let of = |p: &Pass| match p.by {
        By::None => None,
        By::Val => Some(wt(p.lay.kind)),
        By::One(k) => Some(wt(k)),
        _ => Some(I32),
    };
    let mut s = (
        if c.ret.by == By::Ref {
            0
        } else {
            of(&c.ret).map_or(0, |t| 1 + t as u64)
        },
        vec![],
    );
    for (i, t) in (c.ret.by == By::Ref)
        .then_some(I32)
        .into_iter()
        .chain(c.args.iter().flat_map(|a| {
            if a.by == By::Two {
                vec![I64, I64]
            } else {
                of(a).into_iter().collect()
            }
        }))
        .chain(g.fns[f].vari.then_some(I32))
        .enumerate()
    {
        add(&mut s, i, t);
    }
    sig(s)
}

// Opcodes. Those of i64 follow from those of i32 (see `Wasm::num`).
const BLOCK: u8 = 2;
const LOOP: u8 = 3;
const IF: u8 = 4;
const ELSE: u8 = 5;
const END: u8 = 0xb;
const BR: u8 = 0xc;
const BR_IF: u8 = 0xd;
const RETURN: u8 = 0xf;
const DROP_: u8 = 0x1a;
const GET: u8 = 0x20;
const SETL: u8 = 0x21;
const TEE: u8 = 0x22;
const GGET: u8 = 0x23;
const GSET: u8 = 0x24;
const EQZ: u8 = 0x45;
const EQ: u8 = 0x46;
const LT: u8 = 0x48;
const GT: u8 = 0x4a;
const LE: u8 = 0x4c;
const GE: u8 = 0x4e; // unsigned: + 1
const ADD: u8 = 0x6a;
const SUB: u8 = 0x6b;
const MUL: u8 = 0x6c;
const DIV: u8 = 0x6d;
const REM: u8 = 0x6f;
const AND: u8 = 0x71;
const OR: u8 = 0x72;
const XOR: u8 = 0x73;
const SHL: u8 = 0x74;
const SHR: u8 = 0x75;
const SELECT: u8 = 0x1b;
const WRAP: u8 = 0xa7;
const EXT_S: u8 = 0xac;
const EXT_U: u8 = 0xad;
const X32: u8 = 0xc4;

#[derive(Clone, Copy, PartialEq)]
enum Tk_ {
    Dead,
    Stack,
    Local,
    Frame,
} // a value: on the stack | in wasm local `n` | nowhere yet, an address in the frame; each plus `off`
#[derive(Clone, Copy)]
struct Tmp {
    k: Tk_,
    ty: u8,
    own: bool,
    n: u32,
    off: i32,
}
/// An operand: its wasm type matters only for constants. `load`: it is the address, plus `off`, of a value of that
/// kind, `more`: from which that many more loads lead to it.
#[derive(Clone, Copy)]
pub struct Opd {
    pub r: Ref,
    pub ty: u8,
    pub load: u8,
    pub more: u8,
    pub off: i32,
}
/// In `Wasm::ctrl`: an `if` in front of its `else`. That ends at the label, but not what is in front.
const THEN: u32 = 1 << 30;
/// Beside the kinds of `Ref`: a place in `Wasm::early`.
const EARLY_: u32 = 6;
pub fn od(r: Ref, ty: u8) -> Opd {
    Opd { r, ty, load: 0, more: 0, off: 0 }
}
/// An address: wasm local plus offset.
type At = (u32, i32);

/// Where the code of a fn begins, and its signature.
#[derive(Clone, Copy)]
pub struct FnStart {
    pub at: u32,
    /// It lies in images: all of it is written.
    gap: u32,
    pub sig: Sig,
}
crate::plain! {
    FnStart { at gap sig }
}
impl FnStart {
    fn new(at: u32, sig: Sig) -> FnStart {
        FnStart { at, gap: 0, sig }
    }
}
pub struct Wasm {
    /// Do panics say what and where? The instruction being compiled; the wasm local with the place of the caller, or
    /// `NONE`.
    says: bool,
    cur: u32,
    place: u32,
    code: Code,
    sites: crate::places::Sites,
    relocs: Written<Reloc>,
    stats: Stats,
    depth: u32,
    icache: Vec<(CallableBits, u32, CodeRef)>,
    /// See `pre::other`.
    other: crate::pre::Other,
    pub fns: Written<FnStart>,
    pub isigs: Written<Sig>,
    tmp: Vec<Tmp>,
    pub st: Vec<u32>,
    uses: Vec<u8>,
    pub home: Vec<i32>, // per local: wasm local, or !frame offset; i32::MAX if unused
    kinds: Vec<u8>,
    groups: Vec<(u32, u8)>,
    nloc: u32,
    idle: [Vec<u32>; 4],
    dying: Vec<(u32, u8)>,
    pub fp: u32,
    frame: u32,
    /// Of this fn: see `cg::LARGEST_FRAME`.
    too_large: bool,
    osp: u32, // where the stack was before a frame that is aligned to `al`
    al: u32,
    leaf: bool,
    cold: bool,
    ctrl: Vec<u32>,              // what is open: label, or something from NONE - 2 on
    start: Vec<(u32, u32, u32)>, // (position, !end, label) of blocks and loops
    first: Vec<u32>,
    last: Vec<u32>,
    pos: Vec<u32>,
    evs: Vec<(u32, u32)>,
    top: Vec<(u32, u32, u32)>,
    ends: Vec<u32>,
    ops: Vec<Opd>,
    fl: Vec<(Ref, i32, u8)>,
    setat: usize,
    /// Behind a comparison | a second `EQZ`.
    condat: usize,
    twice: usize,
    /// Of each label: how many jumps lead to it from before | the only one, if it has a condition | where the jump
    /// right before it goes. Of a block that becomes an `if`: its `else` ends at that label, or `NONE - 1`.
    cnt: Vec<u8>,
    by: Vec<u32>,
    prev: Vec<u32>,
    ifs: Vec<u32>,
    rets: u32,
    /// In `ctrl`: the block that all returns leave, with one end of the frame behind it.
    epi: usize,
    csig: Option<crate::cabi::CFn>, // of the C fn being called
    cpar: Option<CSig>,             // of the C fn being compiled
    seq: Vec<u32>,                  // the instructions in the order they execute, if that is not theirs
    trees: tree::Trees,
    /// Operands that are on the stack early, `EARLY_` in `st`; may what is to be added to them wait?
    early: Vec<(Ref, bool, u8)>,
}
#[inline]
pub fn wt(k: u8) -> u8 {
    (k & 3 == 3) as u8 | (k & FL) >> 3
}
/// Is a result of this type written to where the caller says?
fn agg(g: &G, t: Ty) -> bool {
    let t = g.inner(t);
    t != t::NEVER && !g.is_unit(t) && !(mods(t) != 0) && g.layout(t).kind == 0
}
fn result(g: &G, t: Ty) -> u64 {
    let t = g.inner(t);
    if t == t::NEVER || g.is_unit(t) {
        0
    } else if mods(t) != 0 && g.is_fat(t) {
        TWO
    } else {
        let k = if mods(t) != 0 { KPTR } else { g.layout(t).kind };
        if k == 0 {
            0
        } else {
            1 + wt(if mods(t) != 0 { 10 } else { k }) as u64
        }
    }
}

impl Gen for Wasm {
    fn new(cap: usize, sure: usize) -> Self {
        Wasm {
            says: false,
            cur: 0,
            place: NONE,
            code: Code::new(cap, sure),
            relocs: Default::default(),
            sites: Default::default(),
            stats: Stats::default(),
            depth: 0,
            icache: vec![(FCLONE.into(), 0, CodeRef::NONE); 1024],
            other: Default::default(),
            fns: Default::default(),
            isigs: Default::default(),
            tmp: vec![],
            st: vec![],
            uses: vec![],
            home: vec![],
            kinds: vec![],
            groups: vec![],
            nloc: 0,
            idle: [const { vec![] }; 4],
            dying: vec![],
            fp: 0,
            osp: 0,
            al: 0,
            frame: 0,
            too_large: false,
            leaf: false,
            cold: false,
            ctrl: vec![],
            start: vec![],
            first: vec![],
            last: vec![],
            pos: vec![],
            evs: vec![],
            top: vec![],
            ends: vec![],
            ops: vec![],
            fl: vec![],
            setat: 0,
            condat: 0,
            twice: 0,
            cnt: vec![],
            by: vec![],
            prev: vec![],
            ifs: vec![],
            rets: 0,
            epi: 0,
            csig: None,
            cpar: None,
            seq: vec![],
            trees: Default::default(),
            early: vec![],
        }
    }
    fn old(r: &crate::pre::Raw) -> Self {
        use crate::pre::list;
        let mut x = Self::new(0, 0);
        (x.code, x.relocs, x.sites, x.fns, x.isigs) = (
            Code::old(r.code),
            list(r.relocs).into(),
            crate::places::Sites::lent(r),
            list(r.sigs).into(),
            list(r.isigs).into(),
        );
        x
    }
    fn raw_sigs(&self) -> (&[u8], &[u8]) {
        (crate::pre::bytes(&self.fns), crate::pre::bytes(&self.isigs))
    }
    fn code(&self) -> &Code {
        &self.code
    }
    fn relocs(&self) -> &[Reloc] {
        &self.relocs
    }
    fn sites(&self) -> &crate::places::Sites {
        &self.sites
    }
    fn unw(&self) -> &crate::unwind::Unw {
        const {
            &crate::unwind::Unw {
                frs: Written::Borrowed(&[]),
                rows: Written::Borrowed(&[]),
                rel: Written::Borrowed(&[]),
            }
        }
    }
    fn stats(&self) -> &Stats {
        &self.stats
    }
    fn absorb(&mut self, mut o: Self) -> [u32; 4] {
        let by: Vec<u32> = o
            .isigs
            .iter()
            .map(|s| {
                self.isigs.iter().position(|x| x == s).unwrap_or_else(|| {
                    self.isigs.to_mut().push(*s);
                    self.isigs.len() - 1
                }) as u32
            })
            .collect();
        for r in o.relocs.to_mut() {
            if r.target >> 29 == RSIG >> 29 {
                r.target = RSIG | by[(r.target & ((1 << 29) - 1)) as usize];
            }
        }
        let l = crate::cg::absorb(&mut self.code, &mut self.relocs, &mut self.sites, (&o.code, &o.relocs, &o.sites));
        self.fns.to_mut().extend(o.fns.iter().map(|f| FnStart::new(f.at + l[0], f.sig)));
        l
    }
    fn depth(&mut self, d: u32) {
        self.depth = d;
        // Then a fn may mean another instance: see `pre::LAX`.
        let other = crate::pre::other();
        if other != self.other {
            self.other = other;
            self.icache.fill((FCLONE.into(), 0, CodeRef::NONE));
        }
    }
    fn link(
        g: &G,
        cgs: &[Self],
        batches: &[crate::link::Batch],
        fnpos: &crate::util::VArr<crate::link::FnPlace, FnId>,
        o: crate::link::Order,
        threads: usize,
    ) -> Stretch {
        crate::wasmlink::link(g, cgs, batches, fnpos, o, threads)
    }
    fn func(&mut self, g: &G, b: &Ir, _: bool) -> (u32, u32) {
        crate::verify::given(g, b);
        if self.code.n + b.insts.len() * 96 + 16384 >= self.code.bytes() {
            fail(0, "program too large");
        }
        let n0 = self.begin();
        let r0 = self.relocs.len();
        self.says =
            g.loud && (g.target.name == "wasm32-wasip1" || crate::inside() || g.crates.iter().any(|c| c.name == "std"));
        self.uses.clear();
        self.uses.extend(b.insts.iter().map(|i| i.uses));
        if self.tmp.len() < b.insts.len() {
            self.tmp
                .resize(b.insts.len() * 2, Tmp { k: Tk_::Dead, ty: 0, own: false, n: 0, off: 0 });
        }
        let rt = res(g, b.ltres, b.ret);
        self.order(b);
        let mut seq = std::mem::take(&mut self.seq);
        self.trees.plan(g, b, &mut seq);
        self.seq = seq;
        self.kinds.clear();
        self.kinds.extend(b.locals.iter().map(|l| {
            if l.ty == Ty::NONE {
                0
            } else {
                match g.layout(res(g, b.ltres, l.ty)).kind {
                    0 => g.pk,
                    k => k,
                }
            }
        }));
        self.nest(g, b);
        self.too_large = false;
        let sig = self.homes(g, b, rt);
        self.enter(g, b);
        if self.too_large {
            // Its memory has no room for that.
            self.op(0);
        }
        self.place = NONE;
        if b.track && g.loud {
            // 0 if it was called through a pointer: then it is the place of this fn.
            let l = self.new_local(I32);
            // Who calls it through a pointer does not know that it is such a fn, so it is always 0 otherwise.
            self.op2(GGET, CALLER);
            self.set(l);
            self.cons(I32, 0);
            self.op2(GSET, CALLER);
            if b.def != 0 {
                let o = crate::places::caller(g, b.def);
                self.op(0x41);
                self.rel(ROBJ | o, 5);
                self.get(l);
                self.get(l);
                self.op(0x45);
                self.op(SELECT);
                self.set(l);
            }
            self.place = l;
        }
        self.ctrl.clear();
        self.ctrl.push(NONE);
        if self.cold {
            self.op2(BLOCK, 0x40);
            self.ctrl.push(NONE);
        }
        self.epi = 0;
        let kind = parts(sig).0;
        if self.rets > 1 && self.frame != 0 && !self.leaf && kind != TWO {
            self.epi = self.ctrl.len();
            self.op2(BLOCK, if kind == 0 { 0x40 } else { 0x80 - kind as u8 });
            self.ctrl.push(NONE - 2);
        }
        self.start.sort_unstable();
        self.arms();
        let mut next = 0;
        self.open(&mut next, 0);
        let (n, mut p, mut done) = (self.len(b), 0, false);
        while p < n {
            let i = self.sq(p);
            let ins = b.insts[i];
            self.cur = i as u32;
            self.flush();
            if !self.seq.is_empty() && self.seq[p] >= tree::EARLY {
                self.ahead(g, b, i, (self.seq[p] >> 26 & 31) as usize);
                p += 1;
                continue;
            }
            match ins.op() {
                op::LABEL => {
                    self.unpend();
                    let l = root(b, ins.a);
                    while *self.ctrl.last().unwrap() == l {
                        self.ctrl.pop();
                        self.op(END);
                    }
                    self.open(&mut next, 2 * p as u32 + 1);
                }
                op::JMP => {
                    let l = root(b, ins.a);
                    if self.orelse(b, p, l) {
                        self.unpend();
                        self.op(ELSE);
                        let x = self.ctrl.last_mut().unwrap();
                        debug_assert!(*x == l | THEN);
                        *x = l;
                    } else if !self.falls(b, p, l) {
                        self.br(BR, l);
                    }
                    p = self.skip(b, p, &mut next);
                    continue;
                }
                op::BRT | op::BRF => {
                    let l = root(b, ins.b);
                    let no = ins.op() == op::BRF;
                    let no = if rk(ins.a) == TMP && b.insts[ri(ins.a)].goes() == Goes::Branch {
                        let c = b.insts[ri(ins.a)];
                        if c.op() == op::ISVAR {
                            self.on_variant(g, b, c);
                            no
                        } else {
                            let k = self.k(g, b, c.ty);
                            let nan = k & FL != 0 && !matches!(c.op(), op::EQ | op::NE);
                            self.cmp(b, k, if no && !nan { c.op().negated() } else { c.op() }, c.a, c.b);
                            no && nan
                        }
                    } else {
                        self.take(b, &[od(ins.a, I32)]);
                        no
                    };
                    let els = self.ifs[l as usize];
                    if els != NONE {
                        self.test(!no);
                        // What waits on the stack is out of reach inside.
                        if !self.st.is_empty() {
                            let c = self.local(I32);
                            self.set(c);
                            self.spill(0);
                            self.get(c);
                            self.free(c, I32);
                        }
                        // Its `then` ends with a jump to where the innermost block around it ends: so does the `if`
                        // with an `else`.
                        let to = self.prev[l as usize];
                        let els = if els == NONE - 1
                            && to != NONE
                            && *self.ctrl.last().unwrap() == to
                            && self.pos[to as usize] > p as u32
                        {
                            self.ifs[l as usize] = to;
                            to
                        } else {
                            els
                        };
                        self.op2(IF, 0x40);
                        self.ctrl.push(if els == NONE - 1 { l } else { els | THEN });
                    } else {
                        self.test(no);
                        self.br(BR_IF, l);
                    }
                    self.loops(p);
                    self.open(&mut next, 2 * p as u32 + 2);
                }
                op::TRAP => {
                    if (ins.a, ins.b) == (0, 1) {
                        self.op(0);
                    } else if self.says {
                        self.fail(g, b, false, None);
                        self.op(0);
                    } else {
                        self.br(BR, NONE - 1);
                    }
                    p = self.skip(b, p, &mut next);
                    continue;
                }
                op::RET | op::RETG => {
                    if ins.op() == op::RETG {
                        let r = result(g, rt);
                        let c = if b.cabi { classify(g, &[], rt).ret.by } else { By::Val };
                        if let By::One(k) = c {
                            let s = self.at(b, ins.a);
                            self.load(k, s);
                        } else if c == By::None {
                        } else if agg(g, rt) || c == By::Ref {
                            let s = self.at(b, ins.a);
                            let d = self.at(b, ins.b);
                            self.copy(d, s, g.layout(rt).size);
                        } else if r != 0 {
                            let s = self.at(b, ins.a);
                            let k = if r == TWO { g.pk } else { self.kt(g, rt) };
                            self.load(k, s);
                            if r == TWO {
                                self.load(k, (s.0, s.1 + 4));
                            }
                        }
                    } else if ins.a != NOREF {
                        let y = result(g, rt).saturating_sub(1) as u8;
                        if ins.b == NOREF {
                            self.take1(b, ins.a, y);
                        } else {
                            self.take2(b, ins.a, ins.b, I32);
                        }
                    }
                    let last = self.after(b, p) == n && self.st.is_empty();
                    done = self.after(b, p) == n;
                    if self.epi == 0 {
                        self.leave();
                        if !last || self.ctrl.len() != 1 {
                            self.op(RETURN);
                        }
                    } else if !last || self.ctrl.len() != self.epi + 1 {
                        self.opl(BR, (self.ctrl.len() - 1 - self.epi) as u32);
                    }
                    p = self.skip(b, p, &mut next);
                    continue;
                }
                op::CALL | op::CALLG => {
                    p += self.call(g, b, i);
                }
                op::SET => {
                    let (l, h) = (ins.a as usize, self.home[ins.a as usize]);
                    if h == i32::MAX {
                        self.drop1(b, ins.b);
                    } else if h >= 0 {
                        self.take1(b, ins.b, wt(self.kinds[l]));
                        self.set(h as u32);
                    } else {
                        let k = self.kinds[l];
                        self.store(b, k, od(mk(ADDR, ins.a), I32), od(ins.b, wt(k)));
                    }
                }
                op::SETVAR => {
                    let Some((o, k, v, wide)) = g.says(res(g, b.ltres, ins.ty), VariantId::at(ins.b)) else {
                        self.drop1(b, ins.a);
                        p += 1;
                        continue;
                    };
                    let at = self.at(b, ins.a);
                    let o = at.1 + ins.offset() as i32 + o as i32;
                    self.get(at.0);
                    self.cons(wt(k), v);
                    self.mem(true, k, o);
                    if let Some(v) = wide {
                        self.get(at.0);
                        self.cons(I64, v);
                        self.mem(true, 11, o + 8);
                    }
                }
                op::STORE if self.in_local(ins.a) => {
                    let l = ri(ins.a);
                    if self.home[l] == i32::MAX {
                        self.drop1(b, ins.b);
                    } else {
                        self.take1(b, ins.b, wt(self.kinds[l]));
                        self.set(self.home[l] as u32);
                    }
                }
                op::STORE => {
                    let k = self.k(g, b, ins.ty);
                    // The address was often computed first.
                    let off = self.take(b, &[od(ins.a, I32), od(ins.b, wt(k))]);
                    self.mem(true, k, off + ins.offset() as i32);
                }
                op::COPY => {
                    let e = ins.a as usize;
                    let x = [b.extra[e], b.extra[e + 1], b.extra[e + 2], b.extra[e + 3]];
                    let n = g.layout(res(g, b.ltres, ins.ty)).size;
                    let s = self.at(b, x[2]);
                    let d = self.at(b, x[0]);
                    self.copy((d.0, d.1 + x[1] as i32), (s.0, s.1 + x[3] as i32), n);
                }
                op::FILL => self.fill(g, b, i),
                op::DROP => self.drop_value(g, b, i),
                op::HIDE => self.drop1(b, ins.a),
                op::DSET => {
                    let l = if ins.b == 0 {
                        std::slice::from_ref(&ins.a)
                    } else {
                        &b.extra[ins.a as usize..(ins.a + ins.b) as usize]
                    };
                    for &l in l {
                        let h = self.home[l as usize];
                        if h != i32::MAX {
                            self.i32(ins.flag_value() as i32);
                            self.set(h as u32);
                        }
                    }
                }
                op::CHKNE => {
                    let k = g.layout(res(g, b.ltres, ins.ty)).kind;
                    self.check(g, b, k, op::EQ, ins);
                }
                op::CHKIDX | op::CHKLE => {
                    self.check(g, b, 10, if ins.op() == op::CHKIDX { op::GE } else { op::GT }, ins);
                }
                op::NOP | op::INITP | op::MOVEP | op::VARP | op::RET2 => {}
                // Evaluated even if nobody uses it: that may fail.
                op::ACONST | op::ACADDR if ins.uses == 0 => {
                    let v = crate::ceval::inst(g, ConstId::at(ins.a), res(g, b.ltres, Ty::of_bits(ins.b)));
                    if g.kinsts[v].over {
                        self.i32(1);
                        self.trap(g, b);
                    }
                }
                _ => {
                    if ins.uses == 0 && ins.op().only_gives() {
                        if ins.op().reads_a() {
                            self.drop1(b, ins.a);
                        }
                        if ins.op().reads_b() {
                            self.drop1(b, ins.b);
                        }
                    } else if ins.goes() != Goes::Branch {
                        self.value(g, b, i);
                    }
                }
            }
            p += 1;
        }
        if (!self.cold || self.epi != 0) && !done {
            self.op(0);
        }
        if self.epi != 0 {
            self.op(END);
            self.leave();
            if self.cold {
                self.op(RETURN);
            }
        }
        self.end(n0, r0, sig, b.insts.len());
        (n0 as u32, self.code.n as u32)
    }
    /// The code that drops a value of type `t`: its own `drop`, then its fields.
    fn glue(&mut self, g: &G, t: Ty) {
        let n0 = self.begin();
        let r0 = self.relocs.len();
        (self.nloc, self.frame, self.cold) = (1, 0, false);
        if let Some(Tk::Array(e, n)) = g.itself(t) {
            let (target, o) = g.drop_target(e, self.depth + 1);
            self.each(n.known(), |s, _| {
                s.get(0);
                s.addi(o as i32);
                s.bl(target);
                s.get(0);
                s.addi(g.layout(e).size as i32);
                s.set(0);
            });
        } else {
            if let Some(a) = g.adt(t).filter(|a| a.drop.is_some()) {
                let f = g.own_drop(a, t, self.depth + 1);
                self.get(0);
                self.bl(f);
            }
            let al = g.packed_to(t);
            for f in g.drop_fields(t).chunk_by(|x, y| x.0 == y.0) {
                self.if_variant(g, t, f[0].0, (0, 0));
                for x in f {
                    let (target, o) = g.drop_at(x.2, al, self.depth + 1);
                    self.get(0);
                    self.addi(g.field_off(t, x.1) as i32 + o as i32);
                    self.bl(target);
                }
                if f[0].0.is_some() {
                    self.op(END);
                }
            }
        }
        self.end(n0, r0, 1 << 3, 0);
    }
    fn moved(&mut self, g: &G, t: Ty) {
        let n0 = self.begin();
        let r0 = self.relocs.len();
        let l = g.layout(t);
        let z = up(l.size as u64, 4) as i32;
        (self.nloc, self.frame, self.cold) = (1, 0, false);
        let f = self.local(I32);
        self.op2(GGET, 0);
        self.i32(z);
        self.op(SUB);
        self.tee(f);
        self.op2(GSET, 0);
        self.copy((f, 0), (0, 0), l.size);
        let (target, o) = g.drop_target(t, self.depth + 1);
        self.get(f);
        self.addi(o as i32);
        self.bl(target);
        self.get(f);
        self.i32(z);
        self.op(ADD);
        self.op2(GSET, 0);
        self.end(n0, r0, 1 << 3, 0);
    }
    fn same(&mut self, g: &G, t: Ty) {
        let n0 = self.begin();
        let r0 = self.relocs.len();
        let (r, a) = (result(g, t), agg(g, t));
        (self.nloc, self.frame, self.cold) = (1 + a as u32, 0, false);
        if a {
            self.get(1);
            self.get(0);
            self.mem(true, g.pk, 0);
        } else {
            self.get(0);
        }
        self.end(n0, r0, r | (1 + a as u64) << 3, 0);
    }
    fn routine(&mut self, g: &G, n: u32) {
        let (n0, r0) = (self.code.n as u32, self.relocs.len());
        let sig = append(g, n, &mut self.code, self.relocs.to_mut(), self.depth);
        if matches!(n, crate::routines::PANIC | crate::routines::REMI) {
            for r in &mut self.relocs.to_mut()[r0..] {
                if r.target == RPANIC {
                    r.target = OVER.bits();
                }
            }
        }
        self.fns.to_mut().push(FnStart::new(n0, sig));
    }
    fn sig_at(&self, at: u32) -> u64 {
        self.fns[self.fns.partition_point(|f| f.at < at)].sig
    }
    fn clone_glue(&mut self, g: &G, t: Ty) {
        let n0 = self.begin();
        let r0 = self.relocs.len();
        let (r, a) = (result(g, t), agg(g, t));
        (self.nloc, self.frame, self.cold) = (1 + a as u32, 0, false);
        let give = |s: &mut Self, p: u32| {
            if r != 0 {
                let k = if r == TWO { g.pk } else { s.kt(g, t) };
                s.load(k, (p, 0));
                if r == TWO {
                    s.load(k, (p, 4));
                }
            }
        };
        if r != 0 && g.flat(t) {
            give(self, 0);
        } else if g.flat(t) {
            if a {
                self.copy((1, 0), (0, 0), g.layout(t).size);
            }
        } else {
            let al = g.packed_to(t);
            // What travels in registers is made in the frame; its address is the first local, as that of the caller's
            // place is the second parameter.
            if !a {
                let f = self.local(I32);
                debug_assert!(f == 1);
                self.op2(GGET, 0);
                self.i32(16);
                self.op(SUB);
                self.tee(f);
                self.op2(GSET, 0);
            }
            let one = |s: &mut Self, t: Ty, o: i32| {
                let args = g.intern_tuple(&[t]);
                let target = s.callee(g, FCLONE.into(), args);
                let r = result(g, t);
                if r != 0 {
                    s.get(1);
                }
                let z = if g.layout(t).lg > al {
                    up(g.layout(t).size as u64, 4) as i32
                } else {
                    0
                };
                if z != 0 {
                    let f = s.local(I32);
                    s.op2(GGET, 0);
                    s.i32(z);
                    s.op(SUB);
                    s.tee(f);
                    s.op2(GSET, 0);
                    s.copy((f, 0), (0, o), g.layout(t).size);
                    s.get(f);
                    s.free(f, I32);
                } else {
                    s.get(0);
                    s.addi(o);
                }
                if agg(g, t) {
                    s.get(1);
                    s.addi(o);
                }
                s.bl(target);
                if z != 0 {
                    s.op2(GGET, 0);
                    s.i32(z);
                    s.op(ADD);
                    s.op2(GSET, 0);
                }
                if r == TWO {
                    let (x, y) = (s.local(I32), s.local(I32));
                    s.set(x);
                    s.set(y);
                    s.get(y);
                    s.mem(true, g.pk, o);
                    s.get(1);
                    s.get(x);
                    s.mem(true, g.pk, o + 4);
                    s.free(x, I32);
                    s.free(y, I32);
                } else if r != 0 {
                    let k = s.kt(g, t);
                    s.mem(true, k, o);
                }
            };
            if let Some(Tk::Array(e, n)) = g.itself(t) {
                let z = g.layout(e).size as i32;
                self.each(n.known(), |s, _| {
                    one(s, e, 0);
                    for r in [0, 1] {
                        s.get(r);
                        s.addi(z);
                        s.set(r);
                    }
                });
            } else {
                self.copy((1, 0), (0, 0), g.layout(t).size);
                for f in g.clone_fields(t).chunk_by(|x, y| x.0 == y.0) {
                    self.if_variant(g, t, f[0].0, (0, 0));
                    for x in f {
                        one(self, x.2, g.field_off(t, x.1) as i32);
                    }
                    if f[0].0.is_some() {
                        self.op(END);
                    }
                }
            }
            if !a {
                give(self, 1);
                self.get(1);
                self.i32(16);
                self.op(ADD);
                self.op2(GSET, 0);
            }
        }
        self.end(n0, r0, r | (1 + a as u64) << 3, 0);
    }
}
fn root(b: &Ir, mut l: u32) -> u32 {
    while b.labels[l as usize].alias != 0 {
        l = b.labels[l as usize].alias;
    }
    l
}
/// Of a comparison of integers, as an opcode.
fn opposite(o: u8) -> u8 {
    let base = if o < 0x50 { EQ } else { EQ + 11 };
    base + match o - base {
        i @ (0 | 1) => i ^ 1,
        i @ (2 | 3) => i + 6,
        i @ (4 | 5) => i + 2,
        i @ (6 | 7) => i - 2,
        i => i - 6,
    }
}
/// Size of the header in front of a body, at most; the body is made after such a gap.
const GAP: usize = 64;

impl Wasm {
    // ---- encoding
    #[inline(always)]
    pub fn op(&mut self, x: u8) {
        self.code.put([x], 1);
    }
    #[inline(always)]
    fn op2(&mut self, x: u8, y: u8) {
        self.code.put([x, y], 2);
    }
    #[inline]
    pub fn leb(&mut self, mut v: u32) {
        while v > 127 {
            self.op(v as u8 | 128);
            v >>= 7;
        }
        self.op(v as u8);
    }
    #[inline]
    fn sleb(&mut self, mut v: i64) {
        while !(-64..64).contains(&v) {
            self.op(v as u8 | 128);
            v >>= 7;
        }
        self.op(v as u8 & 127);
    }
    fn opl(&mut self, x: u8, v: u32) {
        if v < 128 {
            self.op2(x, v as u8)
        } else {
            self.op(x);
            self.leb(v)
        }
    }
    pub fn i32(&mut self, v: i32) {
        self.op(0x41);
        self.sleb(v as i64);
    }
    fn cons(&mut self, ty: u8, v: i64) {
        self.op(0x41 + ty);
        if ty >= F32 {
            self.code.put(v.to_le_bytes(), if ty == F32 { 4 } else { 8 });
            return;
        }
        self.sleb(if ty == I32 { v as i32 as i64 } else { v });
    }
    /// Operation `o` of i32, or that of i64.
    #[inline]
    fn num(&mut self, o: u8, ty: u8) {
        if o < 0x50 {
            // The opposite of a comparison is another one.
            if (o, ty, self.condat) == (EQZ, I32, self.code.n) {
                let last = self.code.byte(self.code.n - 1);
                if last != EQZ && last != 0x50 {
                    self.code.put_at(self.code.n - 1, [opposite(last)]);
                    return;
                }
                if self.twice == self.code.n {
                    self.code.n -= 1;
                    (self.condat, self.twice) = (self.code.n, 0);
                    return;
                }
                if last == EQZ {
                    self.twice = self.code.n + 1;
                }
            }
            self.condat = self.code.n + 1;
        }
        self.op(if ty == I32 {
            o
        } else if o == EQZ {
            0x50
        } else if o < 0x50 {
            o + 11
        } else {
            o + 18
        });
    }
    /// Only whether what is on the stack is 0 matters, for a jump or an `if`; `no`: the other way round.
    fn test(&mut self, no: bool) {
        if no {
            self.num(EQZ, I32);
        }
        if self.twice == self.code.n {
            self.code.n -= 2;
        }
        (self.condat, self.twice) = (0, 0);
    }
    pub fn get(&mut self, l: u32) {
        if self.setat == self.code.n && l < 128 && self.code.byte(self.code.n - 1) == l as u8 {
            self.code.put_at(self.code.n - 2, [TEE]);
            self.setat = 0;
            return;
        }
        self.opl(GET, l);
    }
    pub fn set(&mut self, l: u32) {
        self.opl(SETL, l);
        if l < 128 {
            self.setat = self.code.n;
        }
    }
    fn tee(&mut self, l: u32) {
        self.opl(TEE, l);
    }
    fn addi(&mut self, v: i32) {
        if v != 0 {
            self.i32(v);
            self.op(ADD);
        }
    }
    /// Load or store of a value of kind `k`; the address is on the stack, before the value.
    pub fn mem(&mut self, store: bool, k: u8, off: i32) {
        const L: [u8; 16] = [0x2d, 0x2f, 0x28, 0x29, 0x2c, 0x2e, 0x28, 0x29, 0, 0, 0x2a, 0x2b, 0, 0, 0, 0];
        const S: [u8; 8] = [0x3a, 0x3b, 0x36, 0x37, 0, 0, 0x38, 0x39];
        if off < 0 {
            fail(0, "negative offset");
        }
        self.op2(
            if store {
                S[(k & 3 | (k & FL) >> 2) as usize]
            } else {
                L[(k & 7 | (k & FL) >> 1) as usize]
            },
            k & 3,
        );
        self.leb(off as u32);
    }
    fn load(&mut self, k: u8, a: At) {
        self.get(a.0);
        self.mem(false, k, a.1);
    }
    /// Loads what tells the variant of an enum; the address is on the stack.
    fn tag(&mut self, k: u8, off: i32) {
        if k & (BOTHW | MIXW) == 0 {
            return self.mem(false, k, off);
        }
        let l = self.local(I32);
        self.set(l);
        self.get(l);
        self.mem(false, KPTR, off);
        self.get(l);
        self.mem(false, KPTR, off + 8);
        if k & BOTHW != 0 {
            self.num(OR, I64);
        } else {
            // See `mixed`.
            let h = self.local(I64);
            self.set(h);
            self.get(h);
            self.num(XOR, I64);
            for (o, n) in [(0x8a, 7), (0x88, 12)] {
                self.get(h);
                self.cons(I64, n);
                self.op(o);
                self.set(h);
                self.get(h);
                self.num(XOR, I64);
            }
            self.free(h, I64);
        }
        self.free(l, I32);
    }
    fn ext(&mut self, k: u8) {
        match k & 7 {
            0 | 1 => {
                self.i32(if k & 3 == 0 { 0xff } else { 0xffff });
                self.op(AND);
            }
            4 => self.op(0xc0),
            5 => self.op(0xc1),
            _ => {}
        }
    }
    fn rel(&mut self, target: u32, n: usize) {
        self.relocs.to_mut().push(Reloc { at: self.code.n as u32, target });
        self.code.n += n;
    }
    fn bl(&mut self, target: CodeRef) {
        self.op(0x10);
        self.rel(target.bits(), 4);
    }
    /// Traps if what is on the stack is not 0.
    /// Panics if what is on the stack is not 0.
    fn trap(&mut self, g: &G, b: &Ir) {
        self.trap_if(g, b, false, None);
    }
    fn trap_if(&mut self, g: &G, b: &Ir, zero: bool, x: Option<[(u32, i64); 2]>) {
        if !self.says {
            self.test(false);
            return self.br(BR_IF, NONE - 1);
        }
        self.test(false);
        self.op2(IF, 0x40);
        self.fail(g, b, zero, x);
        self.op(END);
    }
    /// The panic of the current instruction. `zero`: see `places::record`; `x`: the locals with its operands, or `NONE`
    /// and what they are.
    fn fail(&mut self, g: &G, b: &Ir, zero: bool, x: Option<[(u32, i64); 2]>) {
        let Some(o) = crate::places::record(g, b, self.cur as usize, zero) else {
            return self.bl(QUIET);
        };
        // What is not in the message is not needed.
        let x = x.filter(|_| {
            b.at.binary_search_by_key(&self.cur, |a| a.i)
                .is_ok_and(|a| b.at[a].what() >= pn::INDEX)
        });
        self.op(0x41);
        self.rel(ROBJ | o, 5);
        let place = self.caller(b);
        if x.is_none() && place == NONE {
            return self.bl(FAIL);
        }
        let ins = b.insts[self.cur as usize];
        let k = if ins.op() == op::CHKNE {
            self.k(g, b, ins.ty)
        } else {
            g.pk
        };
        // The shortest way for most.
        if let (true, Some(x), I32, 0) = (place == NONE, x, wt(k), k & 4) {
            for x in x {
                if x.0 == NONE {
                    self.cons(I32, x.1);
                } else {
                    self.get(x.0);
                }
            }
            return self.bl(BOUNDS);
        }
        if place != NONE {
            self.get(place);
        } else {
            self.op(0x41);
            self.rel(ROBJ | o, 5);
        }
        for i in 0..2 {
            match x {
                None => self.cons(I64, 0),
                Some(x) if x[i].0 == NONE => self.cons(I64, x[i].1),
                Some(x) => {
                    self.get(x[i].0);
                    if wt(k) == I32 {
                        self.op(if k & 4 != 0 { EXT_S } else { EXT_U });
                    }
                }
            }
        }
        self.bl(REPORT);
    }
    /// Panics if `o` holds of the operands of `ins`, of kind `k`.
    fn check(&mut self, g: &G, b: &Ir, k: u8, o: Op, ins: Inst) {
        if !self.says {
            self.cmp(b, k, o, ins.a, ins.b);
            return self.br(BR_IF, NONE - 1);
        }
        let ty = wt(k);
        let one = |s: &mut Self, r: Ref| {
            if let Some(c) = b.cval(r) {
                (NONE, c)
            } else {
                (s.dup(b, r, ty), 0)
            }
        };
        let y = one(self, ins.b);
        let x = one(self, ins.a);
        for v in [x, y] {
            if v.0 == NONE {
                self.cons(ty, v.1);
            } else {
                self.get(v.0);
            }
        }
        let u = (k & 4 == 0) as u8;
        self.num(
            match o {
                op::EQ => EQ,
                op::NE => EQ + 1,
                op::GT => GT + u,
                _ => GE + u,
            },
            ty,
        );
        self.trap_if(g, b, false, Some([x, y]));
    }
    /// The local with the place that the current instruction tells, or `NONE` for its own.
    fn caller(&self, b: &Ir) -> u32 {
        if self.place != NONE && b.at.binary_search_by_key(&self.cur, |a| a.i).is_ok_and(|a| b.at[a].here()) {
            NONE
        } else {
            self.place
        }
    }
    /// Tells what is called next where that is, or `what` it says when it panics.
    fn tell(&mut self, g: &G, b: &Ir, what: bool) {
        let Some(o) = crate::places::record(g, b, self.cur as usize, false) else {
            return;
        };
        if what {
            self.op(0x41);
            self.rel(ROBJ | o, 5);
            self.op2(GSET, WHAT);
        }
        let place = self.caller(b);
        if place != NONE {
            self.get(place);
        } else {
            self.op(0x41);
            self.rel(ROBJ | o, 5);
        }
        self.op2(GSET, if what { WHERE } else { CALLER });
    }
    fn br(&mut self, o: u8, l: u32) {
        let i = if l == NONE - 1 || self.pos[l as usize] == NONE {
            1
        } else {
            self.ctrl
                .iter()
                .rposition(|x| *x & !THEN == l)
                .expect("target of a jump is open")
        };
        let d = self.ctrl.len() - 1 - i;
        self.opl(o, d as u32);
    }
    // ---- functions
    fn begin(&mut self) -> usize {
        let n = self.code.n;
        self.code.n += GAP;
        self.groups.clear();
        for l in &mut self.idle {
            l.clear();
        }
        self.dying.clear();
        self.st.clear();
        self.early.clear();
        (self.setat, self.condat, self.twice) = (0, 0, 0);
        n
    }
    /// Completes the function that `begin` began at `n0`: header, and moves the body up to it.
    fn end(&mut self, n0: usize, r0: usize, sig: Sig, insts: usize) {
        if self.cold {
            self.op(END);
            self.bl(CodeRef::routine(ROUTINE_PANIC));
            self.op(0);
        }
        self.op(END);
        let body = self.code.n - n0 - GAP;
        if self.nloc > 50_000 || body > 7_600_000 {
            fail(0, "unsupported: function too large for wasm");
        } // for all engines
        self.code.n = n0;
        let groups = std::mem::take(&mut self.groups);
        let size = |v: u32| (32 - (v | 1).leading_zeros()).div_ceil(7) as usize;
        let decl = size(groups.len() as u32) + groups.iter().map(|x| size(x.0) + 1).sum::<usize>();
        let h = size((decl + body) as u32) + decl;
        self.code.shift(n0 + GAP, n0 + h, body);
        self.leb((decl + body) as u32);
        self.leb(groups.len() as u32);
        for (n, t) in &groups {
            self.leb(*n);
            self.op(0x7f - t);
        }
        self.groups = groups;
        for r in &mut self.relocs.to_mut()[r0..] {
            r.at = r.at + h as u32 - GAP as u32;
        }
        self.code.n = n0 + h + body;
        self.fns.to_mut().push(FnStart::new(n0 as u32, sig));
        self.stats.insts += insts;
        self.stats.bytes += self.code.n - n0;
    }
    pub fn local(&mut self, ty: u8) -> u32 {
        if let Some(l) = self.idle[ty as usize].pop() {
            return l;
        }
        self.new_local(ty)
    }
    fn new_local(&mut self, ty: u8) -> u32 {
        match self.groups.last_mut() {
            Some(x) if x.1 == ty => x.0 += 1,
            _ => self.groups.push((1, ty)),
        }
        self.nloc += 1;
        self.nloc - 1
    }
    pub fn free(&mut self, l: u32, ty: u8) {
        self.idle[ty as usize].push(l);
    }
    /// Wasm locals whose last use was in the previous instruction can hold something else now.
    fn flush(&mut self) {
        while let Some((l, t)) = self.dying.pop() {
            self.free(l, t);
        }
    }
    fn order(&mut self, b: &Ir) {
        self.seq.clear();
        if b.hops.is_empty() {
            return;
        }
        let (mut hops, mut i) = (b.hops.to_vec(), 0);
        hops.sort_by_key(|h| h.0);
        while i < b.insts.len() {
            let h = hops.get(hops.partition_point(|h| h.0 as usize <= i));
            self.seq.extend(i as u32..h.map_or(b.insts.len() as u32, |h| h.0));
            i = h.map_or(b.insts.len(), |h| h.1 as usize);
        }
    }
    fn len(&self, b: &Ir) -> usize {
        if self.seq.is_empty() {
            b.insts.len()
        } else {
            self.seq.len()
        }
    }
    #[inline]
    fn sq(&self, p: usize) -> usize {
        if self.seq.is_empty() {
            p
        } else {
            (self.seq[p] & tree::INST) as usize
        }
    }
    /// Is label `l` what comes after `p`?
    fn falls(&self, b: &Ir, p: usize, l: u32) -> bool {
        p + 1 < self.len(b) && {
            let x = b.insts[self.sq(p + 1)];
            x.op() == op::LABEL && root(b, x.a) == l
        }
    }
    /// The next label.
    fn after(&self, b: &Ir, p: usize) -> usize {
        let mut j = p + 1;
        while j < self.len(b) && b.insts[self.sq(j)].op() != op::LABEL {
            j += 1;
        }
        j
    }
    /// Besides the kinds of locals: which blocks and loops to open where, from the order of the labels. A block ends at
    /// its label and begins at the start of the basic block of the first jump to it, a loop spans from its label to the
    /// last jump back; where two would cross, the later one begins earlier.
    fn nest(&mut self, g: &G, b: &Ir) {
        self.start.clear();
        self.evs.clear();
        self.top.clear();
        self.cold = false;
        let nl = b.labels.len();
        self.first.clear();
        self.first.resize(nl, NONE);
        self.last.clear();
        self.last.resize(nl, 0);
        self.pos.clear();
        self.pos.resize(nl, NONE);
        self.cnt.clear();
        self.cnt.resize(nl, 0);
        self.by.clear();
        self.by.resize(nl, NONE);
        self.prev.clear();
        self.prev.resize(nl, NONE);
        self.ifs.clear();
        self.ifs.resize(nl, NONE);
        self.ends.clear();
        self.rets = 0;
        let mut before = (0, NONE);
        let (n, mut p, mut bb) = (self.len(b), 0, 0u32);
        let jump = |s: &mut Self, l: u32, p: usize, bb: u32| {
            let l = root(b, l) as usize;
            if s.pos[l] != NONE {
                s.last[l] = p as u32 + 1;
            } else {
                if s.first[l] == NONE {
                    s.first[l] = bb;
                }
                s.cnt[l] = s.cnt[l].saturating_add(1);
            }
            s.evs.push((p as u32, l as u32));
        };
        while p < n {
            let i = self.sq(p);
            let ins = b.insts[i];
            // Locals for values that live longer than temporaries do have no type of their own.
            if ins.crosses() && ins.uses != 0 {
                let l = cross(b, i);
                if self.kinds[l] == 0 {
                    self.kinds[l] = self.made(g, b, i);
                }
            }
            match ins.op() {
                op::SET => {
                    let l = ins.a as usize;
                    if self.kinds[l] == 0 {
                        self.kinds[l] = match rk(ins.b) {
                            TMP => self.made(g, b, ri(ins.b)),
                            LOC => self.kinds[ri(ins.b)],
                            _ => 0,
                        };
                    }
                }
                op::LABEL => {
                    let l = root(b, ins.a) as usize;
                    if self.pos[l] == NONE {
                        self.pos[l] = p as u32;
                    }
                    if before.0 == p {
                        self.prev[l] = before.1;
                    }
                    bb = 2 * p as u32 + 1;
                    self.evs.push((p as u32, l as u32));
                }
                op::BRT | op::BRF => {
                    jump(self, ins.b, p, bb);
                    self.by[root(b, ins.b) as usize] = bb;
                    bb = 2 * p as u32 + 2;
                }
                op::JMP | op::TRAP | op::RET | op::RETG => {
                    if ins.op() == op::JMP && !self.falls(b, p, root(b, ins.a)) {
                        jump(self, ins.a, p, bb);
                    }
                    if ins.op() == op::TRAP && (ins.a, ins.b) != (0, 1) {
                        self.cold = !self.says;
                    }
                    if ins.op() == op::RET || ins.op() == op::RETG {
                        self.rets += 1;
                    }
                    p = self.after(b, p);
                    if ins.op() == op::JMP {
                        before = (p, root(b, ins.a));
                    }
                    continue;
                }
                o if o.row().does == op::Does::Checks => self.cold = !self.says,
                op::ACADDR if !self.cold && !self.says => {
                    self.cold =
                        g.kinsts[crate::ceval::inst(g, ConstId::at(ins.a), res(g, b.ltres, Ty::of_bits(ins.b)))].over
                }
                _ => {}
            }
            p += 1;
        }
        self.widen();
        for e in 0..self.evs.len() {
            let (i, l) = self.evs[e];
            let li = l as usize;
            if self.pos[li] == NONE {
                self.cold = true;
                continue;
            } // no label: nothing gets there
              // Positions: 2i is before instruction i, 2i + 1 after it.
            let (s, end) = if self.pos[li] == i {
                if self.first[li] == NONE {
                    continue;
                }
                (self.first[li], 2 * i)
            } else if self.last[li] == i + 1 {
                (2 * self.pos[li] + 1, 2 * i + 2)
            } else {
                continue;
            };
            let lp = self.pos[li] != i;
            let mut s = s;
            while let Some(&(x, y, _)) = self.top.last() {
                if y <= s {
                    break;
                }
                if x < s {
                    if lp {
                        fail(0, "jump into a loop");
                    }
                    s = x;
                }
                self.top.pop();
            }
            self.top.push((s, end, l));
            self.start.push((s, !end, l | (lp as u32) << 31));
            if lp {
                self.ends.push(i);
            }
        }
    }
    /// `'a: loop { for .. { continue 'a } .. }`: the last jump to `'a` can be before the last one of the loop in it.
    /// Then the outer loop ends with the inner one.
    fn widen(&mut self) {
        let mut l: Vec<(u32, u32, u32, u32)> = (0..self.last.len())
            .filter(|&i| self.last[i] != 0)
            .map(|i| (self.pos[i], self.last[i], i as u32, 0))
            .collect();
        if l.len() < 2 {
            return;
        }
        l.sort_unstable();
        let mut wider = false;
        for i in (0..l.len()).rev() {
            let mut k = i + 1;
            while k < l.len() && l[k].0 < l[i].1 {
                l[i].1 = l[i].1.max(l[k].1);
                k = l[k].3 as usize;
            }
            l[i].3 = k as u32;
            let x = l[i];
            if self.last[x.2 as usize] != x.1 {
                self.last[x.2 as usize] = x.1;
                self.evs.push((x.1 - 1, x.2));
                wider = true;
            }
        }
        // Of those that end at the same place the inner ones come first.
        if wider {
            let pos = &self.pos;
            self.evs.sort_by_key(|x| (x.0, !pos[x.1 as usize]));
        }
    }
    /// Which blocks become an `if`: the only jump to its end has a condition, and is in the basic block where the block
    /// would begin, with nothing between. Where the jump at the end of such a one leads to the end of the block around
    /// it, that is not needed: it is the `if` with an `else`.
    fn arms(&mut self) {
        for i in 0..self.start.len() {
            let (s, _, l) = self.start[i];
            if l >> 31 != 0
                || self.cnt[l as usize] != 1
                || self.by[l as usize] != s
                || self.start.get(i + 1).is_some_and(|x| x.0 == s)
            {
                continue;
            }
            let to = self.prev[l as usize];
            let whole = i != 0 && self.start[i - 1].0 == s && self.start[i - 1].2 == to;
            self.ifs[l as usize] = if whole { to } else { NONE - 1 };
        }
    }
    /// Is this jump the end of an `if` with an `else`?
    fn orelse(&self, b: &Ir, p: usize, l: u32) -> bool {
        let q = self.after(b, p);
        q < self.len(b) && {
            let k = root(b, b.insts[self.sq(q)].a) as usize;
            self.ifs[k] == l && self.pos[k] == q as u32
        }
    }
    fn unpend(&mut self) {
        while let Some(p) = self.st.pop() {
            if rk(p) == TMP {
                self.tmp[p as usize].k = Tk_::Dead;
            }
            self.op(DROP_);
        }
    }
    /// Opens what begins at positions up to `p`.
    fn open(&mut self, next: &mut usize, p: u32) {
        if *next >= self.start.len() || self.start[*next].0 > p {
            return;
        }
        self.spill(0);
        while *next < self.start.len() && self.start[*next].0 <= p {
            let l = self.start[*next].2;
            *next += 1;
            if l >> 31 == 0 && self.ifs[l as usize] != NONE
                || self
                    .start
                    .get(*next)
                    .is_some_and(|x| x.2 >> 31 == 0 && self.ifs[x.2 as usize] == l)
            {
                continue;
            }
            self.op2(if l >> 31 != 0 { LOOP } else { BLOCK }, 0x40);
            self.ctrl.push(l & !(1 << 31));
        }
    }
    /// Closes the loops whose last jump is instruction `i`.
    fn loops(&mut self, i: usize) {
        while let Some(&l) = self.ctrl.last() {
            if l >= THEN || self.last[l as usize] != i as u32 + 1 || self.pos[l as usize] > i as u32 {
                break;
            }
            self.spill(0);
            self.ctrl.pop();
            self.last[l as usize] = 0;
            self.op(END);
        }
    }
    /// Skips unreachable instructions after a jump.
    fn skip(&mut self, b: &Ir, i: usize, next: &mut usize) -> usize {
        for p in self.st.drain(..) {
            if rk(p) == TMP {
                self.tmp[p as usize].k = Tk_::Dead;
            }
        }
        self.loops(i);
        let j = self.after(b, i);
        self.open(next, 2 * j as u32);
        j
    }
    /// The kind of what an instruction makes.
    fn made(&self, g: &G, b: &Ir, i: usize) -> u8 {
        let ins = b.insts[i];
        match ins.op() {
            op::SIZEOF if ins.a == intr::LANES as u32 => 3,
            op::CALL | op::CALLG => {
                let t = res(g, b.ltres, ins.ty);
                if mods(t) != 0 {
                    g.pk
                } else {
                    self.kt(g, t)
                }
            }
            o => match o.gives() {
                Gives::Own => self.k(g, b, ins.ty),
                Gives::Bool => 8,
                Gives::Discriminant => 15,
                Gives::Word | Gives::Nothing => g.pk,
            },
        }
    }
    fn homes(&mut self, g: &G, b: &Ir, rt: Ty) -> Sig {
        let n = b.locals.len();
        self.leaf = b.ncalls == 0;
        self.home.clear();
        self.home.resize(n, 0);
        // Parameters, whose locals may turn out to be unused or to be in memory: 1 << 30 marks those that have a place.
        const P: i32 = 1 << 30;
        let mut s = (result(g, rt), vec![]);
        let c = b.cabi.then(|| {
            classify(
                g,
                &b.params
                    .iter()
                    .map(|l| res(g, b.ltres, b.locals[(*l & !REST) as usize].ty))
                    .collect::<Vec<_>>(),
                rt,
            )
        });
        match c.as_ref().map(|c| c.ret.by) {
            Some(By::One(k)) => s.0 = 1 + wt(k) as u64,
            Some(By::Ref) => s.0 = 0,
            _ => {}
        }
        let mut np = 0;
        let mut param = |ty: u8| {
            add(&mut s, np, ty);
            np += 1;
            np as i32 - 1 | P
        };
        if let Some(c) = &c {
            if c.ret.by == By::Ref {
                self.home[ri(b.sret)] = param(I32);
            }
            for (a, l) in c.args.iter().zip(b.params) {
                let l = l & !REST;
                if a.by == By::Two {
                    param(I64);
                    self.home[l as usize] = param(I64);
                } else if a.by != By::None {
                    self.home[l as usize] = param(match a.by {
                        By::Val => wt(a.lay.kind),
                        By::One(k) => wt(k),
                        _ => I32,
                    });
                }
            }
        } else {
            for &p in b.params {
                let l = (p & 0x3fff_ffff) as usize;
                let i = param(match p >> 30 {
                    PM_REG => wt(self.kinds[l]),
                    PM_LO => match g.layout(g.inner(res(g, b.ltres, b.locals[l].ty))).kind {
                        0 => I32,
                        k => wt(k),
                    },
                    _ => I32,
                });
                if p >> 30 == PM_REG {
                    self.home[l] = i;
                }
            }
            if agg(g, rt) {
                self.home[ri(b.sret)] = param(I32);
            }
        }
        self.cpar = c;
        self.nloc = np as u32;
        // The others: those of i32, the frame's address, those of i64.
        self.al = 0;
        let (mut mem, mut framed, mut pair, mut long, mut short, mut fls) = (0u32, 0, false, 0, 0, vec![]);
        for (i, l) in b.locals.iter().enumerate() {
            if l.end == 0 && l.weight == 0 && !pair {
                self.home[i] = i32::MAX;
                continue;
            }
            let k = &mut self.kinds[i];
            if *k == 0 {
                *k = g.pk;
            }
            if l.flags & DFLAG != 0 {
                *k = 8;
                if l.ty != Ty::NONE && !g.needs_drop(res(g, b.ltres, l.ty)) {
                    self.home[i] = i32::MAX;
                    continue;
                }
            } else if l.flags & MEM != 0 || pair {
                let lay = if l.ty == Ty::NONE {
                    Layout { size: g.pw, lg: g.pk & 3, kind: g.pk }
                } else {
                    g.layout(res(g, b.ltres, l.ty))
                };
                let al = lay.align();
                if al > 16 {
                    self.al = self.al.max(al);
                }
                let at = (mem as u64).next_multiple_of(al as u64);
                if at + lay.size as u64 > crate::cg::LARGEST_FRAME as u64 {
                    self.too_large = true;
                    self.home[i] = !0;
                } else {
                    self.home[i] = !(at as i32);
                    mem = at as u32 + lay.size;
                }
                framed = 1;
                pair = l.flags & PAIR != 0;
                continue;
            }
            let h = &mut self.home[i];
            if *h & P != 0 {
                *h &= !P;
            } else if wt(*k) == I32 {
                *h = (np + short) as i32;
                short += 1;
            } else if *k & FL != 0 {
                fls.push((wt(*k), i));
            } else {
                *h = P | long;
                long += 1;
            }
        }
        self.frame = (mem.max(framed) + 15) & !15; // what has no size needs an address too
        if self.frame != 0 {
            self.fp = (np + short) as u32;
            short += 1;
        }
        if self.al != 0 {
            self.osp = (np + short) as u32;
            short += 1;
        }
        if short != 0 {
            self.groups.push((short as u32, I32));
        }
        if long != 0 {
            self.groups.push((long as u32, I64));
            let d = (np + short) as i32 - P;
            for h in &mut self.home {
                if *h & P != 0 && *h > 0 && *h != i32::MAX {
                    *h += d;
                }
            }
        }
        self.nloc += short as u32 + long as u32;
        for (t, i) in fls {
            self.home[i] = self.new_local(t) as i32;
        }
        sig(s)
    }
    fn enter(&mut self, g: &G, b: &Ir) {
        if self.frame != 0 {
            self.op2(GGET, 0);
            if self.al != 0 {
                self.tee(self.osp);
            }
            self.i32(self.frame as i32);
            self.op(SUB);
            if self.al != 0 {
                self.i32(-(self.al as i32));
                self.op(AND);
            }
            if self.leaf {
                self.opl(SETL, self.fp);
            } else {
                self.tee(self.fp);
                self.op2(GSET, 0);
            }
        }
        if let Some(c) = self.cpar.take() {
            for (a, l) in c.args.iter().zip(b.params) {
                let l = l & !REST;
                let h = self.home[l as usize];
                if h >= 0 || a.by == By::None {
                    continue;
                }
                match a.by {
                    By::Ref => self.copy((self.fp, !h), (a.reg, 0), a.lay.size),
                    By::One(k) => {
                        self.get(self.fp);
                        self.get(a.reg);
                        self.mem(true, k, !h);
                    }
                    By::Two => {
                        for w in 0..2 {
                            self.get(self.fp);
                            self.get(a.reg + w);
                            self.mem(true, KPTR, !h + 8 * w as i32);
                        }
                    }
                    _ => {
                        self.get(self.fp);
                        self.get(a.reg);
                        self.mem(true, a.lay.kind, !h);
                    }
                }
            }
        } else {
            for (i, &p) in b.params.iter().enumerate() {
                let l = (p & 0x3fff_ffff) as usize;
                let (h, i) = (self.home[l], i as u32);
                if h >= 0 {
                    continue;
                }
                let t = res(g, b.ltres, b.locals[l].ty);
                match p >> 30 {
                    PM_REG => {
                        self.get(self.fp);
                        self.get(i);
                        self.mem(true, self.kinds[l], !h);
                    }
                    PM_LO => {
                        let k = if g.is_fat(g.inner(t)) { g.pk } else { self.kt(g, t) };
                        self.get(self.fp);
                        self.get(i);
                        self.mem(true, k, !h);
                    }
                    PM_HI => {
                        self.get(self.fp);
                        self.get(i);
                        self.mem(true, g.pk, !h + 4);
                    }
                    _ => self.copy((self.fp, !h), (i, 0), g.layout(t).size),
                }
            }
        }
        if b.ndrops != 0 {
            for (i, l) in b.locals.iter().enumerate() {
                if l.flags & DFLAG != 0 && l.starts == Starts::ON && self.home[i] != i32::MAX {
                    self.i32(1);
                    self.set(self.home[i] as u32);
                }
            }
        }
    }
    /// Gives the frame back; leaves alone what is on the stack.
    fn leave(&mut self) {
        if self.al != 0 && self.frame != 0 {
            if !self.leaf {
                self.get(self.osp);
                self.op2(GSET, 0);
            }
        } else if self.frame != 0 && !self.leaf {
            self.get(self.fp);
            self.i32(self.frame as i32);
            self.op(ADD);
            self.op2(GSET, 0);
        }
    }
    // ---- operands
    fn k(&self, g: &G, b: &Ir, t: Ty) -> u8 {
        if mods(t) != 0 {
            g.pk
        } else {
            g.layout(res(g, b.ltres, t)).kind
        }
    }
    /// Of a value that travels.
    fn kt(&self, g: &G, t: Ty) -> u8 {
        g.layout(g.inner(t)).kind
    }
    fn is_tmp(b: &Ir, r: Ref) -> bool {
        rk(r) == TMP && !b.insts[ri(r)].crosses()
    }
    pub fn pending(&self, b: &Ir, r: Ref) -> bool {
        Self::is_tmp(b, r) && self.tmp[ri(r)].k == Tk_::Stack
    }
    /// Is `y` on the stack, and `x` not, or above it?
    fn swapped(&self, b: &Ir, x: Ref, y: Ref) -> bool {
        self.pending(b, y)
            && (!self.pending(b, x) || {
                let at = |r: Ref| self.st.iter().rposition(|t| *t == r);
                at(y) < at(x)
            })
    }
    /// Moves the temporaries on the stack from the `from`th on to locals.
    pub fn spill(&mut self, from: usize) {
        while self.st.len() > from {
            let t = self.st.pop().unwrap() as usize;
            if rk(t as u32) != TMP {
                self.op(DROP_);
                continue;
            }
            let ty = self.tmp[t].ty;
            let l = self.local(ty);
            self.set(l);
            (self.tmp[t].k, self.tmp[t].n, self.tmp[t].own) = (Tk_::Local, l, true);
            self.stats.spills += 1;
        }
    }
    /// See `Cg::read_again`.
    fn read_again(&mut self, b: &Ir, r: Ref) {
        if Self::is_tmp(b, r) && self.uses[ri(r)] != 255 {
            self.uses[ri(r)] += 1;
        }
    }
    fn done(&mut self, t: usize) {
        if self.uses[t] == 255 {
            return;
        }
        if self.uses[t] == 0 {
            crate::cg::used_up(t);
        }
        self.uses[t] -= 1;
        if self.uses[t] == 0 {
            let x = self.tmp[t];
            if x.k == Tk_::Local && x.own {
                self.dying.push((x.n, x.ty));
            }
            self.tmp[t].k = Tk_::Dead;
        }
    }
    /// Pushes an operand that is not pending. If `lazy`, returns what must still be added to it.
    pub fn push(&mut self, b: &Ir, o: Opd, lazy: bool) -> i32 {
        let mut off = 0;
        let l = match rk(o.r) {
            TMP => {
                let t = ri(o.r);
                if b.insts[t].crosses() {
                    Some(cross(b, t))
                } else {
                    let x = self.tmp[t];
                    match x.k {
                        Tk_::Local => self.get(x.n),
                        Tk_::Frame => self.get(self.fp),
                        _ => self.cons(x.ty, 0),
                    }
                    off = x.off;
                    self.done(t);
                    None
                }
            }
            LOC => Some(ri(o.r)),
            IMM | BIG => {
                self.cons(o.ty, b.cval(o.r).unwrap());
                None
            }
            ADDR => {
                self.get(self.fp);
                off = !self.home[ri(o.r)];
                None
            }
            _ => {
                self.op(0x41);
                self.rel(ROBJ | ri(o.r) as u32, 5);
                None
            }
        };
        if let Some(l) = l {
            let h = self.home[l];
            if h == i32::MAX {
                self.cons(wt(self.kinds[l]), 0);
            } else if h >= 0 {
                self.get(h as u32);
            } else {
                self.get(self.fp);
                self.mem(false, self.kinds[l], !h);
            }
        }
        if o.load != 0 {
            self.mem(false, o.load, off + o.off);
            for _ in 0..o.more {
                self.mem(false, o.load, 0);
            }
            return 0;
        }
        off += o.off;
        if lazy && off >= 0 {
            return off;
        }
        self.addi(off);
        0
    }
    /// Is `r` the address of what is in a local of wasm, or nowhere? Drop flags are, and with `-O` a coroutine loads
    /// and stores its flags like memory, to keep them in its frame while it waits.
    fn in_local(&self, r: Ref) -> bool {
        rk(r) == ADDR && self.home[ri(r)] >= 0
    }
    /// Operand `k` of instruction `i` goes on the stack now; `take` finds it there, unless something else had to go to
    /// locals.
    fn ahead(&mut self, g: &G, b: &Ir, i: usize, k: usize) {
        let ins = b.insts[i];
        let r = match ins.op() {
            op::SET => mk(ADDR, ins.a),
            op::CALL => {
                let n = (b.extra[ins.b as usize] & NARGS) as usize;
                b.extra[ins.b as usize + if k == n { 1 } else { 2 + k }]
            }
            _ => ins.a,
        };
        let wait = matches!(ins.op(), op::SET | op::STORE);
        let (mut off, mut ty) = (0, 255); // only a constant has a type here
        if Self::is_tmp(b, r) {
            let x = self.tmp[ri(r)];
            match x.k {
                Tk_::Local => self.get(x.n),
                Tk_::Frame => self.get(self.fp),
                _ => return,
            }
            off = x.off;
            if off < 0 {
                self.addi(off);
                off = 0;
            }
        } else if rk(r) == ADDR {
            if self.in_local(r) {
                return;
            }
            self.get(self.fp);
            off = !self.home[ri(r)];
        } else {
            ty = if ins.op() == op::SUB || ins.op() == op::WSUB {
                wt(self.k(g, b, ins.ty))
            } else {
                I32
            };
            self.push(b, od(r, ty), false);
        }
        if !wait {
            self.addi(off);
        }
        self.st.push(mk(EARLY_, self.early.len() as u32));
        self.early.push((r, wait && off != 0, ty));
    }
    /// Gets all operands on the stack in order; those that are pending there already in this order stay. Returns what
    /// must still be added to the first.
    fn take(&mut self, b: &Ir, ops: &[Opd]) -> i32 {
        let n = ops.len();
        let j = if self.st.is_empty() {
            0
        } else {
            loop {
                let mut j = n.min(self.st.len());
                // Only the first can wait for its offset, and the last of those on the stack gets it now.
                while j > 0
                    && !(0..j).all(|i| {
                        let t = self.st[self.st.len() - j + i];
                        ops[i].load == 0
                            && if rk(t) != EARLY_ {
                                ops[i].r == t && (i == 0 || i + 1 == j || self.tmp[ri(t)].off + ops[i].off == 0)
                            } else {
                                let e = self.early[ri(t)];
                                e.0 == ops[i].r
                                    && (e.2 == 255 || e.2 == ops[i].ty)
                                    && ops[i].off == 0
                                    && (!e.1 || i == 0)
                            }
                    })
                {
                    j -= 1;
                }
                match ops[j..]
                    .iter()
                    .filter(|o| self.pending(b, o.r))
                    .map(|o| self.st.iter().position(|t| *t == o.r).unwrap())
                    .min()
                {
                    Some(p) => self.spill(p),
                    None => break j,
                }
            }
        };
        let mut off = 0;
        for i in 0..j {
            let t = self.st[self.st.len() - j + i];
            if rk(t) == EARLY_ {
                let (r, wait, _) = self.early[ri(t)];
                if wait {
                    off = if rk(r) == ADDR {
                        !self.home[ri(r)]
                    } else {
                        self.tmp[ri(r)].off
                    };
                }
                if Self::is_tmp(b, r) {
                    self.done(ri(r));
                }
                continue;
            }
            let t = ri(ops[i].r);
            let o = self.tmp[t].off + ops[i].off;
            if i == 0 && o >= 0 {
                off = o;
            } else if i + 1 == j {
                self.addi(o);
            } else if o != 0 {
                fail(0, "negative offset");
            }
            self.tmp[t].k = Tk_::Dead;
            self.uses[t] = 0;
        }
        self.st.truncate(self.st.len() - j);
        for (i, o) in ops.iter().enumerate().skip(j) {
            let r = self.push(b, *o, i == 0);
            if i == 0 {
                off = r;
            }
        }
        off
    }
    /// Like `take` for one, with nothing left to add.
    fn take1(&mut self, b: &Ir, r: Ref, ty: u8) {
        let o = self.take(b, &[od(r, ty)]);
        self.addi(o);
    }
    fn take2(&mut self, b: &Ir, x: Ref, y: Ref, ty: u8) {
        if !Self::is_tmp(b, x) && rk(x) != ADDR || Self::is_tmp(b, x) && self.tmp[ri(x)].off == 0 {
            let o = self.take(b, &[od(x, ty), od(y, ty)]);
            debug_assert!(o == 0);
        } else {
            let l = self.dup(b, x, ty);
            self.take1(b, y, ty);
            let t = self.local(ty);
            self.set(t);
            self.get(l);
            self.get(t);
            self.dying.push((t, ty));
        }
    }
    /// The wasm local that has operand `r`; valid during this instruction.
    fn dup(&mut self, b: &Ir, r: Ref, ty: u8) -> u32 {
        if !self.pending(b, r) {
            let l = match rk(r) {
                TMP if b.insts[ri(r)].crosses() => self.home[cross(b, ri(r))],
                TMP => {
                    let x = self.tmp[ri(r)];
                    if x.k == Tk_::Local && x.off == 0 {
                        self.done(ri(r));
                        x.n as i32
                    } else {
                        -1
                    }
                }
                LOC => self.home[ri(r)],
                _ => -1,
            };
            if l >= 0 && l != i32::MAX {
                return l as u32;
            }
        }
        self.take1(b, r, ty);
        let l = self.local(ty);
        self.set(l);
        self.dying.push((l, ty));
        l
    }
    /// The same for an address.
    pub fn at(&mut self, b: &Ir, r: Ref) -> At {
        if rk(r) == ADDR {
            return (self.fp, !self.home[ri(r)]);
        }
        if Self::is_tmp(b, r) && self.tmp[ri(r)].off >= 0 {
            let x = self.tmp[ri(r)];
            match x.k {
                Tk_::Frame => {
                    self.done(ri(r));
                    return (self.fp, x.off);
                }
                Tk_::Local => {
                    self.done(ri(r));
                    return (x.n, x.off);
                }
                _ => {}
            }
            let o = self.take(b, &[od(r, I32)]);
            let l = self.local(I32);
            self.set(l);
            self.dying.push((l, I32));
            return (l, o);
        }
        (self.dup(b, r, I32), 0)
    }
    /// The operand is not needed after all.
    pub fn drop1(&mut self, b: &Ir, r: Ref) {
        if !Self::is_tmp(b, r) || self.uses[ri(r)] == 0 {
            return;
        }
        if self.pending(b, r) {
            let p = self.st.iter().position(|t| *t == r).unwrap();
            self.spill(p + 1);
            self.st.pop();
            self.op(DROP_);
            self.tmp[ri(r)].k = Tk_::Dead;
            self.uses[ri(r)] = 0;
        } else {
            self.done(ri(r));
        }
    }
    /// The result of instruction `i` is on the stack, but for `off`.
    pub fn out(&mut self, b: &Ir, i: usize, ty: u8, mut off: i32) {
        let ins = b.insts[i];
        if ins.crosses() && ins.uses != 0 {
            let h = self.home[cross(b, i)];
            if h == i32::MAX {
                self.op(DROP_);
            } else {
                self.addi(off);
                if h >= 0 {
                    self.set(h as u32);
                } else {
                    let t = self.local(ty);
                    self.set(t);
                    self.get(self.fp);
                    self.get(t);
                    self.mem(true, [10, 11, KF32, KF64][ty as usize], !h);
                    self.free(t, ty);
                }
            }
            return;
        }
        if self.uses[i] == 0 {
            return self.op(DROP_);
        }
        if off < 0 {
            self.addi(off);
            off = 0;
        }
        self.tmp[i] = Tmp { k: Tk_::Stack, ty, own: true, n: 0, off };
        if self.uses[i] == 1 {
            self.st.push(i as u32);
        } else {
            let l = self.local(ty);
            self.set(l);
            (self.tmp[i].k, self.tmp[i].n) = (Tk_::Local, l);
        }
    }
    /// Result `i` = pointer `x` + `off`.
    fn address(&mut self, b: &Ir, i: usize, x: Ref, off: i32) {
        let ins = b.insts[i];
        let fo = if rk(x) == ADDR {
            Some(!self.home[ri(x)])
        } else if Self::is_tmp(b, x) && self.tmp[ri(x)].k == Tk_::Frame {
            Some(self.tmp[ri(x)].off)
        } else {
            None
        };
        if let Some(o) = fo.filter(|_| !ins.crosses()) {
            self.drop1(b, x);
            self.tmp[i] = Tmp { k: Tk_::Frame, ty: I32, own: false, n: 0, off: o + off };
            return;
        }
        let o = self.take(b, &[od(x, I32)]);
        self.out(b, i, I32, o + off);
    }
    fn cmp(&mut self, b: &Ir, k: u8, o: Op, x: Ref, y: Ref) {
        let ty = wt(k);
        // In the order that keeps what is pending on the stack.
        let (x, y, o) = if self.swapped(b, x, y) {
            (
                y,
                x,
                match o {
                    op::LT => op::GT,
                    op::GT => op::LT,
                    op::LE => op::GE,
                    op::GE => op::LE,
                    _ => o,
                },
            )
        } else {
            (x, y, o)
        };
        if ty < F32 && b.cval(y) == Some(0) && matches!(o, op::EQ | op::NE) {
            self.take1(b, x, ty);
            self.num(EQZ, ty);
            if o == op::NE {
                self.num(EQZ, I32);
            }
            return;
        }
        self.take2(b, x, y, ty);
        if ty >= F32 {
            return self.op(0x5b
                + (ty - F32) * 6
                + match o {
                    op::EQ => 0,
                    op::NE => 1,
                    op::LT => 2,
                    op::GT => 3,
                    op::LE => 4,
                    _ => 5,
                });
        }
        let u = (k & 4 == 0) as u8;
        self.num(
            match o {
                op::EQ => EQ,
                op::NE => EQ + 1,
                op::LT => LT + u,
                op::GT => GT + u,
                op::LE => LE + u,
                _ => GE + u,
            },
            ty,
        );
    }
    /// Copies `n` bytes.
    fn copy(&mut self, d: At, s: At, n: u32) {
        if n > 32 {
            self.get(d.0);
            self.addi(d.1);
            self.get(s.0);
            self.addi(s.1);
            self.i32(n as i32);
            self.op2(0xfc, 10);
            return self.op2(0, 0);
        }
        let mut o = 0;
        for k in [3u8, 2, 1, 0] {
            while n - o >= 1 << k {
                self.get(d.0);
                self.get(s.0);
                self.mem(false, k, s.1 + o as i32);
                self.mem(true, k, d.1 + o as i32);
                o += 1 << k;
            }
        }
    }
    fn store(&mut self, b: &Ir, k: u8, a: Opd, v: Opd) {
        let off = self.take(b, &[a, v]);
        self.mem(true, k, off);
    }
    /// Counts down from `n`, and does `f` as often.
    fn each(&mut self, n: u32, f: impl FnOnce(&mut Self, u32)) {
        if n == 0 {
            return;
        }
        let c = self.local(I32);
        self.i32(n as i32);
        self.set(c);
        self.op2(LOOP, 0x40);
        f(self, c);
        self.get(c);
        self.i32(1);
        self.op(SUB);
        self.tee(c);
        self.op2(BR_IF, 0);
        self.op(END);
        self.free(c, I32);
    }
    fn fill(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let e = ins.a as usize;
        let l = g.layout(res(g, b.ltres, ins.ty));
        let (dp, doff, val, cnt) =
            (b.extra[e], b.extra[e + 1] as i32, b.extra[e + 2], g.flen(b.ltres, Len::of_bits(b.extra[e + 3]), l.size));
        if l.size == 0 || cnt == 0 {
            self.drop1(b, dp);
            self.drop1(b, val);
            return;
        }
        let scalar = l.kind != 0 && !ins.is_from_address();
        let v = b.cval(val);
        if scalar && (l.size == 1 || v == Some(0)) {
            let (v, dying) = if v.is_none() {
                (self.dup(b, val, I32), true)
            } else {
                (0, false)
            };
            let d = self.at(b, dp);
            self.get(d.0);
            self.addi(d.1 + doff);
            if dying {
                self.get(v);
            } else {
                self.i32(b.cval(val).unwrap() as u8 as i32);
            }
            self.i32((cnt * l.size) as i32);
            self.op2(0xfc, 11);
            return self.op(0);
        }
        let ty = wt(l.kind);
        let (v, s) = if scalar {
            (self.dup(b, val, ty), (0, 0))
        } else {
            (0, self.at(b, val))
        };
        let d = self.at(b, dp);
        let p = self.local(I32);
        self.get(d.0);
        self.addi(d.1 + doff);
        self.set(p);
        self.each(cnt, |c, _| {
            if scalar {
                c.get(p);
                c.get(v);
                c.mem(true, l.kind, 0);
            } else {
                c.copy((p, 0), s, l.size);
            }
            c.get(p);
            c.addi(l.size as i32);
            c.set(p);
        });
        self.free(p, I32);
    }
    fn value(&mut self, g: &G, b: &Ir, i: usize) {
        let mut ins = b.insts[i];
        let (x, y) = (ins.a, ins.b);
        match ins.op() {
            op::PADD => return self.address(b, i, x, y as i32),
            op::FIELD => return self.address(b, i, x, g.field_off(res(g, b.ltres, ins.ty), y) as i32),
            op::ELEM => {
                let sz = g.layout(res(g, b.ltres, ins.ty)).size;
                if let Some(c) = b.cval(y) {
                    let o = c.wrapping_mul(sz as i64);
                    if (0..1 << 30).contains(&o) {
                        return self.address(b, i, x, o as i32);
                    }
                }
                let off = if self.pending(b, y) && !self.pending(b, x) {
                    self.take1(b, y, I32);
                    self.scale(sz);
                    let o = self.push(b, od(x, I32), true);
                    self.op(ADD);
                    o
                } else {
                    let o = self.take(b, &[od(x, I32), od(y, I32)]);
                    self.scale(sz);
                    self.op(ADD);
                    o
                };
                return self.out(b, i, I32, off);
            }
            op::ISVAR => {
                self.on_variant(g, b, ins);
                return self.out(b, i, I32, 0);
            }
            op::DISC => {
                self.disc(g, b, ins);
                return self.out(b, i, I64, 0);
            }
            // The only one of them that is a `u64`.
            op::SIZEOF if ins.a == intr::LANES as u32 => {
                let v = g.about(ins.a, res(g, b.ltres, ins.ty));
                self.cons(I64, v as i64);
                return self.out(b, i, I64, 0);
            }
            op::SIZEOF => {
                self.i32(g.about(ins.a, res(g, b.ltres, ins.ty)) as i32);
                return self.out(b, i, I32, 0);
            }
            op::ACONST | op::ACADDR => {
                let v = crate::ceval::inst(g, ConstId::at(x), res(g, b.ltres, Ty::of_bits(y)));
                if g.kinsts[v].over {
                    self.i32(1);
                    self.trap(g, b);
                }
                let ty = if ins.op() == op::ACONST {
                    let ty = wt(self.k(g, b, ins.ty));
                    self.cons(ty, g.kinsts[v].val);
                    ty
                } else {
                    let o = crate::ceval::obj(g, v);
                    self.op(0x41);
                    self.rel(ROBJ | o, 5);
                    I32
                };
                return self.out(b, i, ty, 0);
            }
            op::PICK => {
                let k = b.insts[ri(x)];
                let own = g.kinsts[crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b)))].holds
                    != Holds::NOTHING;
                self.take2(b, x, y, I32);
                self.i32(own as i32 ^ 1);
                self.op(0x1b);
                return self.out(b, i, I32, 0);
            }
            op::FNADDR if x != 0 => {
                let o = g.data_of(x, res(g, b.ltres, Ty::of_bits(y)), self.depth + 1);
                self.op(0x41);
                self.rel(ROBJ | o, 5);
                return self.out(b, i, I32, 0);
            }
            op::FNADDR => {
                let t = RelocTarget::Address(g.code_of(res(g, b.ltres, Ty::of_bits(y)), self.depth + 1)).bits();
                self.op(0x41);
                self.rel(t, 5);
                return self.out(b, i, I32, 0);
            }
            _ => {}
        }
        let k = self.k(g, b, ins.ty);
        if k & FL != 0 && !matches!(ins.op(), op::LOAD | op::comparison!())
            || ins.op() == op::CAST && self.k(g, b, Ty::of_bits(y)) & FL != 0
            || ins.op() == op::BITS
        {
            return self.fvalue(g, b, i, k);
        }
        let (ty, small, sg) = (wt(k), k & 3 < 2, k & 4 != 0);
        let u = !sg as u8;
        let bits = 8i64 << (k & 3);
        let nochk = b.nochk(g);
        if nochk {
            ins.op = ins.op().wraps().into();
        }
        match ins.op() {
            op::LOAD if self.in_local(x) => match self.home[ri(x)] {
                i32::MAX => self.i32(0),
                h => self.get(h as u32),
            },
            op::LOAD => {
                let o = self.take(b, &[od(x, I32)]);
                self.mem(false, k, o + y as i32);
            }
            op::CAST => {
                let from = self.k(g, b, Ty::of_bits(y));
                self.take1(b, x, wt(from));
                if b.cval(x).is_some() && y == ins.ty.bits() {
                    return self.out(b, i, ty, 0);
                }
                match (wt(from), ty) {
                    (I32, I64) => self.op(if from & 4 != 0 { EXT_S } else { EXT_U }),
                    (I64, I32) => self.op(WRAP),
                    _ => {}
                }
                if small && (k & 3 <= from & 3 || from & 4 != 0 && !sg) && (k & 7) != (from & 7) {
                    self.ext(k);
                }
            }
            op::comparison!() => {
                self.cmp(b, k, ins.op(), x, y);
                return self.out(b, i, I32, 0);
            }
            op::UN => {
                self.take1(b, x, ty);
                self.op([0x69, 0x67, 0x68][y as usize] + 18 * (ty == I64) as u8);
            }
            op::ROR => {
                self.take2(b, x, y, ty);
                self.op(if ty == I64 { 0x8a } else { 0x78 });
            }
            op::UMULH => {
                const LOW: i64 = 0xffff_ffff;
                let n = self.dup(b, x, I64);
                let m = self.dup(b, y, I64);
                let middle = self.local(I64);
                let half = |this: &mut Self, l: u32, high: bool| {
                    this.get(l);
                    this.cons(I64, if high { 32 } else { LOW });
                    this.num(if high { SHR + 1 } else { AND }, I64);
                };
                let product = |this: &mut Self, high: [bool; 2]| {
                    half(this, n, high[0]);
                    half(this, m, high[1]);
                    this.num(MUL, I64);
                };
                product(self, [true, true]);
                product(self, [true, false]);
                product(self, [false, false]);
                self.cons(I64, 32);
                self.num(SHR + 1, I64);
                self.num(ADD, I64);
                self.set(middle);
                half(self, middle, true);
                self.num(ADD, I64);
                product(self, [false, true]);
                half(self, middle, false);
                self.num(ADD, I64);
                self.cons(I64, 32);
                self.num(SHR + 1, I64);
                self.num(ADD, I64);
                self.free(middle, I64);
            }
            op::NOT => {
                if res(g, b.ltres, ins.ty) == t::BOOL {
                    self.take1(b, x, ty);
                    self.num(EQZ, I32);
                } else {
                    self.take1(b, x, ty);
                    self.cons(ty, if small && !sg { (1 << bits) - 1 } else { -1 });
                    self.num(XOR, ty);
                }
            }
            op::WNEG => {
                let l = self.dup(b, x, ty);
                self.cons(ty, 0);
                self.get(l);
                self.num(SUB, ty);
                if small {
                    self.ext(k);
                }
            }
            op::NEG => {
                let l = self.dup(b, x, ty);
                self.get(l);
                self.cons(ty, -1 << (bits - 1));
                self.num(EQ, ty);
                self.trap(g, b);
                self.cons(ty, 0);
                self.get(l);
                self.num(SUB, ty);
            }
            op::ADD | op::SUB | op::MUL => self.checked(g, b, ins.op(), k, x, y),
            op::WADD | op::WSUB | op::WMUL | op::AND | op::OR | op::XOR => {
                let o = match ins.op() {
                    op::WADD => ADD,
                    op::WSUB => SUB,
                    op::WMUL => MUL,
                    op::AND => AND,
                    op::OR => OR,
                    _ => XOR,
                };
                let (x, y) = if o != SUB && self.swapped(b, x, y) {
                    (y, x)
                } else {
                    (x, y)
                };
                self.take2(b, x, y, ty);
                self.num(o, ty);
                if small && o < AND {
                    self.ext(k);
                }
            }
            op::DIV | op::REM => {
                let o = if ins.op() == op::DIV { DIV } else { REM } + u;
                match b.cval(y) {
                    Some(v) if v != 0 && !(sg && v == -1) => {
                        self.take2(b, x, y, ty);
                        self.num(o, ty);
                    }
                    c => {
                        let m = self.dup(b, y, ty);
                        let n = self.dup(b, x, ty);
                        if c != Some(-1) {
                            self.get(m);
                            self.num(EQZ, ty);
                            self.trap_if(g, b, true, None);
                        }
                        if sg {
                            self.get(n);
                            self.cons(ty, -1 << (bits - 1));
                            self.num(EQ, ty);
                            self.get(m);
                            self.cons(ty, -1);
                            self.num(EQ, ty);
                            self.op(AND);
                            self.trap(g, b);
                        }
                        self.get(n);
                        self.get(m);
                        self.num(o, ty);
                    }
                }
            }
            op::SHL | op::SHR => {
                let o = if ins.op() == op::SHL { SHL } else { SHR + u };
                match b.cval(y).map(|v| if nochk { v & (bits - 1) } else { v }) {
                    Some(v) if (0..bits).contains(&v) => {
                        self.take1(b, x, ty);
                        if v != 0 {
                            self.cons(ty, v);
                            self.num(o, ty);
                        }
                    }
                    _ => {
                        let yt = self.wty(b, y);
                        let m = self.dup(b, y, yt);
                        if !nochk && !b.below(y, bits as u32) {
                            self.get(m);
                            self.cons(yt, bits);
                            self.num(GE + 1, yt);
                            self.trap(g, b);
                        }
                        self.take1(b, x, ty);
                        self.get(m);
                        if nochk && small && !b.below(y, bits as u32) {
                            self.cons(yt, bits - 1);
                            self.num(AND, yt);
                        }
                        match (yt, ty) {
                            (I32, I64) => self.op(EXT_U),
                            (I64, I32) => self.op(WRAP),
                            _ => {}
                        }
                        self.num(o, ty);
                    }
                }
                if small && o == SHL {
                    self.ext(k);
                }
            }
            other => unreachable!("no instruction for {other:?}"),
        }
        self.out(b, i, ty, 0);
    }
    /// A value whose operands or result are floats.
    #[inline(never)]
    fn fvalue(&mut self, g: &G, b: &Ir, i: usize, k: u8) {
        let ins = b.insts[i];
        let (x, y, ty) = (ins.a, ins.b, wt(k));
        let o = (ty & 1) * 14; // from an operation of f32 to that of f64
        match ins.op() {
            op::FCONST => self.cons(ty, b.cval(if k == KF32 { y } else { x }).unwrap()),
            op::NEG => {
                self.take1(b, x, ty);
                self.op(0x8c + o);
            }
            op::UN => {
                self.take1(b, x, ty);
                self.op(o + [0x91, 0x8b, 0x8e, 0x8d, 0x8f, 0x90][(y - un::SQRT) as usize]);
            }
            op::BITS => {
                self.take1(b, x, ty ^ 2);
                self.op(0xbc + if ty < F32 { ty & 1 } else { 2 + (ty & 1) });
            }
            op::CAST => {
                let from = self.k(g, b, Ty::of_bits(y));
                let tf = wt(from);
                self.take1(b, x, tf);
                let sg = k & 4 != 0;
                if tf == ty {
                } else if tf < F32 {
                    self.op(0xb2 + (ty & 1) * 5 + tf * 2 + (from & 4 == 0) as u8);
                } else if ty >= F32 {
                    self.op(if ty == F32 { 0xb6 } else { 0xbb });
                } else {
                    self.op2(0xfc, ty * 4 + (tf & 1) * 2 + !sg as u8); // trunc_sat
                    if k & 3 < 2 {
                        let bits = 8 << (k & 3);
                        let r = self.local(I32);
                        let hi = if sg { (1 << (bits - 1)) - 1 } else { (1 << bits) - 1 };
                        self.set(r);
                        self.i32(hi);
                        self.get(r);
                        self.get(r);
                        self.i32(hi);
                        self.op(GT + !sg as u8);
                        self.op(0x1b);
                        if sg {
                            self.set(r);
                            self.i32(!hi);
                            self.get(r);
                            self.get(r);
                            self.i32(!hi);
                            self.op(LT);
                            self.op(0x1b);
                        }
                        self.dying.push((r, I32));
                    }
                }
            }
            _ => {
                let (x, y) = if matches!(ins.op(), op::ADD | op::MUL) && self.swapped(b, x, y) {
                    (y, x)
                } else {
                    (x, y)
                };
                self.take2(b, x, y, ty);
                self.op(o + match ins.op() {
                    op::ADD => 0x92,
                    op::SUB => 0x93,
                    op::MUL => 0x94,
                    op::DIV => 0x95,
                    o => unreachable!("op {o:?} of floats"),
                });
            }
        }
        self.out(b, i, ty, 0);
    }
    fn wty(&self, b: &Ir, r: Ref) -> u8 {
        match rk(r) {
            TMP if b.insts[ri(r)].crosses() => wt(self.kinds[cross(b, ri(r))]),
            TMP => self.tmp[ri(r)].ty,
            LOC => wt(self.kinds[ri(r)]),
            _ => I32,
        }
    }
    fn scale(&mut self, sz: u32) {
        if sz == 1 {
            return;
        }
        if sz.is_power_of_two() {
            self.i32(sz.trailing_zeros() as i32);
            self.op(SHL);
        } else {
            self.i32(sz as i32);
            self.op(MUL);
        }
    }
    /// Sum, difference or product, or trap.
    fn checked(&mut self, g: &G, b: &Ir, o: Op, k: u8, x: Ref, y: Ref) {
        let (ty, sg) = (wt(k), k & 4 != 0);
        let w = match o {
            op::ADD => ADD,
            op::SUB => SUB,
            _ => MUL,
        };
        let (x, y) = if o != op::SUB && (b.cval(x).is_some() || self.pending(b, y) && !self.pending(b, x)) {
            (y, x)
        } else {
            (x, y)
        };
        if k & 3 < 2 {
            // Exact in 32 bits, but for u16 * u16, which is then too large as an unsigned number.
            let r = self.local(I32);
            self.take2(b, x, y, I32);
            self.op(w);
            self.tee(r);
            if sg {
                self.ext(k);
                self.get(r);
                self.op(EQ + 1);
            } else {
                self.i32((1 << (8 << (k & 3))) - 1);
                self.op(GT + 1);
            }
            self.trap(g, b);
            self.get(r);
            return self.dying.push((r, I32));
        }
        if o == op::MUL {
            if ty == I64 {
                self.take2(b, x, y, I64);
                if self.says {
                    self.tell(g, b, true);
                }
                return self.bl(CodeRef::routine(1 + sg as u32));
            }
            let e = if sg { EXT_S } else { EXT_U };
            let r = self.local(I64);
            if b.cval(y).is_none() && self.pending(b, y) && self.pending(b, x) {
                let l = self.dup(b, y, I32);
                self.take1(b, x, I32);
                self.op(e);
                self.get(l);
                self.op(e);
            } else {
                self.take1(b, x, I32);
                self.op(e);
                if let Some(v) = b.cval(y) {
                    self.cons(I64, v);
                } else {
                    self.take1(b, y, I32);
                    self.op(e);
                }
            }
            self.num(MUL, I64);
            self.tee(r);
            if sg {
                self.op(X32);
                self.get(r);
                self.num(EQ + 1, I64);
            } else {
                self.cons(I64, 32);
                self.num(SHR + 1, I64);
                self.op(WRAP);
            }
            self.trap(g, b);
            self.get(r);
            self.op(WRAP);
            return self.dying.push((r, I64));
        }
        let c = b.cval(y);
        let l = if c.is_none() { Some(self.dup(b, y, ty)) } else { None };
        let n = self.dup(b, x, ty);
        let val = |s: &mut Self| {
            if let Some(l) = l {
                s.get(l)
            } else {
                s.cons(ty, c.unwrap())
            }
        };
        if !sg && o == op::SUB {
            self.get(n);
            val(self);
            self.num(LT + 1, ty);
            self.trap(g, b);
            self.get(n);
            val(self);
            return self.num(SUB, ty);
        }
        let r = self.local(ty);
        self.get(n);
        val(self);
        self.num(w, ty);
        self.tee(r);
        if !sg {
            self.get(n);
            self.num(LT + 1, ty);
        } else if let Some(c) = c {
            self.get(n);
            self.num(if (c < 0) == (o == op::ADD) { GT } else { LT }, ty);
        } else {
            // The sign is wrong: ((r ^ n) & (r ^ m)) < 0, for a difference ((n ^ m) & (n ^ r)) < 0.
            self.get(n);
            self.num(XOR, ty);
            if o == op::ADD {
                self.get(r)
            } else {
                self.get(n)
            }
            val(self);
            self.num(XOR, ty);
            self.num(AND, ty);
            self.cons(ty, 0);
            self.num(LT, ty);
        }
        self.trap(g, b);
        self.get(r);
        self.dying.push((r, ty));
    }
    // ---- calls
    /// Returns how many instructions after it are done too.
    fn call(&mut self, g: &G, b: &Ir, i: usize) -> usize {
        let ins = b.insts[i];
        let x = ins.b as usize;
        if b.extra[x] & SIMDC != 0 && self.simd(g, b, i) {
            return 0;
        }
        let n = (b.extra[x] & NARGS) as usize;
        let sret = b.extra[x + 1];
        let rt = res(g, b.ltres, ins.ty);
        let mut ops = std::mem::take(&mut self.ops);
        ops.clear();
        let (mut code, mut ptr) = (CodeRef::NONE, (NOREF, 0));
        if ins.op() == op::CALLG {
            self.fl.clear();
            for j in 0..n {
                let (a, t) = (b.extra[x + 2 + j], b.extra[x + 2 + n + j]);
                if t == NONE {
                    self.fl.push((a, 0, 0));
                    continue;
                }
                let t = g.inner(res(g, b.ltres, Ty::of_bits(t)));
                if mods(t) != 0 && g.is_fat(t) {
                    self.fl.push((a, 0, g.pk));
                    self.fl.push((a, g.pw as i32, g.pk));
                } else {
                    let k = self.kt(g, t);
                    if k != 0 {
                        self.fl.push((a, 0, k));
                    } else if !g.is_unit(t) {
                        self.fl.push((a, 0, 0));
                    }
                }
            }
            let mut more = 0;
            if ins.a & GENF != 0 && is_value_call(b.gcalls[(ins.a & !GENF) as usize].0) {
                (code, ptr, more) = self.call_val(g, b, ins.a);
            } else if b.extra[x] & CCALL != 0 {
                self.csig = Some(callee(g, b, ins.a));
            }
            for &(r, off, load) in &self.fl {
                ops.push(Opd { r, ty: I32, load, more: 0, off });
            }
            // See `Cg::call`.
            if self.csig.is_none() {
                for o in ops.iter().filter(|o| o.off != 0) {
                    self.read_again(b, o.r);
                }
            }
            if more != 0 {
                ops[0].more = more as u8;
            }
        } else {
            for j in 0..n {
                ops.push(od(b.extra[x + 2 + j], I32));
            }
        }
        let mut target = if ins.a & GENF == 0 {
            g.plain_fn(FnId::at(ins.a))
        } else if code != CodeRef::NONE {
            code
        } else if ptr.0 != NOREF {
            CodeRef::NONE
        } else {
            let (f, s, n) = b.gcalls[(ins.a & !GENF) as usize];
            let t = if n == TUPLE {
                res(g, b.ltres, Ty::of_bits(s))
            } else {
                g.intern_tuple(&b.gargs[s as usize..(s + n) as usize])
            };
            self.callee(g, f, t)
        };
        // See `Cg::call`.
        let virt = if !target.is_virtual() {
            None
        } else if !target.in_struct() {
            let o = ops.remove(1);
            if self.csig.is_some() && o.r == ops[0].r {
                self.read_again(b, o.r);
            }
            Some(o)
        } else {
            let o = ops[0];
            self.read_again(b, o.r);
            Some(Opd { load: g.pk, off: o.off + g.pw as i32, ..o })
        };
        let mut s = (result(g, rt), vec![]);
        let (mut c, mut one) = (self.csig.take(), None);
        if let (true, Some(c)) = (virt.is_some(), &mut c) {
            c.0[0] = t::USIZE;
            ops[0].load = if target.in_struct() { g.pk } else { ops[0].load };
        }
        if let Some(c) = &mut c {
            if c.2 != NONE {
                self.c_rest(g, b, c, &mut ops);
            }
        }
        if let Some((ps, r, ..)) = &c {
            let cs = classify(g, ps, *r);
            // Aggregates are at addresses already, of copies that nobody else uses.
            let mut j = 0;
            for (a, t) in cs.args.iter().zip(ps) {
                if g.is_unit(g.inner(*t)) {
                    continue;
                } // as in `Cg::c_args`

                if ops[j].load != 0 && g.is_fat(g.inner(*t)) {
                    ops.remove(j + 1);
                    ops[j].load = 0;
                }
                match a.by {
                    By::None => {
                        let o = ops.remove(j);
                        self.drop1(b, o.r);
                        continue;
                    }
                    By::One(k) => ops[j].load = k,
                    By::Two => {
                        ops[j].load = KPTR;
                        let o = ops[j];
                        self.read_again(b, o.r);
                        j += 1;
                        ops.insert(j, Opd { off: o.off + 8, ..o });
                    }
                    _ => {}
                }
                j += 1;
            }
            if agg(g, rt) || cs.ret.by == By::Ref {
                match cs.ret.by {
                    By::Ref => {
                        s.0 = 0;
                        ops.insert(0, od(sret, I32));
                    }
                    By::One(k) => {
                        s.0 = 1 + wt(k) as u64;
                        one = Some(k);
                    }
                    _ => self.drop1(b, sret),
                }
            }
        }
        for (j, o) in ops.iter().enumerate() {
            let ty = if o.load != 0 { wt(o.load) } else { self.wty(b, o.r) };
            add(&mut s, j, ty);
        }
        if agg(g, rt) && c.is_none() {
            add(&mut s, ops.len(), I32);
            ops.push(od(sret, I32));
        }
        let s0 = s.0 & 7;
        let sig = sig(s);
        if ptr.0 != NOREF {
            ops.push(Opd {
                r: ptr.0,
                ty: I32,
                load: if ptr.1 != 0 { g.pk } else { 0 },
                more: (ptr.1 as u8).saturating_sub(1),
                off: 0,
            });
        }
        ops.extend(virt);
        let o = self.take(b, &ops);
        if o != 0 {
            if ops.len() == 1 {
                self.addi(o);
            } else {
                self.shift(&ops, b, o);
            }
        }
        self.ops = ops;
        if virt.is_some() {
            self.mem(false, g.pk, (target.slot_number() * g.pw) as i32);
            target = CodeRef::NONE;
        }
        if g.loud {
            self.called(g, b, target);
        }
        if target == CodeRef::routine(ROUTINE_LOCATE) {
            if self.place != NONE {
                self.get(self.place);
            } else {
                self.i32(0);
            }
            target = LOCATE;
        }
        if target == CodeRef::NONE {
            let small = if c.is_some() && result(g, rt) == 1 {
                self.kt(g, rt)
            } else {
                0
            };
            let s = self.isigs.iter().position(|x| *x == sig).unwrap_or_else(|| {
                self.isigs.to_mut().push(sig);
                self.isigs.len() - 1
            });
            self.op(0x11);
            self.rel(RSIG | s as u32, 4);
            self.op(0);
            if small != 0 && small & 3 < 2 {
                self.ext(small);
            }
        } else {
            self.bl(target);
            if target.as_fn().is_some_and(|f| !g.fns[f].has_body()) {
                let k = if rt == t::NEVER { 0 } else { self.kt(g, rt) };
                if k != 0 && k & 3 < 2 {
                    self.ext(k);
                }
            }
        }
        if let Some(k) = one {
            let l = self.local(wt(k));
            self.set(l);
            let d = self.at(b, sret);
            self.get(d.0);
            self.get(l);
            self.mem(true, k, d.1);
            self.free(l, wt(k));
            return 0;
        }
        let r = if c.is_some() && s0 == 0 { 0 } else { result(g, rt) };
        if b.extra[x] & GRET != 0 {
            // The result's class was unknown to the body, which expects it in memory. There is only a `home` of a
            // local, but the call may have put it anywhere.
            if r == 0 {
                return 0;
            }
            let h = !self.home[ri(sret)];
            if r == TWO {
                let l = self.local(I32);
                self.set(l);
                self.get(self.fp);
                self.get(l);
                self.mem(true, g.pk, h + 4);
                self.free(l, I32);
            }
            let k = if r == TWO { g.pk } else { self.kt(g, rt) };
            let l = self.local(wt(k));
            self.set(l);
            self.get(self.fp);
            self.get(l);
            self.mem(true, k, h);
            self.free(l, wt(k));
            return 0;
        }
        if r != TWO {
            if r != 0 {
                self.out(b, i, r as u8 - 1, 0);
            }
            return 0;
        }
        // Two results, of which the second is on top.
        let single = |s: &Self, i: usize| !b.insts[i].crosses() && s.uses[i] == 1;
        if single(self, i + 1) && !single(self, i) {
            let l = self.local(I32);
            self.set(l);
            self.tmp[i + 1] = Tmp { k: Tk_::Local, ty: I32, own: true, n: l, off: 0 };
            self.out(b, i, I32, 0);
        } else if single(self, i + 1) {
            for t in [i, i + 1] {
                self.tmp[t] = Tmp { k: Tk_::Stack, ty: I32, own: true, n: 0, off: 0 };
                self.st.push(t as u32);
            }
        } else {
            self.out(b, i + 1, I32, 0);
            self.out(b, i, I32, 0);
        }
        1
    }
    /// `Cg::called`.
    fn called(&mut self, g: &G, b: &Ir, target: CodeRef) {
        let Ok(a) = b.at.binary_search_by_key(&self.cur, |a| a.i) else {
            return;
        };
        match b.at[a].what() {
            pn::MAY => {
                if crate::places::is_asked(g, b, &b.insts[self.cur as usize], target) {
                    self.tell(g, b, false);
                }
            }
            pn::CALL => self.tell(g, b, false),
            _ => {
                if self.says {
                    self.tell(g, b, true);
                }
            }
        }
    }
    /// Puts the arguments behind the parameters of a variadic fn into memory, at the last operand, which is what the fn
    /// gets.
    #[cold]
    fn c_rest(&mut self, g: &G, b: &Ir, (ps, _, fixed, _): &mut crate::cabi::CFn, ops: &mut Vec<Opd>) {
        let buf = ops.pop().unwrap();
        let mut at = 0;
        let l: Vec<(u8, i32)> = ps
            .drain(*fixed as usize..)
            .map(|t| {
                let k = self.kt(g, t);
                let z = 1 << (k & 3);
                at = (at + z - 1) & -z;
                at += z;
                (k, at - z)
            })
            .collect();
        for (k, at) in l.into_iter().rev() {
            let v = ops.pop().unwrap();
            let off = self.take(b, &[buf, Opd { ty: wt(k), ..v }]);
            self.mem(true, k, off + at);
        }
        ops.push(buf);
    }
    /// Adds `o` to the first of the operands, which are on the stack.
    fn shift(&mut self, ops: &[Opd], b: &Ir, o: i32) {
        let ls: Vec<(u32, u8)> = ops[1..]
            .iter()
            .rev()
            .map(|x| {
                let ty = if x.load != 0 { wt(x.load) } else { self.wty(b, x.r) };
                let l = self.local(ty);
                self.set(l);
                (l, ty)
            })
            .collect();
        self.addi(o);
        for &(l, ty) in ls.iter().rev() {
            self.get(l);
            self.free(l, ty);
        }
    }
    /// See `Cg::call_val`.
    fn call_val(&mut self, g: &G, b: &Ir, c: u32) -> (CodeRef, (Ref, u32), u32) {
        let (f, s, n) = b.gcalls[(c & !GENF) as usize];
        let l = if n == TUPLE {
            g.tuple_of(res(g, b.ltres, Ty::of_bits(s)))
        } else {
            &b.gargs[s as usize..(s + n) as usize]
        };
        let (mut t, rest) = (l[0], &l[1..]);
        let a = self.fl[0].0;
        let (mut d, me) = (0, t);
        while mods(t) != 0 {
            t = g.deref(t).1;
            d += 1;
        }
        if f == FCALLM && !(d == 0 && g.is_dyn(t)) {
            let m = self.fl.remove(1).0;
            self.drop1(b, m);
        }
        match g.look(t) {
            Tk::FnPtr(l) if f == FPTR || !g.is_c(t) => {
                self.csig = g.ptr_csig(l, if f == FPTR { rest } else { &[] });
                self.fl.remove(0);
                (CodeRef::NONE, (a, d + (f != FPTR) as u32), 0)
            }
            Tk::Dyn(..) if d == 0 => (CodeRef::slot(g.call_slot(t)), (NOREF, 0), 0),
            _ if d == 0 && matches!(rest.last(), Some(&(t::UNIT | t::U8))) && g.lends(t) => {
                (self.callee(g, FONCE.into(), g.intern_tuple(&[t])), (NOREF, 0), 0)
            }
            _ if (g.is_dyn(t) || g.is_box(t) || f != FPTR && g.is_c(t)) && g.callable(me).is_some() => {
                (self.callee(g, FSHIM.into(), g.intern_tuple(&[me])), (NOREF, 0), 0)
            }
            Tk::Closure(c, args) if g.clos[c].caps.peek().len() != 0 => {
                if d != 0 {
                    self.fl[0].2 = g.pk;
                }
                (self.callee(g, CallableBits::closure(c), g.as_tuple(args)), (NOREF, 0), if d > 1 { d - 1 } else { 0 })
            }
            Tk::Closure(c, args) => {
                self.fl.remove(0);
                self.drop1(b, a);
                (self.callee(g, CallableBits::closure(c), g.as_tuple(args)), (NOREF, 0), 0)
            }
            Tk::FnDef(f, args) => {
                self.fl.remove(0);
                self.drop1(b, a);
                (
                    if !g.fns[f].is_generic() {
                        g.plain_fn(f.into())
                    } else {
                        self.callee(g, f.into(), g.as_tuple(args))
                    },
                    (NOREF, 0),
                    0,
                )
            }
            _ if l.len() == 3 => (self.callee(g, FSHIM.into(), g.intern_tuple(l)), (NOREF, 0), 0),
            _ => fail(0, format!("`{}` cannot be called", g.tyname(t))),
        }
    }
    /// See `Cg::callee`.
    fn callee(&mut self, g: &G, f: CallableBits, t: Ty) -> CodeRef {
        let c = (f.bits().wrapping_mul(0x9E37_79B1) ^ t.bits().wrapping_mul(0x85EB_CA77)) as usize >> 13 & 1023;
        let e = self.icache[c];
        if e.2 != CodeRef::NONE && (e.0, e.1) == (f, t.bits()) {
            return e.2;
        }
        let r = match f.get() {
            Callable::Closure(_) => g.instance_code(f, t, self.depth + 1),
            Callable::Fn(h) if !g.fns[h].is_generic() => g.plain_fn(h),
            Callable::Fn(h) if g.fns[h].vari && g.own_args(h, t) != t => return self.callee(g, f, g.own_args(h, t)),
            Callable::Fn(h) if g.fns[h].of_trait().is_none() => g.instance_code(f, t, self.depth + 1),
            Callable::Fn(h) if g.fn_virt(h, t) => CodeRef::slot(g.slot_of(h, t)),
            Callable::Fn(h) => g.resolve(h, t, self.depth + 1),
        };
        self.icache[c] = (f, t.bits(), r);
        r
    }
    // ---- drop
    /// If there is a `v`: opens an `if` for the case that the enum at `a` is of that variant.
    fn if_variant(&mut self, g: &G, t: Ty, v: Option<VariantId>, a: At) {
        let Some(v) = v else { return };
        let is = g.is_variant(t, v);
        if let Is::In(o, k, ..) | Is::Out(o, k, ..) = is {
            self.get(a.0);
            self.tag(k, a.1 + o as i32);
        }
        self.says(is);
        self.op2(IF, 0x40);
    }
    /// Takes the scalar that tells the variant, if one does: is it the one of `is`?
    fn says(&mut self, is: Is) {
        let (Is::In(_, k, v, n) | Is::Out(_, k, v, n)) = is else {
            return self.i32((is == Is::Always) as i32);
        };
        self.among(k, v, n);
        if let Is::Out(..) = is {
            self.num(EQZ, I32);
        }
    }
    fn among(&mut self, k: u8, v: i64, n: u32) {
        let ty = wt(k);
        if n == 1 {
            if v == 0 {
                return self.num(EQZ, ty);
            }
            self.cons(ty, v);
            return self.num(EQ, ty);
        }
        self.less(k, v);
        self.cons(ty, n as i64);
        self.num(LT + 1, ty);
    }
    /// Subtracts `v`.
    fn less(&mut self, k: u8, v: i64) {
        if v != 0 {
            self.cons(wt(k), v);
            self.num(SUB, wt(k));
            if k & 3 < 2 {
                self.ext(k & !4);
            }
        }
    }
    fn on_variant(&mut self, g: &G, b: &Ir, ins: Inst) {
        let is = g.is_variant(res(g, b.ltres, ins.ty), VariantId::at(ins.b));
        if let Is::In(o, k, ..) | Is::Out(o, k, ..) = is {
            let at = self.take(b, &[od(ins.a, I32)]);
            self.tag(k, at + o as i32);
        } else {
            self.drop1(b, ins.a);
        }
        self.says(is);
    }
    /// The discriminant, as an i64.
    fn disc(&mut self, g: &G, b: &Ir, ins: Inst) {
        let t = res(g, b.ltres, ins.ty);
        if g.no_enum(t) {
            self.drop1(b, ins.a);
            return self.cons(I64, 0);
        }
        let e = g.enc(t);
        if e.one != NONE {
            self.drop1(b, ins.a);
            return self.cons(I64, g.disc(g.adt(t).unwrap().variants.nth(e.one)));
        }
        let at = self.take(b, &[od(ins.a, I32)]);
        self.tag(e.kind, at + e.off as i32);
        let ty = wt(e.kind);
        if e.big == NONE {
            if ty == I32 {
                self.op(if e.kind & 4 != 0 { EXT_S } else { EXT_U });
            }
            return;
        }
        let l = self.local(ty);
        self.less(e.kind, e.start);
        self.set(l);
        self.get(l);
        if ty == I32 {
            self.op(EXT_U);
        }
        self.cons(I64, e.from as i64);
        self.num(ADD, I64);
        self.cons(I64, e.big as i64);
        self.get(l);
        self.cons(ty, e.n as i64);
        self.num(LT + 1, ty);
        self.op(SELECT);
        self.free(l, ty);
    }
    fn drop_value(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let t = res(g, b.ltres, ins.ty);
        if !g.needs_drop(t) || ins.is_of_callee() && g.consumed(t) {
            return self.drop1(b, ins.a);
        }
        let at = self.at(b, ins.a);
        let al = if ins.may_be_unaligned() { 0 } else { u8::MAX };
        if let Left::Parts(at_parts) = ins.left() {
            let st = parts_left(b.extra, at_parts);
            return self.rest(g, b, &st, 0, t, at, al);
        }
        let flag = match ins.left() {
            Left::IfFlag(flag) => flag,
            _ => ST_LIVE,
        };
        self.drop_at(g, t, flag, at, al);
    }
    /// Drops the value at `at`, if flag `f` is set or `ST_LIVE`.
    fn drop_at(&mut self, g: &G, t: Ty, f: u32, at: At, al: u8) {
        if f != ST_LIVE {
            self.get(self.home[f as usize] as u32);
            self.op2(IF, 0x40);
        }
        let (target, o) = g.drop_at(t, al, self.depth + 1);
        self.get(at.0);
        self.addi(at.1 + o as i32);
        self.bl(target);
        if f != ST_LIVE {
            self.op(END);
        }
    }
    /// See `Cg::open`.
    #[allow(clippy::too_many_arguments)]
    fn rest(&mut self, g: &G, b: &Ir, st: &[(u32, u32)], q: usize, t: Ty, at: At, al: u8) {
        let own = st[q].1;
        if !g.needs_drop(t) {
            return;
        }
        let kids = b.parts_of(st, q);
        if kids.is_empty() {
            if own != ST_DEAD {
                self.drop_at(g, t, own, at, al);
            }
            return;
        }
        if g.is_box(t) {
            if own == ST_DEAD {
                return;
            }
            let l = self.local(I32);
            self.get(at.0);
            self.mem(false, g.pk, at.1 + g.box_ptr(t));
            self.set(l);
            self.rest(g, b, st, q + 1, g.boxed(t), (l, 0), u8::MAX);
            self.free(l, I32);
            if own != ST_LIVE {
                self.get(self.home[own as usize] as u32);
                self.op2(IF, 0x40);
            }
            let target = g.own_drop(g.adt(t).unwrap(), t, self.depth + 1);
            self.get(at.0);
            self.addi(at.1);
            self.bl(target);
            if own != ST_LIVE {
                self.op(END);
            }
            if let Some((off, a)) = g.box_alloc(t) {
                self.drop_at(g, a, own, (at.0, at.1 + off), u8::MAX);
            }
            return;
        }
        let al = al.min(g.packed_to(t));
        let kid = |i: u32| kids.binary_search_by_key(&i, |x| x.0).ok().map(|k| kids[k].1);
        for f in g.open_fields(t, |i| kid(i).is_some()).chunk_by(|x, y| x.0 == y.0) {
            if own == ST_DEAD && f.iter().all(|x| kid(x.1).is_none()) {
                continue;
            }
            self.if_variant(g, t, f[0].0, at);
            for &(_, i, ty) in f {
                let at = (at.0, at.1 + g.field_off(t, i) as i32);
                match kid(i) {
                    Some(k) => self.rest(g, b, st, k, ty, at, al),
                    None => self.rest(g, b, &[(NONE, own)], 0, ty, at, al),
                }
            }
            if f[0].0.is_some() {
                self.op(END);
            }
        }
    }
}

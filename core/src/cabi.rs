//! The C calling conventions: Apple's for arm64 (AAPCS64 with packed stack arguments), System V for x86-64, clang's for wasm32.
//!
//! Only what our own convention does not do is here: aggregates, arguments on the stack, small integers from outside.
use crate::{attr, cg::*, glob::*, ir::*, target::Arch};

/// How a parameter travels. `reg`: in registers from this one on (wasm: as this parameter), or `NONE`: at `off` of the stack arguments.
#[derive(Clone, Copy)]
pub struct Pass { pub reg: u32, pub off: u32, pub by: By, /// Of the value itself
    pub lay: Layout }
/// Nothing, as it has no size | a scalar | the address of a copy | the bytes in units of 8 | the only scalar in it, of this kind
#[derive(Clone, Copy, PartialEq)]
pub enum By { None, Val, Ref, Bytes, One(u8) }
/// `stack`: bytes of arguments there. `ret`: `By::Ref` if the caller passes an address for the result.
pub struct CSig { pub args: Vec<Pass>, pub stack: u32, pub ret: Pass }

/// The scalars in a value of type `t` at `off`. With floats, classes come from this: x86-64 one per 8 bytes, arm64 up to 4 equal ones (HFA).
fn leaves(g: &G, t: Ty, off: u32, f: &mut dyn FnMut(u32, u8)) {
    let l = g.layout(t);
    if l.size == 0 { return; }
    if l.kind != 0 { return f(off, l.kind); }
    if mods(t) != 0 { f(off, g.pk); return f(off + g.pw, g.pk); }
    match g.tys[t as usize] {
        Tk::Array(e, n) => { let z = g.layout(e).size; for i in 0..n { leaves(g, e, off + i * z, f); } }
        Tk::Tuple(a, n) => for i in 0..n { leaves(g, g.tylist[(a + i) as usize], off + g.field_off(t, i) as u32, f); },
        Tk::Closure(c, a) => { let c = &g.clos[c as usize]; for i in 0..c.ncaps { leaves(g, g.subst(g.tylist[(c.caps + i) as usize], g.tuple_of(a)), off + g.field_off(t, i) as u32, f); } }
        _ => {
            let (a, l) = (g.adt(t).unwrap(), if let Tk::App(_, s, n) = g.tys[t as usize] { g.tylist.slice(s as usize, n as usize) } else { &[] });
            if a.kind == 3 { f(off, a.tag); }
            for i in a.f0..a.f0 + a.nf { leaves(g, g.subst(g.fields[i as usize].ty, l), off + g.field_off(t, i) as u32, f); }
        }
    }
}
/// Stops at types that travel in ways of their own. `on`: on the stack of arm64.
#[cold]
fn special(g: &G, t: Ty, on: bool) {
    if mods(t) != 0 { return; }
    let Some(a) = g.adt(t) else { return };
    let no = || fail(a.tok, format!("unsupported: type `{}` with this `repr` in a call from or to C", g.tyname(t)));
    if g.inside(t, attr::ALIGNED | attr::PACKED) { no(); }
    // Transparent: as the only field with a size. Small integers are extended, and packed on the stack; a struct of one is not.
    let (mut t, mut any) = (t, false);
    while let Some(a) = g.adt(t) {
        let l = if let Tk::App(_, s, n) = g.tys[t as usize] { g.tylist.slice(s as usize, n as usize) } else { &[] };
        if a.repr & attr::TRANSPARENT == 0 { break; }
        any = true;
        let mut it = (a.f0..a.f0 + a.nf).map(|i| g.subst(g.fields[i as usize].ty, l)).filter(|f| !g.is_unit(*f) && g.layout(*f).size != 0);
        let Some(f) = it.next() else { return };
        if it.next().is_some() { fail(a.tok, "transparent struct needs at most one field with non-trivial size or alignment"); }
        t = f;
        if mods(t) != 0 { break; }
    }
    let l = g.layout(t);
    if any && l.kind != 0 && l.size < if on { 8 } else { 4 } && g.target.arch != Arch::Wasm32 { no(); }
}
pub fn classify(g: &G, params: &[Ty], ret: Ty) -> CSig {
    let arch = g.target.arch;
    let by = |t: Ty| -> (By, Layout) {
        if g.is_unit(t) { return (By::None, Layout { size: 0, align: 1, kind: 0 }); }
        let l = g.layout(t);
        if l.kind == 0 { special(g, t, false); }
        if mods(t) != 0 && l.kind == 0 { fail(0, format!("unsupported: `{}` in the signature of an extern fn", g.tyname(t))); }
        (if l.size == 0 { By::None } else if l.kind != 0 { By::Val } else if arch != Arch::Wasm32 { if l.size <= 16 { By::Bytes } else { By::Ref } } else {
            let mut one = None;
            if l.size <= 8 { let mut n = 0; leaves(g, t, 0, &mut |_, k| { n += 1; one = (n == 1 && 1 << (k & 3) == l.size).then_some(k); }); }
            one.map_or(By::Ref, By::One)
        }, l)
    };
    let (rb, rl) = by(ret);
    let nreg = match arch { Arch::Arm64 => 8, Arch::X64 => 6, _ => u32::MAX };
    let (mut reg, mut sp) = ((rb == By::Ref && arch != Arch::Arm64) as u32, 0u32);
    let args = params.iter().map(|t| {
        let (mut b, lay) = by(*t);
        if b == By::None { return Pass { reg: NONE, off: 0, by: b, lay }; }
        let n = if b == By::Bytes { lay.size.div_ceil(8) } else { 1 };
        // x86-64: what is larger is itself among the stack arguments.
        let copy = arch == Arch::X64 && b == By::Ref;
        if copy { b = By::Bytes; } else if n <= nreg - reg { reg += n; return Pass { reg: reg - n, off: 0, by: b, lay }; }
        if lay.kind == 0 { special(g, *t, arch == Arch::Arm64); }
        // arm64: nothing goes to a register after the first that did not fit. Apple packs scalars.
        if arch == Arch::Arm64 { reg = nreg; }
        let (al, size) = if arch == Arch::Arm64 && b == By::Val { (lay.size, lay.size) } else if b == By::Bytes { (8, (lay.size + 7) & !7) } else { (8, 8) };
        let off = (sp + al - 1) & !(al - 1);
        sp = off + size;
        Pass { reg: NONE, off, by: b, lay }
    }).collect();
    CSig { args, stack: (sp + 7) & !7, ret: Pass { reg: 0, off: 0, by: rb, lay: rl } }
}
/// A signature as `classify` takes it: of fn `f` with type arguments `args`.
pub fn sig_of(g: &G, f: u32, args: &[Ty]) -> (Vec<Ty>, Ty) { let f = &g.fns[f as usize]; (g.tylist.slice(f.params as usize, f.nparams as usize).iter().map(|t| g.subst(*t, args)).collect(), g.subst(f.ret, args)) }
/// The same for the fn `c` of a call in `b`.
#[inline(never)]
pub fn callee(g: &G, b: &Ir, c: u32) -> (Vec<Ty>, Ty) {
    if c & GENF == 0 { return sig_of(g, c, &[]); }
    let (f, s, n) = b.gcalls[(c & !GENF) as usize];
    sig_of(g, f, if n == TUPLE { g.tuple_of(res(g, b.ltres, s)) } else { &b.gargs[s as usize..(s + n) as usize] })
}
/// Rejects C fns with parameters that C does not have.
pub fn check(g: &G) {
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        if !f.cabi { continue; }
        let l = g.tylist.slice(f.params as usize, f.nparams as usize);
        for t in l.iter().chain([&f.ret]) { if !g.hasp(*t) && g.is_fat(*t) { fail(f.sig, format!("unsupported: `{}` in the signature of an extern fn", g.tyname(*t))); } }
    }
}

/// Load kinds for `Cg::piece`: that many bytes, not a power of two; with `TAIL` at the end of a value of 8 or more.
const ODD: u8 = 0x40; const TAIL: u8 = 0x20;
/// The load kind of unit `w` of an aggregate.
fn unit(size: u32, w: u32) -> u8 { let n = (size - 8 * w).min(8); if n.is_power_of_two() { 8 | n.trailing_zeros() as u8 } else { ODD | if w != 0 { TAIL } else { 0 } | n as u8 } }
/// Where the result of a C call has to be stored: the address in a slot, or the frame, plus an offset; and its size.
pub type CRet = Option<((Option<i32>, i32), u32)>;

impl<I> Cg<I> where Cg<I>: Emit {
    /// Loads what `k` says.
    #[inline]
    pub fn piece(&mut self, k: u8, d: u32, n: u32, off: i32) {
        if k & ODD == 0 { return self.mem(false, k, d, n, off); }
        let z = (k & 7) as i32;
        if k & TAIL != 0 { self.mem(false, KPTR, d, n, off + z - 8); return self.shr(d, 64 - 8 * z as u32); }
        // Two that overlap.
        let (lo, lk) = if z == 3 { (2, 9) } else { (4, 10) };
        self.mem(false, lk, Self::B, n, off + z - lo);
        self.mem(false, lk, d, n, off);
        self.join(d, Self::B, 8 * (z - lo) as u32);
    }
    /// Stores the low `z` bytes of `r`, which it may destroy.
    fn put(&mut self, r: u32, n: u32, mut off: i32, mut z: u32) {
        for lg in [3u8, 2, 1, 0] { if z >> lg & 1 != 0 { self.mem(true, 8 | lg, r, n, off); off += 1 << lg; z -= 1 << lg; if z != 0 { self.shr(r, 8 << lg); } } }
    }
    /// For a call of a C fn: puts stack arguments in place and leaves in `fl` what `place` is to do for the registers.
    #[inline(never)]
    pub fn c_args(&mut self, g: &G, b: &Ir, (ps, rt): &(Vec<Ty>, Ty), sret: &mut Ref) -> CRet {
        let s = classify(g, ps, *rt);
        // `go` starts again with more room.
        if s.stack > self.out { self.out = s.stack; self.overflow = true; }
        let fl = std::mem::take(&mut self.fl);
        let mut out = Vec::with_capacity(8);
        let mut ret = None;
        if *sret != NOREF && s.ret.lay.kind == 0 { match s.ret.by {
            By::Ref => if g.target.arch == Arch::X64 { out.push((*sret, 0, 0)); *sret = NOREF; },
            By::Bytes => {
                let at = if rk(*sret) == ADDR { (None, !self.home[ri(*sret)]) } else { let (n, off) = self.base(b, *sret, Self::A); self.addi(Self::A, n, off as i64); let s = self.slot(); self.mem(true, KPTR, Self::A, Self::SP, s); (Some(s), 0) };
                ret = Some((at, s.ret.lay.size)); *sret = NOREF;
            }
            _ => { self.drop1(b, *sret); *sret = NOREF; }
        } }
        let mut it = fl.iter();
        for (a, t) in s.args.iter().zip(ps) {
            if g.is_unit(*t) { continue; }
            let &(r, o, k) = it.next().unwrap();
            match a.by {
                By::None => self.drop1(b, r),
                By::Bytes if a.reg != NONE => {
                    let n = a.lay.size.div_ceil(8);
                    if rk(r) == TMP && self.uses[ri(r)] != 255 { self.uses[ri(r)] += n as u8 - 1; }
                    for w in 0..n { out.push((r, o + 8 * w as i32, unit(a.lay.size, w))); }
                }
                _ if a.reg != NONE => out.push((r, o, k)),
                By::Bytes => { let (n, off) = self.base(b, r, Self::B); self.copy(Self::SP, a.off as i32, n, off + o, a.lay.size); }
                _ => {
                    let r = if k != 0 { let (n, off) = self.base(b, r, Self::A); self.mem(false, k, Self::A, n, off + o); Self::A } else { self.reg(b, r, Self::A) };
                    self.mem(true, if a.by == By::Val && g.target.arch == Arch::Arm64 { a.lay.kind } else { KPTR }, r, Self::SP, a.off as i32);
                }
            }
        }
        self.fl = out;
        ret
    }
    /// Stores a result that came in registers.
    pub fn c_result(&mut self, (at, z): ((Option<i32>, i32), u32)) {
        let n = self.at(at, Self::B);
        self.put(Self::R0, n, at.1, z.min(8));
        if z > 8 { self.put(Self::R1, n, at.1 + 8, z - 8); }
        if let Some(s) = at.0 { self.slots_free.push((s as u32 - self.spill_base) / 8); }
    }
    /// Parameters of a C fn. Here no local lives in an argument register.
    #[inline(never)]
    pub fn c_params(&mut self, g: &G, b: &Ir) {
        let ps: Vec<Ty> = b.params.iter().map(|l| res(g, b.ltres, b.locals[*l as usize].ty)).collect();
        let s = classify(g, &ps, res(g, b.ltres, b.ret));
        if s.ret.by == By::Ref { let r = if g.target.arch == Arch::X64 { Self::arg(0) } else { Self::SRET }; let h = self.home[ri(b.sret)]; if h < 0 { self.mem(true, KPTR, r, Self::SP, !h); } else if h != i32::MAX { self.mov(h as u32, r); } }
        let base = self.stack_param(Self::NARG);
        for on in [false, true] { for (a, &l) in s.args.iter().zip(b.params) {
            let h = self.home[l as usize];
            if a.by == By::None || h == i32::MAX || (a.reg == NONE) != on { continue; }
            let off = base + a.off as i32;
            match a.by {
                By::Bytes if on => self.copy(Self::SP, !h, Self::SP, off, a.lay.size),
                By::Bytes => for w in 0..a.lay.size.div_ceil(8) { self.put(Self::arg((a.reg + w) as usize), Self::SP, !h + 8 * w as i32, (a.lay.size - 8 * w).min(8)); },
                By::Ref => { let r = if on { self.mem(false, KPTR, Self::A, Self::SP, off); Self::A } else { Self::arg(a.reg as usize) }; self.copy(Self::SP, !h, r, 0, a.lay.size); }
                _ => {
                    let k = a.lay.kind;
                    let r = if on { let r = if h < 0 { Self::A } else { h as u32 }; self.mem(false, k, r, Self::SP, off); r } else { let r = Self::arg(a.reg as usize); self.small(r, k); r };
                    if h < 0 { self.mem(true, k, r, Self::SP, !h); } else { self.mov(h as u32, r); }
                }
            }
        } }
    }
    /// Returns an aggregate from a C fn: it is at `ins.a`, and `ins.b` the address that the caller gave, if it did.
    #[inline(never)]
    pub fn c_give(&mut self, g: &G, b: &Ir, ins: Inst, t: Ty) {
        let (s, z) = (classify(g, &[], t), g.layout(t).size);
        let (n, o) = self.base(b, ins.a, Self::A);
        match s.ret.by {
            By::Ref => { let d = self.reg(b, ins.b, Self::B); self.copy(d, 0, n, o, z); if g.target.arch == Arch::X64 { let d = self.lreg(ri(ins.b), Self::R0); self.mov(Self::R0, d); } }
            By::Bytes => { if z > 8 { self.piece(unit(z, 1), Self::R1, n, o + 8); } self.piece(unit(z, 0), Self::R0, n, o); }
            _ => {}
        }
    }
}

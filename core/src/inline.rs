//! Prototype of an inliner (docs/design/core.md, EXPERIMENTS 34): works on the finished IR of an instance just before code is made of it.
//! 1. `body` copies the instance, and in place of a call of a small fn the body of that, with parameters replaced by what is passed.
//! 2. `split` turns aggregates whose address goes nowhere into one local per part.
//! 3. `values`, `thread`, `sweep`: locals with one value are that value; a jump to a test whose outcome is known there goes on where that leads.
//! 4. `finish` writes the result by the rules of `ir.rs`: uses, ranges, what crosses calls and labels, hints.
use crate::{glob::*, ir::*};

/// Marks where a loop starts and ends: `a` = 1 or 2; 3: local `b` is there from here on, though parts of it may get their first value in a loop.
const MARK: u8 = op::NOP;
/// Largest bodies taken in, and how much a fn may grow to.
/// The same for fns of core, derived ones and closures.
pub static HINTED: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| std::env::var("HINTED").ok().and_then(|x| x.parse().ok()).unwrap_or(100));
pub static SMALL: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| std::env::var("SMALL").ok().and_then(|x| x.parse().ok()).unwrap_or(40));
const LARGE: usize = 3000;
const DEEP: u32 = 12;
static MAX: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| std::env::var("INLMAX").ok().and_then(|x| x.parse().ok()).unwrap_or(u32::MAX));
static STAT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("STAT").is_ok());
static CALLS: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| std::env::var("INLCALLS").ok().and_then(|x| x.parse().ok()).unwrap_or(u32::MAX));
static MIN: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| std::env::var("INLMIN").ok().and_then(|x| x.parse().ok()).unwrap_or(0));
static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// What an op reads: 1: `a`, 2: `b`, 4: more in `extra`; 8: `pure_`.
static READS: [u8; 256] = { let mut t = [0; 256]; let mut o = 0; while o < 256 { let i = o as u8; t[o] = has_a(i) as u8 | (has_b(i) || i == op::RETG) as u8 * 2 | matches!(i, op::COPY | op::FILL | op::CALL | op::CALLG) as u8 * 4 | pure_(i) as u8 * 8; o += 1; } t };
struct L_ { ty: Ty, flags: u8 }
#[derive(Clone, Copy)]
struct Part { off: u32, size: u32, ty: Ty, loc: u32 }
/// What is passed for a register of the callee.
#[derive(Clone, Copy)]
enum Arg { Val(Ref), Mem(Ref, u32, Ty) }

pub struct Inl<'g> {
    g: &'g G,
    ins: Vec<Inst>, extra: Vec<u32>, locals: Vec<L_>, bigs: Vec<i64>, gcalls: Vec<(u32, u32, u32)>, nlab: u32,
    lazy: &'g dyn Fn(u32),
    stack: Vec<(u32, Ty)>,
    pub took: u32,
    /// Time spent so far: body, values, sweep, split, thread and jumps, finish; and how often each ran.
    pub time: [u64; 12],
    uses: Vec<u32>,
    pub out: Body,
}
const fn pure_(o: u8) -> bool { matches!(o, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::CAST | op::WMUL..=op::GE | op::AND..=op::OR | op::NOT | op::WNEG | op::SIZEOF | op::ACONST | op::ACADDR | op::FNADDR) }
fn ends(o: u8) -> bool { matches!(o, op::JMP | op::RET | op::RETG | op::TRAP) }
/// Does operand `b` hold a value?
const fn has_b(o: u8) -> bool { matches!(o, op::MUL..=op::GE | op::STORE | op::ELEM | op::CHKIDX | op::CHKLE | op::SET | op::RET) }
const fn has_a(o: u8) -> bool { !matches!(o, op::LABEL | op::JMP | op::CALL | op::CALLG | op::SET | op::COPY | op::FILL | op::SIZEOF | op::ACONST | op::ACADDR | op::FNADDR | op::TRAP | op::NOP) }

/// A list that goes back to its thread's pool.
struct Buf<T: Pooled>(Vec<T>);
trait Pooled: Copy + 'static { fn pool<R>(f: impl FnOnce(&mut Vec<Vec<Self>>) -> R) -> R; }
impl Pooled for u32 { fn pool<R>(f: impl FnOnce(&mut Vec<Vec<u32>>) -> R) -> R { thread_local!(static P: std::cell::RefCell<Vec<Vec<u32>>> = const { std::cell::RefCell::new(vec![]) }); P.with(|p| f(&mut p.borrow_mut())) } }
impl Pooled for bool { fn pool<R>(f: impl FnOnce(&mut Vec<Vec<bool>>) -> R) -> R { thread_local!(static P: std::cell::RefCell<Vec<Vec<bool>>> = const { std::cell::RefCell::new(vec![]) }); P.with(|p| f(&mut p.borrow_mut())) } }
impl<T: Pooled> std::ops::Deref for Buf<T> { type Target = Vec<T>; #[inline(always)] fn deref(&self) -> &Vec<T> { &self.0 } }
impl<T: Pooled> std::ops::DerefMut for Buf<T> { #[inline(always)] fn deref_mut(&mut self) -> &mut Vec<T> { &mut self.0 } }
impl<T: Pooled> Drop for Buf<T> { fn drop(&mut self) { let v = std::mem::take(&mut self.0); T::pool(|p| p.push(v)); } }
fn buf<T: Pooled>(x: T, n: usize) -> Buf<T> { let mut v = T::pool(|p| p.pop()).unwrap_or_default(); v.clear(); v.resize(n, x); Buf(v) }

impl<'g> Inl<'g> {
    pub fn new(g: &'g G, lazy: &'g dyn Fn(u32)) -> Self { Inl { g, ins: vec![], extra: vec![], locals: vec![], bigs: vec![], gcalls: vec![], nlab: 1, lazy, stack: vec![], took: 0, time: [0; 12], uses: vec![], out: Body::default() } }
    fn put(&mut self, op: u8, x: u16, ty: Ty, a: u32, b: u32) -> Ref { self.ins.push(Inst { op, uses: 0, x, ty, a, b }); mk(TMP, self.ins.len() as u32 - 1) }
    fn local(&mut self, ty: Ty, flags: u8) -> u32 { self.locals.push(L_ { ty, flags }); self.locals.len() as u32 - 1 }
    fn imm(&mut self, v: i64) -> Ref { if (-(1 << 28)..1 << 28).contains(&v) { mk(IMM, v as u32 & 0x1fff_ffff) } else { self.bigs.push(v); mk(BIG, self.bigs.len() as u32 - 1) } }
    fn cval(&self, r: Ref) -> Option<i64> { match rk(r) { IMM => Some(((r << 3) as i32 >> 3) as i64), BIG => Some(self.bigs[ri(r)]), _ => None } }
    /// Can `b` be worked on at all?
    pub fn fit(b: &Ir) -> bool { !b.cabi && b.ndrops == 0 && b.paths.is_empty() && b.hops.is_empty() }

    /// The callee of `gcalls` entry `(f, t)`, as `Cg::callee` finds it but without asking for an instance; `None`: `clone` of the bits.
    fn target(&self, f: u32, t: Ty) -> Option<(u32, Ty)> {
        let g = self.g;
        if f & CLOF != 0 || g.fns[f as usize].of_trait().is_none() { return Some((f, t)); }
        let l = g.tuple_of(t);
        let tr = g.fns[f as usize].tr - 1;
        let x = g.traits[tr as usize];
        let (own, rest) = l.split_at(x.np as usize);
        let ta = if x.np == 1 { own[0] } else { g.intern_tuple(own) };
        if f == FCLONE && !g.by_hand(CLONE, ta) { return None; }
        let s = g.select(tr, ta, 0)?;
        let m = g.iitems[(g.timpls[s.im as usize - 1].items + f - x.f0) as usize];
        if m == 0 { return Some((f, t)); }
        Some((di(m) as u32, if rest.is_empty() { s.iargs } else { let mut v = g.tuple_of(s.iargs).to_vec(); v.extend(rest); g.intern_tuple(&v) }))
    }
    fn kept(&self, f: u32) -> Option<&'static Kept> {
        let g = self.g;
        let p = if f & CLOF != 0 { g.clos[(f & !CLOF) as usize].kept } else { if g.fns[f as usize].body == 0 || g.fns[f as usize].cabi { return None; } let p = g.gbodies.raw_get(f); if p.is_null() && g.is_lazy(f as usize) { (self.lazy)(f); g.gbodies.raw_get(f) } else { p } };
        if p.is_null() { None } else { Some(unsafe { &*p }) }
    }
    /// The operands of a call one per register, as `Cg::call` passes them.
    fn args(&mut self, b: &Ir, i: &Inst, m: &dyn Fn(&mut Self, Ref) -> Ref) -> Vec<Arg> {
        let (x, g) = (i.b as usize, self.g);
        let n = (b.extra[x] & NARGS) as usize;
        let mut v = vec![];
        for j in 0..n {
            let a = m(self, b.extra[x + 2 + j]);
            let t = if i.op == op::CALLG { b.extra[x + 2 + n + j] } else { NONE };
            if t == NONE { v.push(Arg::Val(a)); continue; }
            let t = res(g, b.ltres, t);
            if mods(t) != 0 && g.is_fat(t) { v.extend([Arg::Mem(a, 0, t::USIZE), Arg::Mem(a, g.pw, t::USIZE)]); } else if g.layout(t).kind != 0 { v.push(Arg::Mem(a, 0, t)); } else if !g.is_unit(t) { v.push(Arg::Val(a)); }
        }
        v
    }
    fn val(&mut self, a: Arg) -> Ref { match a { Arg::Val(r) => r, Arg::Mem(a, o, t) => self.put(op::LOAD, 0, t, a, o) } }

    /// Copies `b`. `own`: for a callee, what its registers are, where its result goes, and the label after it.
    fn body(&mut self, b: &Ir, own: Option<(&[Arg], Ref, bool, (u32, u32), u32)>, depth: u32) {
        let g = self.g;
        let (l0, lab0, big) = (self.locals.len() as u32, self.nlab, self.bigs.len() as u32);
        self.nlab += b.labels.len() as u32;
        self.bigs.extend(b.bigs);
        for l in b.locals { let ty = if l.ty == NONE { NONE } else { res(g, b.ltres, l.ty) }; self.locals.push(L_ { ty, flags: l.flags & (MEM | PAIR) }); }
        // Two locals next to each other are one; `at(l)`: where local `l` of `b` is, and its type.
        let mut second = vec![false; b.locals.len()];
        for l in 0..b.locals.len() { if b.locals[l].flags & PAIR != 0 && (own.is_some() || !b.params.contains(&(l as u32))) { second[l + 1] = true; let x = &mut self.locals[l0 as usize + l]; (x.ty, x.flags) = (g.intern_tuple(&[t::USIZE, t::USIZE]), MEM); } }
        let at = |s: &Self, l: usize| if second[l] { (mk(ADDR, l0 + l as u32 - 1), g.pw, t::USIZE) } else { let t = s.locals[l0 as usize + l].ty; (mk(ADDR, l0 + l as u32), 0, if g.layout(t).kind == 0 { t::USIZE } else { t }) };
        // What stands for a local of the callee.
        let mut subst: Vec<Ref> = vec![NOREF; if own.is_some() { b.locals.len() } else { 0 }];
        if let Some((args, sret, ..)) = own {
            let mut fixed = vec![true; b.locals.len()];
            for i in b.insts { if i.op == op::SET { fixed[i.a as usize] = false; } }
            for (i, l) in b.locals.iter().enumerate() { if l.flags & MEM != 0 { fixed[i] = false; } }
            let mut give = |s: &mut Self, l: usize, r: Ref| {
                if fixed[l] && rk(r) != TMP { subst[l] = r; } else if b.locals[l].flags & MEM != 0 { let (a, o, t) = at(s, l); s.put(op::STORE, o as u16, t, a, r); } else { s.put(op::SET, 0, 0, l0 + l as u32, r); }
            };
            if b.sret != NOREF && sret != NOREF { give(self, ri(b.sret), sret); }
            for (i, &p) in b.params.iter().enumerate() {
                let l = (p & 0x3fff_ffff) as usize;
                let t = self.locals[l0 as usize + l].ty;
                let to = mk(ADDR, l0 + l as u32);
                match p >> 30 {
                    PM_REG => { let v = self.val(args[i]); give(self, l, v); }
                    PM_PTR => { let v = self.val(args[i]); let x = self.extra.len() as u32; self.extra.extend([to, 0, v, 0]); self.put(op::COPY, 0, t, x, 0); }
                    k => { let v = self.val(args[i]); let ty = if mods(t) != 0 && g.is_fat(t) { t::USIZE } else { t }; self.put(op::STORE, if k == PM_HI { g.pw as u16 } else { 0 }, ty, to, v); }
                }
            }
        }
        let mut map: Vec<Ref> = vec![NOREF; b.insts.len()];
        let mut lp: Vec<usize> = (1..b.loops.len()).collect(); lp.sort_by_key(|i| b.loops[*i].start);
        let (mut li, mut open): (usize, Vec<usize>) = (0, vec![]);
        for (n, i) in b.insts.iter().enumerate() {
            while open.last().is_some_and(|l| b.loops[*l].end as usize <= n) { open.pop(); self.put(MARK, 0, 0, 2, 0); }
            while li < lp.len() && b.loops[lp[li]].start as usize <= n { if b.loops[lp[li]].end as usize > n { open.push(lp[li]); self.put(MARK, 0, 0, 1, 0); } li += 1; }
            let m = |s: &mut Self, r: Ref| if r == NOREF { r } else { match rk(r) { TMP => { let x = map[ri(r)]; if x == NOREF { mk(IMM, 0) } else { x } } LOC => if own.is_some() && subst[ri(r)] != NOREF { subst[ri(r)] } else if b.locals[ri(r)].flags & MEM != 0 { let (a, o, t) = at(s, ri(r)); s.put(op::LOAD, 0, t, a, o) } else { r + l0 }, ADDR => r + l0, BIG => r + big, _ => r } };
            let lab = |l: u32| { let mut l = l; while b.labels[l as usize].alias != 0 { l = b.labels[l as usize].alias; } lab0 + l };
            let ty = if i.ty == NONE { NONE } else { res(g, b.ltres, i.ty) };
            let r = match i.op {
                op::LABEL | op::JMP => self.put(i.op, 0, 0, lab(i.a), 0),
                op::BRT | op::BRF => { let a = m(self, i.a); self.put(i.op, 0, 0, a, lab(i.b)) }
                op::SET => { let v = m(self, i.b); if b.locals[i.a as usize].flags & MEM != 0 { let (a, o, t) = at(self, i.a as usize); self.put(op::STORE, o as u16, t, a, v) } else { self.put(op::SET, 0, 0, i.a + l0, v) } }
                op::LOAD => { let a = m(self, i.a); let (a, o) = self.at(a, i.b); self.put(op::LOAD, 0, ty, a, o) }
                op::STORE => { let (a, v) = (m(self, i.a), m(self, i.b)); let (a, o) = self.at(a, i.x as u32); if o < 65536 { self.put(op::STORE, o as u16, ty, a, v) } else { let p = self.put(op::PADD, 0, 0, a, o); self.put(op::STORE, 0, ty, p, v) } }
                op::PADD | op::FIELD => { let a = m(self, i.a); let o = if i.op == op::PADD { i.b } else { g.field_off(ty, i.b) as u32 }; let (a, o) = self.at(a, o); self.put(op::PADD, 0, 0, a, o) }
                op::COPY | op::FILL => {
                    let e = &b.extra[i.a as usize..i.a as usize + 4]; let e = [m(self, e[0]), e[1], m(self, e[2]), e[3]];
                    let (d, o) = self.at(e[0], e[1]); let (s, so) = if i.op == op::COPY { self.at(e[2], e[3]) } else { (e[2], e[3]) };
                    let x = self.extra.len() as u32; self.extra.extend([d, o, s, so]); self.put(i.op, i.x, ty, x, 0)
                }
                op::CALL | op::CALLG => { let v = self.call(b, n, i, ty, &m, depth); map[n] = v.0; if n + 1 < b.insts.len() && b.insts[n + 1].op == op::RET2 { map[n + 1] = v.1; } continue; }
                op::RET2 => { if map[n] == NOREF { map[n] = self.put(op::RET2, 0, ty, map[n - 1], 0); } continue; }
                op::CAST => { let a = m(self, i.a); let from = res(g, b.ltres, i.b); if let Some(v) = self.cval(a).filter(|_| g.pw != 4 || ty != from) { let k = g.layout(ty).kind; if k != 0 { map[n] = self.imm(wrap(v, k)); continue; } } self.put(op::CAST, 0, ty, a, from) }
                op::ACONST | op::ACADDR | op::FNADDR => { let t = res(g, b.ltres, i.b); self.put(i.op, 0, ty, i.a, t) }
                op::SIZEOF => { map[n] = self.imm(g.layout(ty).size as i64); continue; }
                op::RET | op::RETG if own.is_some() => {
                    let (_, sret, gret, rl, end) = own.unwrap();
                    let (a, c) = (m(self, i.a), m(self, i.b));
                    let mut give = |s: &mut Self, j: u32, t: Ty, v: Ref| if gret { s.put(op::STORE, (j * g.pw) as u16, t, sret, v); } else { s.put(op::SET, 0, 0, if j == 0 { rl.0 } else { rl.1 }, v); };
                    if i.op == op::RETG {
                        let k = g.layout(ty).kind;
                        if mods(ty) != 0 && g.is_fat(ty) { for j in 0..2 { let v = self.put(op::LOAD, 0, t::USIZE, a, j * g.pw); give(self, j, t::USIZE, v); } }
                        else if k != 0 { let v = self.put(op::LOAD, 0, ty, a, 0); give(self, 0, ty, v); }
                        else if !g.is_unit(ty) { let x = self.extra.len() as u32; self.extra.extend([c, 0, a, 0]); self.put(op::COPY, 0, ty, x, 0); }
                    } else { let rt = res(g, b.ltres, b.ret); let rt = if mods(rt) != 0 && g.is_fat(rt) || rt == NONE { t::USIZE } else { rt }; if a != NOREF { give(self, 0, rt, a); } if c != NOREF { give(self, 1, t::USIZE, c); } }
                    self.put(op::JMP, 0, 0, end, 0)
                }
                op::RETG => { let (a, c) = (m(self, i.a), m(self, i.b)); self.put(op::RETG, 0, ty, a, c) }
                op::NOP | op::TRAP => self.put(i.op, 0, 0, 0, 0),
                _ => { let a = if has_a(i.op) { m(self, i.a) } else { i.a }; let c = if has_b(i.op) { m(self, i.b) } else { i.b };
                    if (op::MUL..=op::GE).contains(&i.op) { if let (Some(x), Some(y)) = (self.cval(a), self.cval(c)) { let k = g.layout(ty).kind; if let Some(v) = fold(i.op, x, y, if k == 0 { 15 } else { k }) { map[n] = self.imm(v); continue; } } }
                    self.put(i.op, 0, ty, a, c) }
            };
            map[n] = r;
        }
        while open.pop().is_some() { self.put(MARK, 0, 0, 2, 0); }
    }
    /// An address known as an offset from something in the frame.
    fn at(&self, a: Ref, o: u32) -> (Ref, u32) { if rk(a) == TMP && self.ins[ri(a)].op == op::PADD { let i = self.ins[ri(a)]; if rk(i.a) == ADDR { return (i.a, i.b + o); } } (a, o) }
    fn call(&mut self, b: &Ir, _n: usize, i: &Inst, ty: Ty, m: &dyn Fn(&mut Self, Ref) -> Ref, depth: u32) -> (Ref, Ref) {
        let g = self.g;
        let x = i.b as usize;
        let sret = m(self, b.extra[x + 1]);
        let gret = b.extra[x] & GRET != 0;
        let gc = (i.a & GENF != 0).then(|| { let (f, s, n) = b.gcalls[(i.a & !GENF) as usize]; (f, if n == TUPLE { res(g, b.ltres, s) } else { let l: Vec<Ty> = b.gargs[s as usize..(s + n) as usize].iter().map(|t| res(g, b.ltres, *t)).collect(); g.intern_tuple(&l) }) });
        let mut skip = None; // of a closure: how the environment is found
        let to = match gc {
            Some((f, t)) if f == FCALL => { let mut t = g.tuple_of(t)[0]; let mut d = 0; while mods(t) != 0 { t = g.deref(t).1; d += 1; } match g.tys[t as usize] { Tk::Closure(c, a) => { skip = Some(if g.clos[c as usize].ncaps != 0 { d } else { NONE }); Some((CLOF | c, a)) } _ => None } }
            Some((f, _)) if f == FPTR || f == FDROP => None,
            Some((f, t)) => match self.target(f, t) {
                None => { // `clone`
                    let ta = g.tuple_of(t)[0];
                    if g.flat(ta) && !g.is_fat(ta) {
                        let a = self.args(b, i, m); let p = self.val(a[0]);
                        self.took += 1;
                        if g.layout(ta).kind != 0 { let v = self.put(op::LOAD, 0, ta, p, 0); if gret { self.put(op::STORE, 0, ta, sret, v); } let l = self.local(ta, 0); self.put(op::SET, 0, 0, l, v); return (mk(LOC, l), NOREF); }
                        if !g.is_unit(ta) { let e = self.extra.len() as u32; self.extra.extend([sret, 0, p, 0]); self.put(op::COPY, 0, ta, e, 0); }
                        return (NOREF, NOREF);
                    }
                    None
                }
                x => x,
            },
            None => Some((i.a, g.intern_tuple(&[]))),
        };
        if let Some((f, t)) = to {
            let k = if depth < DEEP && self.ins.len() < LARGE && !self.stack.contains(&(f, t)) { self.kept(f) } else { None };
            if let Some(k) = k.filter(|k| self.took < *CALLS && k.insts.len() <= if f & CLOF != 0 || g.is_lazy(f as usize) { *HINTED } else { *SMALL } && Self::fit(k)) {
                let mut own = Own::default();
                let c = k.instance(g, t, &mut own);
                let mut args = self.args(b, i, m);
                match skip { None => {} Some(NONE) => { args.remove(0); } Some(d) => { let mut p = self.val(args[0]); for _ in 0..d { p = self.put(op::LOAD, 0, t::USIZE, p, 0); } args[0] = Arg::Val(p); } }
                let rt = res(g, c.ltres, c.ret);
                let rl = if rt == NONE { (NONE, NONE) } else if mods(rt) != 0 && g.is_fat(rt) { (self.local(t::USIZE, 0), self.local(t::USIZE, 0)) } else if g.layout(rt).kind != 0 { (self.local(rt, 0), NONE) } else { (NONE, NONE) };
                let end = self.nlab; self.nlab += 1;
                self.stack.push((f, t));
                self.took += 1;
                self.body(&c, Some((&args, sret, gret, rl, end)), depth + 1);
                self.stack.pop();
                self.put(op::LABEL, 0, 0, end, 0);
                let r = |l: u32| if l == NONE { NOREF } else { mk(LOC, l) };
                return (r(rl.0), r(rl.1));
            }
        }
        // As it was.
        let n = (b.extra[x] & NARGS) as usize;
        let mut e = vec![b.extra[x], sret];
        for j in 0..n {
            let r = b.extra[x + 2 + j]; let mut a = m(self, r);
            // wasm takes constants for 32 bits here; a cast to the same type, which is left alone from here on, tells what it is.
            if g.pw == 4 && (i.op == op::CALL || b.extra[x + 2 + n + j] == NONE) { let t = match rk(r) { TMP => b.insts[ri(r)].ty, LOC => b.locals[ri(r)].ty, _ => NONE }; let t = if t == NONE { t } else { res(g, b.ltres, t) }; if t != NONE && (rk(r) == LOC || matches!(b.insts[ri(r)].op, op::MUL..=op::WSUB | op::NEG | op::WNEG | op::CAST | op::LOAD | op::ACONST | op::CALL | op::CALLG)) && !g.is_unit(t) && g.layout(t).size == 8 && g.layout(t).kind != 0 { a = self.put(op::CAST, 0, t, a, t); } }
            e.push(a);
        }
        if i.op == op::CALLG { for j in 0..n { let t = b.extra[x + 2 + n + j]; e.push(if t == NONE { t } else { res(g, b.ltres, t) }); } }
        let xn = self.extra.len() as u32; self.extra.extend(e);
        let a = match gc { Some((f, t)) => { self.gcalls.push((f, t, TUPLE)); GENF | (self.gcalls.len() as u32 - 1) } _ => i.a };
        let r = self.put(i.op, 0, ty, a, xn);
        (r, NOREF)
    }

    // ------------------------------------------------------------ what each instruction reads
    #[inline(always)]
    fn each_ref(ins: &mut Inst, extra: &mut [u32], mut f: impl FnMut(&mut Ref, bool)) {
        let m = READS[ins.op as usize];
        if m & 1 != 0 && ins.a != NOREF { f(&mut ins.a, false); }
        if m & 2 != 0 && ins.b != NOREF { f(&mut ins.b, false); }
        if m & 4 != 0 { match ins.op {
            op::COPY => { let e = &mut extra[ins.a as usize..]; f(&mut e[0], true); f(&mut e[2], true); }
            op::FILL => { let e = &mut extra[ins.a as usize..]; f(&mut e[0], false); f(&mut e[2], false); }
            op::CALL | op::CALLG => { let e = &mut extra[ins.b as usize..]; let n = (e[0] & NARGS) as usize; if e[1] != NOREF { f(&mut e[1], false); } for r in &mut e[2..2 + n] { f(r, false); } }
            _ => {}
        } }
    }
    /// Counts uses, and removes what is unreachable or computes what nobody needs.
    fn sweep(&mut self) {
        for k in 0..self.ins.len() { let i = self.ins[k]; if matches!(i.op, op::BRT | op::BRF) { if let Some(c) = self.cval(i.a) { self.ins[k] = if (c != 0) == (i.op == op::BRT) { Inst { op: op::JMP, uses: 0, x: 0, ty: 0, a: i.b, b: 0 } } else { Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 } }; } } }
        // Code that is not reached goes, and labels nothing jumps to.
        let n = self.ins.len();
        let mut pos = buf(0u32, self.nlab as usize); let mut refs = buf(0u32, self.nlab as usize);
        for (k, i) in self.ins.iter().enumerate() { if i.op == op::LABEL { pos[i.a as usize] = k as u32; } }
        let mut seen = buf(false, n); let mut work = vec![0];
        while let Some(mut k) = work.pop() {
            while k < n && !seen[k] {
                seen[k] = true; let i = self.ins[k];
                let l = match i.op { op::JMP => i.a, op::BRT | op::BRF => i.b, _ => 0 };
                if l != 0 { refs[l as usize] += 1; work.push(pos[l as usize] as usize); }
                if ends(i.op) { break; }
                k += 1;
            }
        }
        for (k, i) in self.ins.iter_mut().enumerate() { if i.op != MARK && !seen[k] || i.op == op::LABEL && refs[i.a as usize] == 0 { i.op = op::NOP; i.a = 0; } }
        self.uses.clear(); self.uses.resize(n, 0);
        let mut read = buf(0u32, self.locals.len());
        // What is only computed where nothing comes by is part of a value that is not there (the fields of another variant).
        for k in 0..n { let mut i = self.ins[k]; let u = &mut self.uses; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| { if rk(*r) == TMP && !seen[ri(*r)] { *r = mk(IMM, 0); } match rk(*r) { TMP => u[ri(*r)] += 1, LOC => read[ri(*r)] += 1, _ => {} } }); self.ins[k] = i; }
        // Again only if a local lost its last read before a `SET` further on, in a loop.
        let mut kept = buf(false, self.locals.len());
        loop {
            let mut any = false;
            for k in (0..n).rev() {
                let mut i = self.ins[k];
                if matches!(i.op, op::CHKIDX | op::CHKLE) { if let (Some(x), Some(y)) = (self.cval(i.a), self.cval(i.b)) { let ok = (x as u64) < y as u64 || i.op == op::CHKLE && x == y; self.ins[k] = Inst { op: if ok { op::NOP } else { op::TRAP }, uses: 0, x: 0, ty: 0, a: 0, b: 0 }; } }
                if self.uses[k] == 0 && READS[i.op as usize] & 8 != 0 || i.op == op::SET && read[i.a as usize] == 0 && self.locals[i.a as usize].flags & MEM == 0 {
                    let u = &mut self.uses; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| match rk(*r) { TMP => u[ri(*r)] -= 1, LOC => { read[ri(*r)] -= 1; any |= read[ri(*r)] == 0 && kept[ri(*r)]; } _ => {} });
                    self.ins[k] = Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 };
                } else if i.op == op::SET { kept[i.a as usize] = true; }
            }
            if !any { break; }
        }
        // Close the gaps.
        let mut to = buf(0u32, n); let mut k = 0;
        for j in 0..n { to[j] = k; if self.ins[j].op != op::NOP || self.ins[j].a != 0 { self.ins[k as usize] = self.ins[j]; k += 1; } }
        self.ins.truncate(k as usize);
        for j in 0..k as usize { let mut i = self.ins[j]; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP { *r = mk(TMP, to[ri(*r)]); }); self.ins[j] = i; }
    }

    // ------------------------------------------------------------ aggregates
    /// The scalars that a value of type `t` consists of; false if they are not the same for all values.
    fn leaves(&self, t: Ty, off: u32, out: &mut Vec<Part>) -> bool {
        let g = self.g;
        if out.len() > 12 { return false; }
        if g.is_unit(t) { return true; }
        if mods(t) != 0 && g.is_fat(t) { for j in 0..2 { out.push(Part { off: off + j * g.pw, size: g.pw, ty: t::USIZE, loc: 0 }); } return true; }
        let l = g.layout(t);
        if l.kind != 0 { out.push(Part { off, size: l.size, ty: t, loc: 0 }); return true; }
        let mut all = |v: Vec<(Ty, u32)>| v.into_iter().all(|(t, o)| self.leaves(t, off + o, out));
        match g.tys[t as usize] {
            Tk::Tuple(a, n) => all((0..n).map(|i| (g.tylist[(a + i) as usize], g.field_off(t, i) as u32)).collect()),
            Tk::Closure(c, a) => { let c = g.clos[c as usize]; let a = g.tuple_of(a); all((0..c.ncaps).map(|i| (g.subst(g.tylist[(c.caps + i) as usize], a), g.field_off(t, i) as u32)).collect()) }
            Tk::Struct(d) | Tk::App(d, ..) | Tk::Enum(d) => {
                let ad = g.adts[d as usize];
                let l: &[Ty] = if let Tk::App(_, a, n) = g.tys[t as usize] { g.tylist.slice(a as usize, n as usize) } else { &[] };
                let (mut f0, mut n) = (ad.fields, ad.nfields);
                if ad.kind == 3 {
                    let vs = g.variants.slice(ad.variants as usize, ad.nvariants as usize);
                    let mut w = vs.iter().filter(|v| v.nfields != 0);
                    (f0, n) = w.next().map_or((0, 0), |v| (v.fields, v.nfields));
                    if w.next().is_some() { return false; }
                    let kd = ad.tag; out.push(Part { off, size: 1 << (kd & 3), ty: (if kd & 4 != 0 { t::I8 } else { t::U8 }) + (kd & 3) as u32, loc: 0 });
                }
                let mut all = |v: Vec<(Ty, u32)>| v.into_iter().all(|(t, o)| self.leaves(t, off + o, out));
                all((f0..f0 + n).map(|i| (g.subst(g.fields[i as usize].ty, l), if let Tk::App(..) = g.tys[t as usize] { g.field_off(t, i) as u32 } else { g.fields[i as usize].off })).collect())
            }
            _ => false,
        }
    }
    /// Is anything split?
    fn split(&mut self, params: &[u32]) -> bool {
        let g = self.g;
        let nl = self.locals.len();
        let mut ok: Vec<bool> = self.locals.iter().map(|l| l.flags & (MEM | PAIR | DFLAG) == MEM).collect();
        for p in params { ok[(p & 0x3fff_ffff) as usize] = false; }
        let mut parts: Vec<Vec<Part>> = (0..nl).map(|_| vec![]).collect();
        fn add(v: &mut Vec<Part>, p: Part) -> (bool, bool) { for q in v.iter() { if q.off == p.off && q.size == p.size { return (true, false); } if p.off < q.off + q.size && q.off < p.off + p.size { return (false, false); } } v.push(p); (v.len() <= 16, true) }
        let mut copies = vec![];
        for k in 0..self.ins.len() {
            let mut i = self.ins[k];
            match i.op {
                op::LOAD | op::STORE if rk(i.a) == ADDR => { let l = ri(i.a); if ok[l] { let s = g.layout(i.ty).size; ok[l] = add(&mut parts[l], Part { off: if i.op == op::LOAD { i.b } else { i.x as u32 }, size: s, ty: i.ty, loc: 0 }).0; } if i.op == op::STORE && rk(i.b) == ADDR { ok[ri(i.b)] = false; } }
                op::COPY => { let e = &self.extra[i.a as usize..i.a as usize + 4]; let (d, s) = (e[0], e[2]); if d == s && rk(d) == ADDR { ok[ri(d)] = false; } copies.push((k, d, e[1], s, e[3], i.ty)); }
                _ => Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == ADDR { ok[ri(*r)] = false; }),
            }
        }
        loop {
            let mut any = false;
            for &(_, d, doff, s, soff, ty) in &copies {
                let (dl, sl) = ((rk(d) == ADDR && ok[ri(d)]).then(|| ri(d)), (rk(s) == ADDR && ok[ri(s)]).then(|| ri(s)));
                let size = g.layout(ty).size;
                for (x, xo, y, yo) in [(dl, doff, sl, soff), (sl, soff, dl, doff)] {
                    let Some(x) = x else { continue };
                    let from = match y { Some(y) => parts[y].iter().filter(|p| p.off >= yo && p.off + p.size <= yo + size).map(|p| Part { off: p.off - yo + xo, ..*p }).collect(), None => { let mut v = vec![]; if !self.leaves(ty, xo, &mut v) { ok[x] = false; any = true; continue; } v } };
                    for p in from { let r = add(&mut parts[x], p); if !r.0 { ok[x] = false; } any |= r.1 || !r.0; if !r.0 { break; } }
                    // One that straddles the end of what is copied cannot be moved.
                    if ok[x] && parts[x].iter().any(|p| p.off < xo + size && p.off + p.size > xo && !(p.off >= xo && p.off + p.size <= xo + size)) { ok[x] = false; any = true; }
                }
            }
            if !any { break; }
        }
        if !(0..nl).any(|l| ok[l] && !parts[l].is_empty()) { return false; }
        for l in 0..nl { if ok[l] { for k in 0..parts[l].len() { parts[l][k].loc = self.local(parts[l][k].ty, 0); } } }
        let old = std::mem::take(&mut self.ins);
        let mut map = buf(0, old.len());
        let mut there = buf(false, nl);
        for (k, i) in old.iter().enumerate() {
            let mut i = *i;
            Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == ADDR && ok[ri(*r)] && !there[ri(*r)] { there[ri(*r)] = true; for p in &parts[ri(*r)] { self.ins.push(Inst { op: MARK, uses: 0, x: 0, ty: 0, a: 3, b: p.loc }); } });
            if i.op != op::COPY { Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP { *r = map[ri(*r)]; }); }
            let hit = |a: Ref, o: u32| if rk(a) == ADDR && ri(a) < nl && ok[ri(a)] { parts[ri(a)].iter().find(|p| p.off == o) } else { None };
            match i.op {
                op::LOAD => if let Some(p) = hit(i.a, i.b) { let l = mk(LOC, p.loc); map[k] = if g.layout(p.ty).kind != g.layout(i.ty).kind && g.layout(i.ty).size < 8 { self.put(op::CAST, 0, i.ty, l, p.ty) } else { let z = mk(IMM, 0); self.put(op::OR, 0, i.ty, l, z) }; continue; }
                op::STORE => if let Some(p) = hit(i.a, i.x as u32) { let p = *p; let v = if g.layout(p.ty).kind != g.layout(i.ty).kind && g.layout(i.ty).size < 8 { self.put(op::CAST, 0, p.ty, i.b, i.ty) } else { i.b }; map[k] = self.put(op::SET, 0, 0, p.loc, v); continue; }
                op::COPY => {
                    let e = [0, 1, 2, 3].map(|j| self.extra[i.a as usize + j]);
                    let e = [if rk(e[0]) == TMP { map[ri(e[0])] } else { e[0] }, e[1], if rk(e[2]) == TMP { map[ri(e[2])] } else { e[2] }, e[3]];
                    let (dl, sl) = (rk(e[0]) == ADDR && ok[ri(e[0])], rk(e[2]) == ADDR && ok[ri(e[2])]);
                    let size = g.layout(i.ty).size;
                    if dl || sl {
                        let (l, o) = if dl { (ri(e[0]), e[1]) } else { (ri(e[2]), e[3]) };
                        let ps: Vec<Part> = parts[l].iter().filter(|p| p.off >= o && p.off + p.size <= o + size).copied().collect();
                        for p in ps {
                            let r = p.off - o;
                            let v = if sl { let q = parts[ri(e[2])].iter().find(|q| q.off == r + e[3]).unwrap(); mk(LOC, q.loc) } else { self.put(op::LOAD, 0, p.ty, e[2], r + e[3]) };
                            if dl { self.put(op::SET, 0, 0, p.loc, v); } else { self.put(op::STORE, (r + e[1]) as u16, p.ty, e[0], v); }
                        }
                        continue;
                    }
                    let x = i.a as usize; self.extra[x..x + 4].copy_from_slice(&e);
                }
                _ => {}
            }
            self.ins.push(i); map[k] = mk(TMP, self.ins.len() as u32 - 1);
        }
        true
    }

    // ------------------------------------------------------------ values
    /// Replaces locals that are set once by their value, and copies of a local by it where it stays the same.
    fn values(&mut self, params: &[u32], sret: Ref) {
        let nl = self.locals.len();
        let mut sets = buf(0u32, nl); let mut val = buf(NOREF, nl);
        for p in params { sets[(p & 0x3fff_ffff) as usize] = 1; }
        if sret != NOREF { sets[ri(sret)] = 1; }
        for i in &self.ins { if i.op == op::SET { sets[i.a as usize] += 1; val[i.a as usize] = i.b; } }
        for l in 0..nl { if sets[l] != 1 || self.locals[l].flags & MEM != 0 || val[l] != NOREF && rk(val[l]) == LOC && sets[ri(val[l])] != 1 { val[l] = NOREF; } }
        // Not if the value may come from an earlier round of a loop in which the local is not new.
        let (mut st, mut c) = (vec![0u32], 0); let mut born = buf(NONE, nl);
        for i in &self.ins { match (i.op, i.a) { (MARK, 1) => { c += 1; st.push(c); } (MARK, 2) => { st.pop(); } (MARK, 3) => born[i.b as usize] = *st.last().unwrap(), (op::SET, l) => { let l = l as usize; if val[l] != NOREF && born[l] != NONE && born[l] != *st.last().unwrap() { val[l] = NOREF; } } _ => {} } }
        for k in 0..self.ins.len() { let mut i = self.ins[k]; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| for _ in 0..8 { if rk(*r) == LOC && val[ri(*r)] != NOREF && (rk(val[ri(*r)]) != TMP || ri(val[ri(*r)]) < k) { *r = val[ri(*r)]; } else { break; } }); self.ins[k] = i; }
        // `last`: up to where a value is read, or the end of the outermost loop that has the read but not the value.
        let n = self.ins.len();
        let mut last = buf(0u32, n);
        let (mut end, mut st) = (vec![], vec![]); // end of the loop starting at .0
        for (k, i) in self.ins.iter().enumerate() { if i.op == MARK && i.a == 1 { st.push(end.len()); end.push((k as u32, 0)); } else if i.op == MARK && i.a == 2 { end[st.pop().unwrap()].1 = k as u32; } }
        let (mut open, mut nl_) = (vec![], 0);
        for k in 0..n {
            let mut i = self.ins[k];
            if i.op == MARK { if i.a == 1 { open.push(end[nl_]); nl_ += 1; } else if i.a == 2 { open.pop(); } continue; }
            Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP { let d = ri(*r) as u32; let e = if open.last().is_some_and(|l: &(u32, u32)| l.0 > d) { open.iter().find(|l| l.0 > d).unwrap().1 } else { k as u32 }; let x = &mut last[d as usize]; *x = (*x).max(e); });
        }
        // Copies of a local that does not change while they are read.
        let mut same = buf(false, n); let mut next = buf(u32::MAX, nl);
        for k in (0..n).rev() { let i = self.ins[k]; if i.op == op::SET { next[i.a as usize] = k as u32; } else if i.op == op::OR && i.b == mk(IMM, 0) { let e = last[k]; if rk(i.a) == TMP { let x = &mut last[ri(i.a)]; *x = (*x).max(e); } same[k] = rk(i.a) != LOC || next[ri(i.a)] >= e; } }
        let mut map = buf(NOREF, n);
        for k in 0..n {
            let mut i = self.ins[k];
            Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| {
                while rk(*r) == TMP && map[ri(*r)] != NOREF { *r = map[ri(*r)]; }
            });
            if i.op == op::LOAD || i.op == op::STORE || i.op == op::PADD { let o = if i.op == op::STORE { i.x as u32 } else { i.b }; let (a, o) = self.at(i.a, o); if o < 65536 { i.a = a; if i.op == op::STORE { i.x = o as u16; } else { i.b = o; } } }
            if i.op == op::COPY { let x = i.a as usize; for j in [0, 2] { let (a, o) = self.at(self.extra[x + j], self.extra[x + j + 1]); (self.extra[x + j], self.extra[x + j + 1]) = (a, o); } }
            if same[k] { map[k] = i.a; }
            if (op::MUL..=op::GE).contains(&i.op) { if let (Some(x), Some(y)) = (self.cval(i.a), self.cval(i.b)) { let kd = self.g.layout(i.ty).kind; if let Some(v) = fold(i.op, x, y, if kd == 0 { 15 } else { kd }) { map[k] = self.imm(v); } } }
            if i.op == op::CAST && (i.ty != i.b || self.g.pw != 4) { if let Some(v) = self.cval(i.a) { let kd = self.g.layout(i.ty).kind; if kd != 0 { map[k] = self.imm(wrap(v, kd)); } } }
            self.ins[k] = i;
        }
        // What a once-set local was is read under its own name now only if it could not be replaced.
        for k in 0..n { let mut i = self.ins[k]; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| while rk(*r) == TMP && map[ri(*r)] != NOREF { *r = map[ri(*r)]; }); self.ins[k] = i; }
    }
    /// Copies a short block that ends in a test to where it is jumped to from, if there its outcome is known.
    fn thread(&mut self) -> bool {
        let n = self.ins.len();
        let mut pos = buf(NONE, self.nlab as usize);
        for (k, i) in self.ins.iter().enumerate() { if i.op == op::LABEL { pos[i.a as usize] = k as u32; } }
        // Per label: the block, if it is short and ends in a test: (start, position of the branch).
        let short = |s: &Self, l: u32| -> Option<(usize, usize)> {
            let p = pos[l as usize]; if p == NONE { return None; }
            let a = p as usize + 1; let mut k = a; let mut c = 0;
            while k < n { match s.ins[k].op { op::BRT | op::BRF => return Some((a, k)), MARK => if matches!(s.ins[k].a, 1 | 2) { return None; }, op::SET | op::EQ..=op::GE | op::OR | op::XOR | op::CAST => c += 1, op::LABEL if k == a => return None, _ => return None } if c > 6 { return None; } k += 1; }
            None
        };
        // Values used outside of their block forbid copying it.
        let mut far = buf(false, n); let mut blk = buf(0u32, n); let mut c = 0;
        for k in 0..n { if self.ins[k].op == op::LABEL { c += 1; } blk[k] = c; if matches!(self.ins[k].op, op::BRT | op::BRF) { c += 1; } }
        for k in 0..n { let mut i = self.ins[k]; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP && blk[ri(*r)] != blk[k] { far[ri(*r)] = true; }); }
        // wasm cannot jump into a loop: every loop spans from its label to the last jump back. A threaded jump must neither enter one nor make a new one or a longer one.
        let mut loops: Vec<(usize, usize)> = vec![];
        if self.g.pw == 4 { for k in 0..n { let i = self.ins[k]; let l = match i.op { op::JMP => i.a, op::BRT | op::BRF => i.b, _ => continue }; let p = pos[l as usize] as usize; if p < k { match loops.iter_mut().find(|x| x.0 == p) { Some(x) => x.1 = k, _ => loops.push((p, k)) } } } }
        let into = |s: &Self, k: usize, w: &(usize, usize, bool)| { if s.g.pw != 4 { return true; } let to = if w.2 { pos[s.ins[w.1].b as usize] as usize } else { w.1 + 1 }; if to <= k { loops.iter().any(|x| x.0 == to && x.1 >= k) } else { !loops.iter().any(|x| k < x.0 && x.0 < to && to <= x.1) } };
        // A block may go on after its test; what follows must not need its values either.
        let old = std::mem::take(&mut self.ins);
        let mut after: Vec<(usize, u32)> = vec![]; // new labels after the branch at a position
        let mut map = buf(NOREF, old.len());
        let mut known: Vec<(u32, Ref)> = vec![]; // what locals hold at this point of a block
        let mut any = false;
        let mut out: Vec<(Option<usize>, Inst)> = vec![];
        self.ins = old;
        for k in 0..n {
            let i = self.ins[k];
            match i.op { op::LABEL => {
                // Falling into a block is a jump to it.
                if k > 0 && !out.last().is_some_and(|x| ends(x.1.op)) { if let Some(w) = self.outcome(i.a, &known, &short, &far).filter(|w| into(self, k - 1, w)) { any = true; self.copy_block(w, &known, &mut out, &mut after); } }
                known.clear();
            }
            op::SET => { known.retain(|x| x.0 != i.a && x.1 != mk(LOC, i.a)); let v = i.b; if rk(v) != TMP { if known.len() > 15 { known.remove(0); } known.push((i.a, v)); } }
            op::JMP => if let Some(w) = self.outcome(i.a, &known, &short, &far).filter(|w| into(self, k, w)) { any = true; self.copy_block(w, &known, &mut out, &mut after); continue; },
            _ => {} }
            out.push((Some(k), i));
        }
        if !any { return false; }
        self.ins.clear();
        let mut new = buf(0u32, n); for (p, l) in after { new[p] = l; }
        for (k, i) in out {
            let mut i = i;
            if let Some(k) = k { Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP { *r = map[ri(*r)]; }); map[k] = mk(TMP, self.ins.len() as u32); }
            self.ins.push(i);
            if let Some(k) = k { if new[k] != 0 { self.put(op::LABEL, 0, 0, new[k], 0); } }
        }
        true
    }
    /// Where a jump to label `l` leads if `known` holds: the sets on the way, and the branch with whether it is taken.
    fn outcome(&self, l: u32, known: &[(u32, Ref)], short: &dyn Fn(&Self, u32) -> Option<(usize, usize)>, far: &[bool]) -> Option<(usize, usize, bool)> {
        let (a, e) = short(self, l)?;
        let mut kn: Vec<(u32, Ref)> = known.to_vec();
        let mut v: Vec<(usize, Option<i64>)> = vec![];
        let get = |kn: &Vec<(u32, Ref)>, v: &Vec<(usize, Option<i64>)>, r: Ref| match rk(r) { TMP => v.iter().find(|x| x.0 == ri(r)).and_then(|x| x.1), LOC => kn.iter().find(|x| x.0 == ri(r) as u32).and_then(|x| self.cval(x.1)), _ => self.cval(r) };
        for k in a..e {
            let i = self.ins[k];
            if far[k] { return None; }
            match i.op {
                op::SET => { let x = i.b; if rk(x) == TMP { return None; } let x = if rk(x) == LOC { kn.iter().find(|y| y.0 == ri(x) as u32).map_or(x, |y| y.1) } else { x }; kn.retain(|y| y.0 != i.a && y.1 != mk(LOC, i.a)); kn.push((i.a, x)); }
                MARK => {}
                _ => { let (x, y) = (get(&kn, &v, i.a), if i.op == op::CAST { Some(0) } else { get(&kn, &v, i.b) }); let kd = self.g.layout(i.ty).kind; let kd = if kd == 0 { 15 } else { kd }; v.push((k, x.zip(y).and_then(|(x, y)| if i.op == op::CAST { Some(wrap(x, kd)) } else { fold(i.op, x, y, kd) }))); }
            }
        }
        let c = get(&kn, &v, self.ins[e].a)?;
        Some((a, e, (c != 0) == (self.ins[e].op == op::BRT)))
    }
    fn copy_block(&mut self, w: (usize, usize, bool), _known: &[(u32, Ref)], out: &mut Vec<(Option<usize>, Inst)>, after: &mut Vec<(usize, u32)>) {
        for k in w.0..w.1 { if self.ins[k].op == op::SET { out.push((None, self.ins[k])); } }
        let to = if w.2 { self.ins[w.1].b } else { match after.iter().find(|x| x.0 == w.1) { Some(x) => x.1, _ => { let l = self.nlab; self.nlab += 1; after.push((w.1, l)); l } } };
        out.push((None, Inst { op: op::JMP, uses: 0, x: 0, ty: 0, a: to, b: 0 }));
    }
    /// Jumps to jumps, and branches around a jump.
    fn jumps(&mut self) {
        let mut to: Vec<u32> = (0..self.nlab).collect();
        let next = |ins: &[Inst], mut k: usize| { while k < ins.len() && ins[k].op == MARK && matches!(ins[k].a, 0 | 3) { k += 1; } k };
        let pass = |i: Inst| i.op == op::LABEL || i.op == MARK && !matches!(i.a, 1 | 2);
        for k in 0..self.ins.len() { if self.ins[k].op == op::LABEL { let mut j = k + 1; while j < self.ins.len() && pass(self.ins[j]) { j += 1; } if j < self.ins.len() && self.ins[j].op == op::JMP && self.ins[j].a != self.ins[k].a { to[self.ins[k].a as usize] = self.ins[j].a; } } }
        let go = |mut l: u32| { for _ in 0..16 { if to[l as usize] == l { break; } l = to[l as usize]; } l };
        for k in 0..self.ins.len() {
            match self.ins[k].op { op::JMP => { let a = go(self.ins[k].a); self.ins[k].a = a; let mut j = k + 1; while j < self.ins.len() && matches!(self.ins[j].op, op::LABEL | MARK) { if self.ins[j].op == op::LABEL && self.ins[j].a == a { self.ins[k] = Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 }; break; } j += 1; } } op::BRT | op::BRF => {
                self.ins[k].b = go(self.ins[k].b);
                let j = next(&self.ins, k + 1); let l = next(&self.ins, j + 1);
                if l < self.ins.len() && self.ins[j].op == op::JMP && self.ins[l].op == op::LABEL && self.ins[l].a == self.ins[k].b { let t = go(self.ins[j].a); let i = &mut self.ins[k]; i.op = if i.op == op::BRT { op::BRF } else { op::BRT }; i.b = t; self.ins[j] = Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 }; }
            } _ => {} }
        }
    }

    /// Values are there before they are read (`STAT`).
    fn check(&mut self, at: usize) { for k in 0..self.ins.len() { let mut i = self.ins[k]; let ins = &self.ins; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP && (ri(*r) >= k || matches!(ins[ri(*r)].op, op::NOP | op::SET | op::LABEL | op::JMP | op::STORE)) { { let nl = self.nlab; let _ = nl; for (n, x) in ins.iter().enumerate().take(k + 1) { eprintln!("  %{n} {} {} {:x} {:x}", OPS[x.op as usize], x.ty, x.a, x.b); } panic!("after {at}: %{k} {} reads %{} {}", OPS[ins[k].op as usize], ri(*r), OPS[ins[ri(*r)].op as usize]); } }); } }
    /// Runs everything on `b`; false: nothing was taken in, `b` stays as it is.
    pub fn run(&mut self, b: &Ir) -> bool {
        macro_rules! tm { ($n:expr, $e:expr) => {{ let t = STAT.then(std::time::Instant::now); let r = $e; if let Some(t) = t { self.time[$n] += t.elapsed().as_nanos() as u64; self.time[$n + 6] += self.ins.len() as u64; self.check($n); } r }} }
        self.ins.clear(); self.extra.clear(); self.locals.clear(); self.bigs.clear(); self.gcalls.clear(); self.nlab = 1; self.took = 0; self.stack.clear();
        let t0 = std::time::Instant::now();
        if !Self::fit(b) || b.ncalls == 0 { return false; }
        tm!(0, self.body(b, None, 0));
        if self.took == 0 { return false; }
        let n0 = self.ins.len();
        // For finding the fn that goes wrong: only the first so many.
        if *MAX != u32::MAX || *MIN != 0 { let n = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed); if n >= *MAX || n < *MIN { return false; } }
        tm!(1, self.values(b.params, b.sret)); tm!(2, self.sweep());
        for _ in 0..3 { if !tm!(3, self.split(b.params)) { break; } tm!(1, self.values(b.params, b.sret)); tm!(2, self.sweep()); }
        for _ in 0..3 { if !tm!(4, self.thread()) { break; } tm!(4, self.jumps()); tm!(2, self.sweep()); tm!(1, self.values(b.params, b.sret)); }
        tm!(4, self.jumps()); tm!(2, self.sweep());
        tm!(5, self.finish(b));
if *STAT { eprintln!("STAT {} {} {} {} {} {}", b.insts.len(), n0, self.ins.len(), self.locals.len(), self.took, t0.elapsed().as_nanos()); eprintln!("TIME {:?}", self.time); }
        true
    }

    // ------------------------------------------------------------ the result
    fn finish(&mut self, b: &Ir) {
        let g = self.g;
        let o = &mut self.out;
        o.clear();
        o.sret = b.sret; o.ret = b.ret; o.ltres.clear(); o.unsorted = true; o.params.extend(b.params);
        o.ret = if b.ret == NONE { NONE } else { res(g, b.ltres, b.ret) };
        o.labels.resize(self.nlab as usize, Lab { refs: 0, alias: 0 });
        o.bigs.extend(&self.bigs); o.gcalls.extend(&self.gcalls); o.extra.extend(&self.extra);
        for l in &self.locals { o.locals.push(Local { ty: l.ty, start: u32::MAX, end: 0, weight: 0, call_s: 0, call_e: 0, last_mod: 0, loopid: 0, depth: 0, flags: l.flags }); }
        for &p in b.params { let x = &mut o.locals[(p & 0x3fff_ffff) as usize]; x.start = 0; if x.flags & MEM != 0 { x.end = u32::MAX; } }
        if b.sret != NOREF { o.locals[ri(b.sret)].start = 0; }
        let n = self.ins.len();
        o.insts.extend(self.ins.iter().map(|i| if i.op == MARK { Inst { a: 0, b: 0, ..*i } } else { *i }));
        let (mut stack, mut block, mut call): (Vec<u32>, u32, u32) = (vec![], 0, 0);
        fn mention(o: &mut Body, stack: &[u32], l: usize, p: u32) {
            let (depth, nc) = (stack.len(), o.ncalls);
            let x = &mut o.locals[l];
            if x.start == u32::MAX { x.start = p; x.call_s = nc; x.depth = depth as u8; }
            x.end = p; x.call_e = nc; x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
            if depth > x.depth as usize { x.loopid = stack[x.depth as usize]; }
        }
        // Hints are for values with one use.
        let mut one = std::mem::take(&mut self.uses); one.clear(); one.resize(n, 0);
        for k in 0..n { let mut i = self.ins[k]; Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| if rk(*r) == TMP { one[ri(*r)] += 1; }); }
        let mut deep = vec![0u8; n];
        for k in 0..n {
            deep[k] = stack.len() as u8;
            let mut i = self.ins[k];
            let p = k as u32;
            if i.op == MARK { if i.a == 1 { o.loops.push(LoopRange { start: p, end: 0, calls: 0 }); stack.push(o.loops.len() as u32 - 1); } else if i.a == 3 { let x = &mut o.locals[i.b as usize]; if x.start == u32::MAX { x.start = p; x.call_s = o.ncalls; x.depth = stack.len() as u8; } } else if i.a == 2 { let l = stack.pop().unwrap() as usize; (o.loops[l].end, o.loops[l].calls) = (p, o.ncalls); } continue; }
            if i.op == op::SET && rk(i.b) == TMP && ri(i.b) + 1 == k && one[k - 1] == 1 && i.a < (HINT - HLOC) as u32 && o.insts[k - 1].x == 0 && o.insts[k - 1].op != op::RET2 { o.insts[k - 1].x = HLOC + i.a as u16; }
            if matches!(i.op, op::BRT | op::BRF) && rk(i.a) == TMP && ri(i.a) + 1 == k && (op::EQ..=op::GE).contains(&o.insts[k - 1].op) && one[k - 1] == 1 { o.insts[k - 1].x = FUSED; }
            if i.op == op::CALL { let e = &self.extra[i.b as usize..]; for j in 0..((e[0] & NARGS) as usize).min(8) { let a = e[2 + j]; if rk(a) == TMP { let x = &mut o.insts[ri(a)]; if one[ri(a)] == 1 && x.x == 0 { x.x = HARG + j as u16; } } } }
            Self::each_ref(&mut i, &mut self.extra, |r: &mut Ref, _| match rk(*r) {
                TMP => {
                    let t = ri(*r);
                    o.insts[t].uses = o.insts[t].uses.saturating_add(1);
                    if o.insts[t].x & CROSS == 0 && ((t as u32) < block || (t as u32) < call) {
                        let l = o.locals.len() as u32;
                        let d = deep[t];
                        o.locals.push(Local { ty: NONE, start: t as u32, end: 0, weight: 1 << (3 * d.min(5)), call_s: u32::MAX, call_e: 0, last_mod: 0, loopid: 0, depth: d, flags: 0 });
                        if l >= HINT as u32 { o.bigcross.push((t as u32, l)); }
                        o.insts[t].x = CROSS | l.min(HINT as u32) as u16;
                    }
                    if o.insts[t].x & CROSS != 0 { let h = o.insts[t].x & HINT; let l = if h != HINT { h as usize } else { o.bigcross.iter().find(|c| c.0 == t as u32).unwrap().1 as usize }; mention(o, &stack, l, p); }
                }
                LOC => mention(o, &stack, ri(*r), p),
                ADDR => { let x = &mut o.locals[ri(*r)]; x.flags |= MEM; x.end = u32::MAX; }
                _ => {}
            });
            match i.op {
                op::SET => mention(o, &stack, i.a as usize, p),
                op::LABEL => block = p + 1,
                op::JMP => o.labels[i.a as usize].refs += 1,
                op::BRT | op::BRF => o.labels[i.b as usize].refs += 1,
                op::CALL | op::CALLG => { let c = (self.extra[i.b as usize] & NARGS) as u32; o.max_args = o.max_args.max(if i.op == op::CALLG { 2 * c } else { c }); o.ncalls += 1; call = p; }
                _ => {}
            }
        }
        self.uses = one;
        for l in &mut o.locals { if l.start == u32::MAX { l.start = 0; } }
    }
}

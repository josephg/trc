//! Per-function linear IR. 16-byte instructions; operands are tagged refs so locals, constants and
//! addresses never need instructions of their own.
pub type Ref = u32;
pub const NOREF: Ref = u32::MAX;
pub const TMP: u32 = 0; pub const LOC: u32 = 1; pub const IMM: u32 = 2; pub const BIG: u32 = 3; pub const ADDR: u32 = 4; pub const OBJ: u32 = 5;
#[inline]
pub fn rk(r: Ref) -> u32 { r >> 29 }
#[inline]
pub fn ri(r: Ref) -> usize { (r & 0x1fff_ffff) as usize }
#[inline]
pub fn mk(k: u32, i: u32) -> Ref { k << 29 | i }

macro_rules! ops { ($($n:ident)*) => { #[allow(clippy::upper_case_acronyms, non_camel_case_types)] #[repr(u8)] enum O_ {$($n),*} pub mod op { use super::O_; $(pub const $n: u8 = O_::$n as u8;)* } } }
ops! {
  MUL DIV REM ADD SUB SHL SHR AND XOR OR // checked; token order
  WMUL WADD WSUB                         // wrapping
  EQ NE LT GT LE GE                      // token order; ty = operand type
  NEG NOT WNEG
  CAST      // a: value, b: source type, ty: target
  SET       // local a = b
  LOAD      // ty, a = ptr, b = offset
  STORE     // ty, a = ptr, b = value, x = offset
  PADD      // a = ptr, b = byte offset (constant)
  FIELD     // a = ptr, b = field index, ty = aggregate type (layout not yet known)
  ELEM      // a = ptr, b = index ref, ty = element type
  COPY FILL // extra[a..]: dst, doff, src, soff | dst, doff, val, count (FILL with x = 1: val is an address)
  CHKIDX    // trap unless a < b (unsigned)
  CHKLE     // trap unless a <= b
  CALL      // ty = ret, a = fn or GENF | gcalls index, b = extra[nargs, sret, args..]
  CALLG     // call in a generic body with operands whose register class depends on the instance:
            // extra[nargs, sret, args.., types..]; an argument with a type (!= NONE) is the address of the value
  RET2      // second result register of the preceding call
  LABEL JMP BRT BRF // a = label | a = label | a = cond, b = label
  RET       // a, b = values or NOREF
  RETG      // ty = generic return type, a = address of the value, b = saved sret pointer
  SIZEOF    // size of ty
  ACONST ACADDR // value (a scalar) | address of the value of const a for its arguments b (a tuple type)
  FNADDR    // address of the code of b, a fn item or closure type
  TRAP
  NOP
  INITP MOVEP // the value at path a (see `Path`) is there | was moved away or is not there yet; b = token, or NONE. Only `Fx::elab` reads them
  DROP      // drops the value of type ty at address a. Before `elab`: b = path or NONE; after: see DF_*
  DSET      // drop flag (a local) a = x, or b flags at extra[a..]
}
/// `DROP`: unless ty is a closure that is only `FnOnce`, whose call has done it | b is the flag that decides | extra[b..] says
/// what is left: count, then per path from the root down (path, `ST_*` or flag local).
pub const DF_ONCE: u16 = 1; pub const DF_FLAG: u16 = 2; pub const DF_OPEN: u16 = 4;
pub const ST_DEAD: u32 = u32::MAX; pub const ST_LIVE: u32 = u32::MAX - 1;
/// Bits of `Inst::x` for value-producing instructions; the low 14 bits are a placement hint.
pub const CROSS: u16 = 1 << 15; // value outlives its register scope: lives in local `hint`
pub const FUSED: u16 = 1 << 14; // compare consumed by the branch right after it
pub const HINT: u16 = FUSED - 1;
pub const HARG: u16 = 1; // hints 1..=8: argument register; HLOC + n: local n
pub const HLOC: u16 = 16;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Inst { pub op: u8, pub uses: u8, pub x: u16, pub ty: u32, pub a: u32, pub b: u32 }

pub const MEM: u8 = 1; // must live in memory (aggregate or address taken)
pub const HELD: u8 = 4; // was read, then used after a store or call
pub const PAIR: u8 = 2; // the following local must be adjacent in memory
pub const DFLAG: u8 = 8; // drop flag of a value of type `ty`: nothing at all if that needs no drop
#[derive(Clone, Copy)]
pub struct Local { pub ty: u32, pub start: u32, pub end: u32, pub weight: u32, pub call_s: u32, pub call_e: u32, pub last_mod: u32, pub loopid: u32, pub depth: u8, pub flags: u8 }
/// Flag in `CALLG`'s nargs: the result has parameter type and is expected at `sret` whatever its class.
pub const GRET: u32 = 1 << 31;
pub const TUPLE: u32 = u32::MAX;
/// `CALL`: the callee is generic, see `Body::gcalls`.
pub const GENF: u32 = 1 << 29;
/// `Body::params` in a generic body: value of parameter type, kept in memory local `p & !PARAMT`.
pub const PARAMT: u32 = 1 << 31;
/// `Body::params` after instantiation: how incoming register `i` reaches the local (top 2 bits).
pub const PM_REG: u32 = 0; pub const PM_LO: u32 = 1; pub const PM_HI: u32 = 2; pub const PM_PTR: u32 = 3;
#[derive(Clone, Copy)]
pub struct LoopRange { pub start: u32, pub end: u32, pub calls: u32 }
#[derive(Clone, Copy)]
pub struct Lab { pub refs: u32, pub alias: u32 }

/// A value whose moves are tracked: a variable or temporary, or field `fld` (numbered as in `FIELD`) of `par`.
#[derive(Clone, Copy)]
pub struct Path { pub par: u32, pub fld: u32, pub ty: u32 }

/// Everything codegen needs about one function body; buffers are reused between functions.
#[derive(Default)]
pub struct Body {
    pub insts: Vec<Inst>, pub extra: Vec<u32>, pub locals: Vec<Local>, pub labels: Vec<Lab>, pub loops: Vec<LoopRange>,
    pub bigs: Vec<i64>, pub params: Vec<u32>, pub sret: u32, pub ncalls: u32, pub unsorted: bool, pub max_stack_args: u32,
    pub ltres: Vec<u32>, pub bigcross: Vec<(u32, u32)>,
    /// Calls of generic fns: (fn, first type argument in `gargs`, count) or, in a kept body, (fn, tuple type of the arguments, `TUPLE`).
    pub gcalls: Vec<(u32, u32, u32)>, pub gargs: Vec<u32>,
    /// Moves (see `Fx::elab`): paths, the path + 1 of each local that is one, and whether there is anything to do.
    pub paths: Vec<Path>, pub lroot: Vec<u32>, pub drops: bool,
}
/// The IR of a generic fn, kept for its instances: an exact copy in the shared arena, so that the buffers it was built
/// in stay with the body pass, already grown and mapped.
#[derive(Clone, Copy)]
pub struct Kept {
    insts: &'static [Inst], extra: &'static [u32], locals: &'static [Local], labels: &'static [Lab], loops: &'static [LoopRange], bigs: &'static [i64], params: &'static [u32],
    ltres: &'static [u32], bigcross: &'static [(u32, u32)], gcalls: &'static [(u32, u32, u32)], paths: &'static [Path],
    sret: u32, ncalls: u32, max_stack_args: u32, unsorted: bool,
}
fn keep<T: Copy>(a: &crate::util::VArr<u64>, v: &[T]) -> &'static [T] {
    const { assert!(std::mem::align_of::<T>() <= 8) };
    if v.is_empty() { return &[]; }
    unsafe { let p = a.alloc(std::mem::size_of_val(v).div_ceil(8)) as *mut T; std::ptr::copy_nonoverlapping(v.as_ptr(), p, v.len()); std::slice::from_raw_parts(p, v.len()) }
}
#[inline]
fn refill<T: Copy>(d: &mut Vec<T>, s: &[T]) { d.clear(); d.extend_from_slice(s); }
impl Body {
    /// Moves every type that depends on generic parameters to `ltres`, one entry per distinct type.
    fn slot_types(&mut self, g: &crate::glob::G) {
        use crate::glob::{LOCAL, NONE};
        let base = self.ltres.len();
        let (ltres, mut last) = (&mut self.ltres, (NONE, 0));
        let mut slot = |t: &mut u32| if *t & LOCAL == 0 && *t != 0 && g.hasp(*t) {
            if last.0 != *t { let i = ltres[base..].iter().position(|x| x == t).unwrap_or_else(|| { ltres.push(*t); ltres.len() - 1 - base }); last = (*t, LOCAL | (base + i) as u32); }
            *t = last.1;
        };
        for i in &mut self.insts {
            slot(&mut i.ty);
            if matches!(i.op, op::CAST | op::ACONST | op::ACADDR | op::FNADDR) { slot(&mut i.b); }
            if i.op == op::CALLG { let x = i.b as usize; let n = (self.extra[x] & !GRET) as usize; for t in &mut self.extra[x + 2 + n..x + 2 + 2 * n] { slot(t); } }
        }
        for l in &mut self.locals { slot(&mut l.ty); }
        for p in &mut self.paths { slot(&mut p.ty); }
        for c in &mut self.gcalls { let mut t = g.intern_tuple(&self.gargs[c.1 as usize..(c.1 + c.2) as usize]); slot(&mut t); *c = (c.0, t, TUPLE); }
    }
    /// For the body of a closure, whose inferred types are in the table of the fn it is in: makes all types global.
    pub fn settle(&mut self, g: &crate::glob::G) {
        use crate::glob::{res, LOCAL, NONE};
        let lt = std::mem::take(&mut self.ltres);
        let f = |t: &mut u32| if *t & LOCAL != 0 && *t != NONE { *t = res(g, &lt, *t); };
        for i in &mut self.insts {
            f(&mut i.ty);
            if matches!(i.op, op::CAST | op::ACONST | op::ACADDR | op::FNADDR) { f(&mut i.b); }
            if i.op == op::CALLG { let x = i.b as usize; let n = (self.extra[x] & !GRET) as usize; for t in &mut self.extra[x + 2 + n..x + 2 + 2 * n] { f(t); } }
        }
        for l in &mut self.locals { f(&mut l.ty); }
        for p in &mut self.paths { f(&mut p.ty); }
        self.ltres = lt;
    }
    pub fn keep(&mut self, g: &crate::glob::G) -> *const Kept {
        self.slot_types(g);
        let a = &g.arena;
        let k = Kept { insts: keep(a, &self.insts), extra: keep(a, &self.extra), locals: keep(a, &self.locals), labels: keep(a, &self.labels), loops: keep(a, &self.loops), bigs: keep(a, &self.bigs), params: keep(a, &self.params),
            ltres: keep(a, &self.ltres), bigcross: keep(a, &self.bigcross), gcalls: keep(a, &self.gcalls), paths: keep(a, &self.paths), sret: self.sret, ncalls: self.ncalls, max_stack_args: self.max_stack_args, unsorted: self.unsorted };
        &keep(a, &[k])[0]
    }
    pub fn clear(&mut self) {
        self.insts.clear(); self.extra.clear(); self.locals.clear(); self.labels.clear(); self.loops.clear(); self.bigs.clear(); self.params.clear(); self.bigcross.clear(); self.gcalls.clear(); self.gargs.clear();
        if self.drops || !self.lroot.is_empty() { self.paths.clear(); self.lroot.clear(); self.drops = false; }
        self.sret = NOREF; self.ncalls = 0; self.unsorted = false; self.max_stack_args = 0;
        self.labels.push(Lab { refs: 0, alias: 0 }); self.loops.push(LoopRange { start: 0, end: 0, calls: 0 });
    }
    /// Makes `self` the instance of generic body `s` for `args`. All types that depend on parameters sit in
    /// `ltres` (see `keep`), so nothing else needs a look: codegen resolves them as it does inferred types.
    pub fn instantiate(&mut self, g: &crate::glob::G, s: &Kept, args: &[u32]) {
        use crate::glob::{mods, res};
        refill(&mut self.insts, s.insts); refill(&mut self.extra, s.extra); refill(&mut self.locals, s.locals); refill(&mut self.labels, s.labels); refill(&mut self.loops, s.loops); refill(&mut self.bigs, s.bigs);
        refill(&mut self.bigcross, s.bigcross); refill(&mut self.gcalls, s.gcalls); refill(&mut self.paths, s.paths);
        (self.sret, self.ncalls, self.unsorted, self.max_stack_args) = (s.sret, s.ncalls, s.unsorted, s.max_stack_args);
        self.ltres.clear();
        for &t in s.ltres { self.ltres.push(if t & crate::glob::LOCAL == 0 { g.subst(t, args) } else { t }); }
        self.params.clear();
        for &p in s.params {
            if p & PARAMT == 0 { self.params.push(p); continue; }
            let l = p & !PARAMT;
            let t = res(g, &self.ltres, self.locals[l as usize].ty);
            let y = g.layout(t);
            if mods(t) != 0 && g.is_fat(t) { self.params.extend([l | PM_LO << 30, l | PM_HI << 30]); } else if y.kind != 0 { self.params.push(l | PM_LO << 30); } else if !g.is_unit(t) { self.params.push(l | PM_PTR << 30); }
        }
    }
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> { match rk(r) { IMM => Some(((r << 3) as i32 >> 3) as i64), BIG => Some(self.bigs[ri(r)]), _ => None } }
}
/// Truncates `v` to scalar kind `k` and re-extends: the canonical constant form.
#[inline]
pub fn wrap(v: i64, k: u8) -> i64 { let sh = 64 - (8 << (k & 3)); if k & 4 != 0 { v << sh >> sh } else { ((v as u64) << sh >> sh) as i64 } }
/// Folds a checked integer operation; None if it would panic.
pub fn fold(o: u8, a: i64, b: i64, k: u8) -> Option<i64> {
    let ext = |v: i64| if k & 4 != 0 { v as i128 } else { v as u64 as i128 };
    let (x, y) = (ext(a), ext(b));
    let bits = 8i64 << (k & 3);
    let r = match o {
        op::MUL => x * y, op::ADD => x + y, op::SUB => x - y,
        op::DIV => x.checked_div(y)?,
        op::REM => { if y == 0 || (y == -1 && x == -(1i128 << (bits - 1))) { return None; } x % y }
        op::SHL | op::SHR => { if !(0..bits).contains(&b) { return None; } return Some(if o == op::SHL { wrap(a.wrapping_shl(b as u32), k) } else { wrap((x >> b) as i64, k) }); }
        op::AND => return Some(a & b), op::OR => return Some(a | b), op::XOR => return Some(a ^ b),
        op::WMUL => return Some(wrap(a.wrapping_mul(b), k)), op::WADD => return Some(wrap(a.wrapping_add(b), k)), op::WSUB => return Some(wrap(a.wrapping_sub(b), k)),
        op::EQ => (x == y) as i128, op::NE => (x != y) as i128, op::LT => (x < y) as i128, op::GT => (x > y) as i128, op::LE => (x <= y) as i128, op::GE => (x >= y) as i128,
        _ => return None,
    };
    if (op::EQ..=op::GE).contains(&o) { return Some(r as i64); }
    let v = r as i64;
    if ext(wrap(v, k)) == r { Some(v) } else { None }
}

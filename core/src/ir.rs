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
  TRAP
}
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

/// Everything codegen needs about one function body; buffers are reused between functions.
#[derive(Default)]
pub struct Body {
    pub insts: Vec<Inst>, pub extra: Vec<u32>, pub locals: Vec<Local>, pub labels: Vec<Lab>, pub loops: Vec<LoopRange>,
    pub bigs: Vec<i64>, pub params: Vec<u32>, pub sret: u32, pub ncalls: u32, pub unsorted: bool, pub max_stack_args: u32,
    pub ltres: Vec<u32>, slots: Vec<u32>, shape: Vec<u32>, pub bigcross: Vec<(u32, u32)>,
    /// Calls of generic fns: (fn, first type argument in `gargs`, count) or, in a kept body, (fn, tuple type of the arguments, `TUPLE`).
    pub gcalls: Vec<(u32, u32, u32)>, pub gargs: Vec<u32>,
}
/// A finished body as codegen reads it. That of a generic fn is an exact copy in the shared arena, so that the buffers it was
/// built in stay with the body pass, already grown and mapped; its instances read it in place, with their own `ltres` and `params`.
#[derive(Clone, Copy)]
pub struct Ir<'a> {
    pub insts: &'a [Inst], pub extra: &'a [u32], pub locals: &'a [Local], pub labels: &'a [Lab], pub loops: &'a [LoopRange], pub bigs: &'a [i64], pub params: &'a [u32],
    pub ltres: &'a [u32], pub bigcross: &'a [(u32, u32)], pub gcalls: &'a [(u32, u32, u32)], pub gargs: &'a [u32],
    pub sret: u32, pub ncalls: u32, pub max_stack_args: u32, pub unsorted: bool,
    /// Kept bodies: how code depends on the types in `ltres`. For each its uses (`BYVAL`, `BYPTR`, `FIELDS`).
    /// `None` if it depends on more than that.
    pub shape: Option<&'a [u32]>,
}
const BYVAL: u32 = 1; const BYPTR: u32 = 2; const FIELDS: u32 = 4;
pub type Kept = Ir<'static>;
/// Copies a list to `*p`, which has room for it, and moves `*p` past it.
#[inline]
fn keep<T: Copy>(p: &mut *mut u64, v: &[T]) -> &'static [T] {
    const { assert!(std::mem::align_of::<T>() <= 8) };
    unsafe { let q = *p as *mut T; std::ptr::copy_nonoverlapping(v.as_ptr(), q, v.len()); *p = p.add(words(v)); std::slice::from_raw_parts(q, v.len()) }
}
#[inline]
fn words<T>(v: &[T]) -> usize { std::mem::size_of_val(v).div_ceil(8) }
/// Builds `ltres` and `shape` of a kept body.
struct Slots<'a> { g: &'a crate::glob::G, old: &'a [u32], new: Vec<u32>, shape: Vec<u32>, memo: [(u32, u32); 32] /* direct-mapped: type -> its entry */ }
impl Slots<'_> {
    /// `u`: is a value of the type used (`BYVAL`), or only its name (0)?
    #[inline(always)]
    fn slot(&mut self, t: &mut u32, u: u32) {
        use crate::glob::{mods, BASE, LOCAL, NONE};
        if *t & LOCAL != 0 { if *t == NONE { return; } *t = self.res(*t); }
        // Unresolved is fine where it does not matter.
        if *t & LOCAL == 0 && !self.g.hasp(*t) { return; }
        let (b, m) = (*t & BASE, mods(*t));
        let (k, mut i) = self.memo[(b & 31) as usize];
        if k != b { i = self.find(b); }
        self.shape[i as usize] |= if u == BYVAL && m != 0 { BYPTR } else { u };
        *t = LOCAL | i | m << 24;
    }
    #[inline]
    fn res(&self, t: u32) -> u32 {
        use crate::glob::{mods, LOCAL};
        let r = self.old[(t & (LOCAL - 1)) as usize];
        if mods(t) == 0 { r } else { self.g.remod(r, mods(t)) }
    }
    #[inline(never)]
    fn find(&mut self, b: u32) -> u32 {
        let i = self.new.iter().position(|x| *x == b).unwrap_or_else(|| { self.new.push(b); self.shape.push(0); self.new.len() - 1 }) as u32;
        self.memo[(b & 31) as usize] = (b, i);
        i
    }
}
/// What an instance has of its own (see `Kept`); reused between instances.
#[derive(Default)]
pub struct Own { ltres: Vec<u32>, params: Vec<u32>, pub sig: Vec<u64> }
impl Body {
    /// Replaces inferred types by what they are, and moves every type that depends on generic parameters to a new `ltres`,
    /// one entry per distinct type without its outer pointers. So an instance substitutes only what it needs.
    fn slot_types(&mut self, g: &crate::glob::G) -> bool {
        use crate::glob::{mods, LOCAL};
        let old = std::mem::take(&mut self.ltres);
        let mut x = Slots { g, old: &old, new: std::mem::take(&mut self.slots), shape: std::mem::take(&mut self.shape), memo: [(0, 0); 32] };
        x.new.clear(); x.shape.clear();
        let mut plain = true;
        for i in &mut self.insts {
            x.slot(&mut i.ty, if i.op == op::FIELD { BYVAL | FIELDS } else { BYVAL });
            if matches!(i.op, op::CAST | op::ACONST | op::ACADDR) { plain &= i.op == op::CAST; x.slot(&mut i.b, if i.op == op::CAST { BYVAL } else { 0 }); }
            if i.op == op::CALLG { let e = i.b as usize; let n = (self.extra[e] & !GRET) as usize; for t in &mut self.extra[e + 2 + n..e + 2 + 2 * n] { x.slot(t, BYVAL); } }
        }
        // Codegen does not look at locals that are never used, unless they are parameters or the second half of a pair.
        let mut pair = false;
        for l in &mut self.locals { x.slot(&mut l.ty, if l.end | l.weight != 0 || pair { BYVAL } else { 0 }); pair = l.flags & PAIR != 0; }
        for c in &mut self.gcalls { let mut t = g.intern_tuple(&self.gargs[c.1 as usize..(c.1 + c.2) as usize]); x.slot(&mut t, 0); *c = (c.0, t, TUPLE); }
        plain &= x.new.iter().all(|t| t & LOCAL == 0);
        for p in &self.params { if p & PARAMT != 0 { let t = self.locals[(p & !PARAMT) as usize].ty; if t & LOCAL != 0 { x.shape[(t & (LOCAL - 1)) as usize] |= if mods(t) != 0 { BYPTR } else { BYVAL }; } } }
        (self.ltres, self.shape) = (x.new, x.shape);
        self.slots = old;
        plain
    }
    pub fn keep(&mut self, g: &crate::glob::G) -> *const Kept {
        let plain = self.slot_types(g);
        let head = std::mem::size_of::<Kept>() / 8;
        let n = head + words(&self.insts) + words(&self.extra) + words(&self.locals) + words(&self.labels) + words(&self.loops) + words(&self.bigs) + words(&self.params) + words(&self.ltres) + words(&self.bigcross) + words(&self.gcalls) + words(&self.shape);
        let k = g.arena.alloc(n);
        let mut q = unsafe { k.add(head) };
        let p = &mut q;
        let r = Kept { insts: keep(p, &self.insts), extra: keep(p, &self.extra), locals: keep(p, &self.locals), labels: keep(p, &self.labels), loops: keep(p, &self.loops), bigs: keep(p, &self.bigs), params: keep(p, &self.params),
            ltres: keep(p, &self.ltres), bigcross: keep(p, &self.bigcross), gcalls: keep(p, &self.gcalls), gargs: &[], sret: self.sret, ncalls: self.ncalls, max_stack_args: self.max_stack_args, unsorted: self.unsorted, shape: plain.then_some(keep(p, &self.shape)) };
        unsafe { (k as *mut Kept).write(r); }
        k as *const Kept
    }
    pub fn clear(&mut self) {
        self.insts.clear(); self.extra.clear(); self.locals.clear(); self.labels.clear(); self.loops.clear(); self.bigs.clear(); self.params.clear(); self.bigcross.clear(); self.gcalls.clear(); self.gargs.clear();
        self.sret = NOREF; self.ncalls = 0; self.unsorted = false; self.max_stack_args = 0;
        self.labels.push(Lab { refs: 0, alias: 0 }); self.loops.push(LoopRange { start: 0, end: 0, calls: 0 });
    }
    pub fn ir(&self) -> Ir<'_> {
        Ir { insts: &self.insts, extra: &self.extra, locals: &self.locals, labels: &self.labels, loops: &self.loops, bigs: &self.bigs, params: &self.params, ltres: &self.ltres, bigcross: &self.bigcross, gcalls: &self.gcalls, gargs: &self.gargs,
            sret: self.sret, ncalls: self.ncalls, max_stack_args: self.max_stack_args, unsorted: self.unsorted, shape: None }
    }
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> { cval(&self.bigs, r) }
}
#[inline]
fn cval(bigs: &[i64], r: Ref) -> Option<i64> { match rk(r) { IMM => Some(((r << 3) as i32 >> 3) as i64), BIG => Some(bigs[ri(r)]), _ => None } }
impl<'a> Ir<'a> {
    #[inline]
    pub fn cval(&self, r: Ref) -> Option<i64> { cval(self.bigs, r) }
    /// The instance of this generic body for the tuple `targs`, after `Own::types`. All types that depend on parameters sit in
    /// `ltres` (see `keep`), so nothing else needs a look: codegen resolves them as it does inferred types.
    pub fn instance(&self, g: &crate::glob::G, own: &'a mut Own) -> Ir<'a> {
        use crate::glob::{mods, res};
        own.params.clear();
        let b = Ir { ltres: &own.ltres, ..*self };
        for &p in self.params {
            if p & PARAMT == 0 { own.params.push(p); continue; }
            let l = p & !PARAMT;
            let t = res(g, &b, b.locals[l as usize].ty);
            let y = g.layout(t);
            if mods(t) != 0 && g.is_fat(t) { own.params.extend([l | PM_LO << 30, l | PM_HI << 30]); } else if y.kind != 0 { own.params.push(l | PM_LO << 30); } else if !g.is_unit(t) { own.params.push(l | PM_PTR << 30); }
        }
        Ir { params: &own.params, ..b }
    }
}
impl Own {
    /// Substitutes the types that `k` needs for the instance with arguments `targs`.
    pub fn types(&mut self, g: &crate::glob::G, k: &Kept, targs: crate::glob::Ty) {
        use crate::glob::{Tk, LOCAL};
        let Tk::Tuple(a, n) = g.tys[targs as usize] else { unreachable!() };
        let args = g.tylist.slice(a as usize, n as usize);
        // Passing on all of one's own arguments is common: the other methods of an impl.
        let own_args = |t| g.canon(t) && matches!(g.tys[t as usize], Tk::Tuple(_, k) if k == n);
        self.ltres.clear();
        for &t in k.ltres { self.ltres.push(if t & LOCAL != 0 { t } else if own_args(t) { targs } else { g.subst(t, args) }); }
    }
    pub fn ltres(&self) -> &[u32] { &self.ltres }
    /// Puts into `sig` all that codegen can learn of the types in `ltres`: instances of `f` for which it is the same have the same code but for
    /// the targets of calls. Whatever codegen asks of a type must be in here. Returns a hash.
    pub fn shape(&mut self, g: &crate::glob::G, f: u32, shape: &[u32]) -> u64 {
        use crate::{glob::{mods, t, Tk}, util::mix};
        self.sig.clear();
        let mut h = f as u64;
        for (&ty, u) in self.ltres.iter().zip(shape) {
            let bare = mods(ty) == 0 && (ty == t::STR || matches!(g.tys[ty as usize], Tk::Slice(_)));
            let mut w = (u & BYPTR != 0 && bare) as u64;
            if u & BYVAL != 0 && !bare { let l = g.layout(ty); w |= 2 | (g.is_unit(ty) as u64) << 2 | (mods(ty) != 0 && g.is_fat(ty)) as u64 * 8 | (l.kind as u64) << 8 | (l.align as u64) << 16 | (l.size as u64) << 32; }
            h = mix(h ^ w, 0x9E37_79B9_7F4A_7C15);
            self.sig.push(w);
            if u & FIELDS != 0 { g.offsets(ty, |w| { h = mix(h ^ w, 0x9E37_79B9_7F4A_7C15); self.sig.push(w); }); }
        }
        h
    }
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

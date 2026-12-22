//! Global program tables: types, items, names. Written in serial phases (or under `lock`), then
//! read lock-free by the body workers.
use crate::{lex::*, mac::*, util::*};
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU32, AtomicU64, Ordering::*};
use std::sync::Mutex;

// ---------------------------------------------------------------- types
/// Type = 23-bit base index, bit 23 = body-local (inference) base, then two inline pointer levels
/// of 3 bits (innermost first). `&T`, `*mut T`, deref etc. never touch memory.
pub type Ty = u32;
pub const LOCAL: u32 = 1 << 23;
pub const BASE: u32 = (1 << 24) - 1;
pub const NONE: u32 = u32::MAX; // "no expectation"
pub const REF: u32 = 1;
pub const MUTREF: u32 = 2;
pub const CPTR: u32 = 3;
pub const MPTR: u32 = 4;
pub mod t {
    pub const UNIT: u32 = 0; pub const NEVER: u32 = 1; pub const BOOL: u32 = 2; pub const CHAR: u32 = 3;
    pub const I8: u32 = 4; pub const I32: u32 = 6; pub const ISIZE: u32 = 8;
    pub const U8: u32 = 9; pub const USIZE: u32 = 13; pub const STR: u32 = 14; pub const NPRIM: u32 = 15;
    /// `PARAM0 + i` is generic parameter `i` of the enclosing item (impl parameters come first).
    pub const PARAM0: u32 = NPRIM; pub const NPARAM: u32 = 64;
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
/// `App(adt, start, n)`: generic struct or enum applied to `tylist[start..start + n]`.
/// `Proj(item, args)`: associated type `item` of the trait reference `args`, see `Bound`. Those that depend on no parameter are
/// replaced by what they stand for once impls are known; the others are opaque in bodies, like parameters.
/// `FnDef(fn, args)`: the zero-sized type of fn item `fn` with type arguments `args` (a tuple). `FnPtr(t)`: `t` is the tuple (parameters.., result).
/// `Closure(c, args)`: closure `clos[c]`, with the arguments of the fn it is in.
pub enum Tk { Prim, Struct(u32), Enum(u32), Tuple(u32, u32), Array(Ty, u32), Slice(Ty), Ptr(Ty), Param(u32), App(u32, u32, u32), Proj(u32, Ty), FnDef(u32, Ty), FnPtr(Ty), Closure(u32, Ty) }
/// Scalar kind: log2(size) | signed << 2 | 8. Zero means "not a scalar".
#[derive(Clone, Copy)]
pub struct Layout { pub size: u32, pub align: u8, pub kind: u8 }
impl Layout {
    /// One word, so that no thread sees half of a layout that another one stores.
    pub const fn pack(self) -> u64 { self.size as u64 | (self.align as u64) << 32 | (self.kind as u64) << 40 }
    #[inline]
    pub const fn unpack(w: u64) -> Self { Layout { size: w as u32, align: (w >> 32) as u8, kind: (w >> 40) as u8 } }
}
pub const KPTR: u8 = 8 | 3;
const UNSET: Layout = Layout { size: u32::MAX, align: 0, kind: 0 };
const ACTIVE: Layout = Layout { size: u32::MAX, align: 1, kind: 0 };

#[inline]
pub fn mods(t: Ty) -> u32 { t >> 24 }
#[inline]
pub fn is_ptr(t: Ty) -> bool { mods(t) != 0 }
#[inline]
pub fn is_int(t: Ty) -> bool { t.wrapping_sub(t::I8) <= t::USIZE - t::I8 }
#[inline]
pub fn is_signed(t: Ty) -> bool { t.wrapping_sub(t::I8) <= t::ISIZE - t::I8 }

// ---------------------------------------------------------------- items
/// Definition reference: kind in the top 4 bits.
pub type Def = u32;
pub mod d {
    pub const NONE: u32 = 0; pub const MOD: u32 = 1; pub const TYPE: u32 = 2; pub const VARIANT: u32 = 3; pub const ALIAS: u32 = 4;
    pub const FN: u32 = 5; pub const CONST: u32 = 6; pub const CTOR: u32 = 7; pub const IMPORT: u32 = 8;
    /// Associated items of one name on one type, from impls for different arguments: head of a list in `G::cands`.
    pub const CANDS: u32 = 9;
    pub const TRAIT: u32 = 10;
    /// Associated type: of a trait, index in `G::atys`; as item of an impl, the token of its value.
    pub const ATYPE: u32 = 11;
    /// Index in `Macs::list`.
    pub const MACRO: u32 = 12;
}
pub fn mkdef(k: u32, i: u32) -> Def { k << 28 | i }
pub fn dk(x: Def) -> u32 { x >> 28 }
pub fn di(x: Def) -> usize { (x & 0xfff_ffff) as usize }

#[derive(Clone, Copy)]
pub struct Cand { pub def: Def, pub next: u32 /* + 1 */ }
#[derive(Clone, Copy, Default)]
pub struct Module { pub name: u32, pub parent: u32, pub globs: u32 /* head of glob list + 1 */ }
#[derive(Clone, Copy)]
pub struct Glob { pub target: Def, pub vis: u32, pub next: u32 }
#[derive(Clone, Copy)]
pub struct Field { pub name: u32, pub ty: Ty, pub off: u32 }
#[derive(Clone, Copy)]
pub struct Adt { pub name: u32, pub module: u32, pub tok: u32, pub ty: Ty, pub fields: u32, pub nfields: u32, pub kind: u8 /* 0 named 1 tuple 2 unit 3 enum */, pub tag: u8, pub derive: u8 /* bit per builtin trait: derived; from `HAND` on: implemented by hand */, pub variants: u32, pub nvariants: u32, pub gt: u32 /* token of `<`, or 0 */, pub np: u32, pub f0: u32, pub nf: u32 /* all fields of all variants */, pub wh: u32 /* token of `where`, or 0 */, pub b0: u32, pub nb: u32, pub drop: u32 /* its impl of `Drop` + 1, or 0 */ }
#[derive(Clone, Copy)]
pub struct Variant { pub name: u32, pub adt: u32, pub disc: i64, pub fields: u32, pub nfields: u32, pub kind: u8 }
#[derive(Clone, Copy)]
pub struct Func { pub name: u32, pub module: u32, pub self_ty: Ty, pub sig: u32, pub body: u32 /* 0 = extern */, pub params: u32, pub nparams: u32, pub ret: Ty, pub import: u32, pub igt: u32, pub gt: u32 /* generics of the impl and of the fn: token of `<`, or 0 */,
    pub tr: u32 /* fn of a trait: its id + 1; of a trait impl: IMPLF | impl; else 0 */, pub b0: u32, pub nb: u16 /* bounds: the impl's, then its own */, pub nig: u16, pub np: u16 /* parameters: of the impl, in total */, pub has_self: bool, pub sized: bool /* `where Self: Sized` */ }
pub const IMPLF: u32 = 1 << 31;
/// `Bound::tr` of `Trait<Item = Type>`: BIND | item, with `args` the tuple (trait reference, type).
pub const BIND: u32 = 1 << 30;
/// Traits known to the compiler, and `Clone::clone`. Whether a type has them follows from its structure.
pub const COPY: u32 = 0; pub const CLONE: u32 = 1; pub const FCLONE: u32 = 0; pub const HAND: u32 = 2;
/// `FnOnce<Args>`, `FnMut<Args>` and `Fn<Args>`, with `FnOnce::Output`; the number of such traits.
pub const FNONCE: u32 = 2; pub const FNMUT: u32 = 3; pub const FN: u32 = 4; pub const DROP: u32 = 5; pub const NBT: u32 = 6; pub const OUTPUT: u32 = 0;
/// Calls of values, see `Fx::call_val`: the first argument is the address of the callee (`FCALL`), or a fn pointer (`FPTR`), and
/// the only type argument its type. Number of fns that are not in the source.
pub const FCALL: u32 = 1; pub const FPTR: u32 = 2;
/// `Drop::drop`. As an instance, for a type instead of arguments: what drops a value of that type.
pub const FDROP: u32 = 3; pub const NBF: u32 = 4;
/// In `Instance::f`: a closure. In `Reloc::target`: a generic instance.
pub const CLOF: u32 = 1 << 31; pub const RINST: u32 = 1 << 29;
impl Func {
    /// The trait that declares this fn.
    #[inline]
    pub fn of_trait(&self) -> Option<u32> { if self.tr != 0 && self.tr & IMPLF == 0 { Some(self.tr - 1) } else { None } }
}
/// A trait's parameter 0 is `Self`. Its fns, consts and types are consecutive in their tables. Bounds: `ns` supertraits, then others.
#[derive(Clone, Copy)]
pub struct Trait { pub name: u32, pub module: u32, pub gt: u32, pub tok: u32 /* after the parameters */, pub np: u32, pub f0: u32, pub nf: u32, pub c0: u32, pub nc: u32, pub t0: u32, pub nt: u32, pub b0: u32, pub ns: u32, pub nb: u32, pub state: u8 /* bounds: 0 unread, 1 being read, 2 known */, pub sized: bool /* `Self: Sized` is written */ }
/// Associated type of a trait, with the bounds on it.
#[derive(Clone, Copy)]
pub struct AType { pub name: u32, pub tr: u32, pub tok: u32 /* after the name */, pub b0: u32, pub nb: u32 }
/// `args: tr`. `args` is `Self`, or the tuple `(Self, parameters..)` if the trait has any.
#[derive(Clone, Copy, PartialEq)]
pub struct Bound { pub tr: u32, pub args: Ty }
/// Impl of a trait, over its own parameters. `items`: start in `G::iitems` of its definition of each fn, const and type (+ 1) of the trait, or 0.
#[derive(Clone, Copy)]
pub struct TImpl { pub tr: u32, pub args: Ty, pub np: u32, pub b0: u32, pub nb: u32, pub items: u32, pub next: u32, pub tok: u32 }
/// A trait item, listed by name.
#[derive(Clone, Copy)]
pub struct TItem { pub def: Def, pub tr: u32, pub next: u32 }
/// Memoised `G::select` for concrete types: impl + 1 and its arguments (a tuple).
#[derive(Clone, Copy)]
pub struct Sel { pub tr: u32, pub args: Ty, pub im: u32, pub iargs: Ty }
/// A closure expression. Types are in terms of the parameters of the fn it is in. `caps`: `ncaps` types in `tylist`.
/// `params` is a tuple. `kind`: 1 `FnOnce` only, 2 `FnMut` too, 3 `Fn` too. Complete once that fn has been checked.
#[derive(Clone, Copy)]
pub struct Clo { pub tok: u32, pub caps: u32, pub ncaps: u32, pub kind: u8, pub params: Ty, pub ret: Ty, pub kept: *const crate::ir::Kept }
/// A monomorphic instance of a generic fn; `args` is a tuple type.
#[derive(Clone, Copy)]
pub struct Instance { pub f: u32, pub args: Ty, pub depth: u32 }
#[derive(Clone, Copy)]
pub struct Konst { pub name: u32, pub module: u32, pub self_ty: Ty, pub tok: u32 /* at `:` */, pub ty: Ty, pub state: u8, pub kind: u8 /* 0 const, 1 static, 2 static mut */, pub val: i64, pub obj: u32, pub scalar: bool,
    pub igt: u32, pub tr: u32, pub np: u32, pub b0: u32, pub nb: u32 /* as in `Func`; with parameters, only instances have a value */ }
/// Value of a const with parameters for the arguments `args` (a tuple); `obj` 0 = none yet.
#[derive(Clone, Copy)]
pub struct KInst { pub c: u32, pub args: Ty, pub scalar: bool, pub val: i64, pub obj: u32 }
#[derive(Clone, Copy)]
pub struct Alias { pub module: u32, pub tok: u32, pub ty: Ty, pub state: u8, pub self_ty: Ty }
/// Import directive: path tokens at `tok`, prefix already resolved lazily.
#[derive(Clone)]
pub struct Import { pub module: u32, pub path: Vec<(u32, u32)> /* (token payload sym, tok index) */, pub name: u32, pub vis: u32, pub glob: bool, pub type_only: bool, pub done: bool }
pub struct Impl { pub module: u32, pub gt: u32, pub ty_tok: u32, pub for_tok: u32 /* of a trait: token of `for`, else 0 */, pub items: Vec<(u32, Def)> }

/// Static data object (string, static, promoted constant).
pub struct Obj { pub bytes: Vec<u8>, pub relocs: Vec<(u32, u32, u32)> /* off, target obj, addend */, pub align: u32, pub cst: bool /* value of a `const` */ }

#[derive(Clone, Copy)]
pub struct NameSlot { pub key: u64, pub ty: Def, pub val: Def, pub tvis: u32, pub vvis: u32 }

pub struct G {
    pub src: &'static [u8],
    pub toks: *const u32,
    pub syms: Syms,
    pub path: String,
    pub chunks: Vec<(usize, usize, usize)>, // (byte start, byte end, token count); token base == byte start
    pub tys: VArr<Tk>,
    pub lay: VArr<u64>, // `Layout::pack`; computed on demand by any worker: only `publish` and `read`
    pub tylist: VArr<Ty>,
    pub tymap: Ids<16>,
    /// Per type: bit 0 if a generic parameter occurs in it, bit 1: see `canon`. Once bit 2 is set, 3 and 4 say if it is `Copy`, `Clone`. Bit 5: contains a `Proj`. Bit 6: contains a closure.
    pub gp: VArr<u8>,
    /// Per `App` type with a layout: start of its field offsets in `offs`.
    pub appoff: VArr<u32>,
    pub offs: VArr<u32>,
    pub insts: VArr<Instance>,
    pub instmap: Ids<16>,
    pub cands: VArr<Cand>,
    pub traits: VArr<Trait>,
    pub bounds: VArr<Bound>,
    pub timpls: VArr<TImpl>,
    pub iitems: VArr<Def>,
    /// Per symbol: list of the trait items with that name in `titems` (index + 1).
    pub tsym: VArr<u32>,
    pub titems: VArr<TItem>,
    pub atys: VArr<AType>,
    /// Impls: 0 still being read, 1 headers and bounds known, 2 associated types too.
    pub ready: Phase<u8>,
    /// Is there any impl of `Drop`? If not, no table or list about drops is ever touched.
    pub dr: Phase<bool>,
    /// Is `Copy` or `Clone` implemented other than by both or the latter being derived? If not, `clone` always copies the bits.
    pub hc: Phase<bool>,
    /// Per type: `nd` + 1, or 0 if not known yet. One atomic byte; workers that race write the same.
    pub nds: VArr<u8>,
    /// Per type, memoised (`publish`): `drop_target` + 1.
    pub dtarget: VArr<u64>,
    /// Do any structs or enums have bounds?
    pub adtb: Phase<bool>,
    pub kinsts: VArr<KInst>,
    pub kmap: Ids,
    pub klock: Mutex<()>,
    pub kbodies: VArr<*const crate::ir::Kept>,
    pub sels: VArr<Sel>,
    pub selmap: Ids,
    /// IR of generic fns, indexed by fn.
    pub gbodies: VArr<*const crate::ir::Kept>,
    pub arena: VArr<u64>,
    pub clos: VArr<Clo>,
    /// Objects that stand for the code of a fn: (object, `Reloc::target`).
    pub fnobjs: Mutex<Vec<(u32, u32)>>,
    pub modules: VArr<Module>,
    pub globs: VArr<Glob>,
    pub fields: VArr<Field>,
    pub adts: VArr<Adt>,
    pub variants: VArr<Variant>,
    pub fns: VArr<Func>,
    pub consts: VArr<Konst>,
    pub aliases: VArr<Alias>,
    pub imports: Phase<Vec<Import>>,
    pub impls: Phase<Vec<Impl>>,
    pub names: Phase<Names>,
    /// Per symbol: 1 = names a const/unit struct/unit variant (or any import) somewhere, so patterns must look it up.
    pub patsym: VArr<u8>,
    pub objs: VArr<*const Obj>,
    pub objlock: Mutex<()>,
    pub strs: Mutex<HashMap<(u32, bool), u32, Bh>>,
    pub nimports: AtomicU32,
    pub main: Phase<u32>,
    pub nstr0: Phase<u32>, // range of objects created by const/static evaluation
    pub nstr1: Phase<u32>,
    /// Number of symbols in the source.
    pub nsym: usize,
    /// Macros: tokens from position `x0` on are expansions, each with a `side` word. See `mac`.
    pub x0: u32,
    pub side: *mut u32,
    pub mac: Box<Shared>,
}
unsafe impl Sync for G {}
unsafe impl Send for G {}

#[derive(Default, Clone, Copy)]
pub struct Bh;
pub struct Hh(u64);
impl std::hash::BuildHasher for Bh { type Hasher = Hh; fn build_hasher(&self) -> Hh { Hh(0x243f_6a88_85a3_08d3) } }
impl std::hash::Hasher for Hh {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, b: &[u8]) { for c in b { self.write_u64(*c as u64) } }
    fn write_u8(&mut self, v: u8) { self.write_u64(v as u64) }
    fn write_u32(&mut self, v: u32) { self.write_u64(v as u64) }
    fn write_u64(&mut self, v: u64) { self.0 = mix(self.0 ^ v, 0x9E37_79B9_7F4A_7C15) }
    fn write_usize(&mut self, v: usize) { self.write_u64(v as u64) }
    fn write_isize(&mut self, v: isize) { self.write_u64(v as u64) }
}

/// Hash set of ids whose keys are stored elsewhere. Lookups take no lock: slots are published once and a table that
/// has been outgrown stays readable, so at worst a reader misses a new entry and looks again under the lock.
/// `P` > 1 (a power of two) splits it by hash, for sets that many threads add to; `new` may then run in several threads at once.
pub struct Ids<const P: usize = 1> { tab: [AtomicPtr<AtomicU64>; P], n: [Alone<Spin<usize>>; P] } // word 0 of a table: mask; then hash (upper half) | id + 1
impl<const P: usize> Default for Ids<P> {
    fn default() -> Self { let (c, p) = ((1 << 12) / P, reserve(((1 << 12) + P) * 8) as *mut AtomicU64); Ids { tab: std::array::from_fn(|i| AtomicPtr::new(Self::table(unsafe { p.add(i * (c + 1)) }, c))), n: std::array::from_fn(|_| Default::default()) } }
}
impl<const P: usize> Ids<P> {
    fn table(p: *mut AtomicU64, cap: usize) -> *mut AtomicU64 { unsafe { (*p).store(cap as u64 - 1, Relaxed); } p }
    #[inline]
    fn part(h: u64) -> usize { if P == 1 { 0 } else { (h >> (64 - P.trailing_zeros())) as usize } }
    #[inline]
    pub fn find(&self, h: u64, eq: impl Fn(u32) -> bool) -> Option<u32> {
        let t = self.tab[Self::part(h)].load(Acquire);
        unsafe {
            let m = (*t).load(Relaxed) as usize;
            let mut i = (h >> 32) as usize;
            loop { let e = (*t.add(1 + (i & m))).load(Acquire); if e == 0 { return None; } if e >> 32 == h >> 32 && eq(e as u32 - 1) { return Some(e as u32 - 1); } i += 1; }
        }
    }
    /// The id of the key with hash `h`; `new` creates it, one caller at a time in each part.
    #[inline]
    pub fn get(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 { if let Some(i) = self.find(h, &eq) { i } else { self.add(h, eq, new) } }
    #[inline(never)]
    fn add(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 {
        let tab = &self.tab[Self::part(h)];
        let mut n = self.n[Self::part(h)].0.lock();
        if let Some(i) = self.find(h, eq) { return i; }
        let id = new();
        let put = |t: *mut AtomicU64, e: u64| unsafe { let m = (*t).load(Relaxed) as usize; let mut i = (e >> 32) as usize; while (*t.add(1 + (i & m))).load(Relaxed) != 0 { i += 1; } (*t.add(1 + (i & m))).store(e, Release); };
        let mut t = tab.load(Relaxed);
        *n += 1;
        unsafe {
            let m = (*t).load(Relaxed) as usize;
            if *n * 2 > m { let u = Self::table(reserve((m + 1) * 32 + 8) as *mut AtomicU64, (m + 1) * 4); for i in 0..=m { let e = (*t.add(1 + i)).load(Relaxed); if e != 0 { put(u, e); } } tab.store(u, Release); t = u; }
        }
        put(t, h >> 32 << 32 | (id + 1) as u64);
        id
    }
}

/// Open-addressed (owner, symbol) -> definitions table. Owners are modules or, with `TYOWN`, types.
pub struct Names { slots: Vec<NameSlot>, mask: usize, n: usize }
pub const TYOWN: u32 = 1 << 31;
/// Owner of a trait's items and, under `HEAD | G::head`, of its impls (index + 1).
pub const TROWN: u32 = 1 << 30;
pub const HEAD: u32 = 1 << 28;
/// `SCOPE | trait` is defined in the modules where the trait is in scope.
pub const SCOPE: u32 = 1 << 29;
/// `G::head` of a type parameter: impls for every type.
pub const ANY: u32 = 1 << 25 | 8;
const NIL: NameSlot = NameSlot { key: 0, ty: 0, val: 0, tvis: 0, vvis: 0 };
impl Names {
    pub fn new(cap: usize) -> Self { let c = (cap * 2).next_power_of_two().max(1024); Names { slots: vec![NIL; c], mask: c - 1, n: 0 } }
    #[inline]
    fn find(&self, owner: u32, sym: u32) -> usize {
        let key = (owner as u64) << 32 | (sym as u64 + 1);
        let mut i = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize ^ sym as usize;
        loop { let e = unsafe { self.slots.get_unchecked(i & self.mask) }; if e.key == key || e.key == 0 { return i & self.mask; } i += 1; }
    }
    #[inline]
    pub fn get(&self, owner: u32, sym: u32) -> &NameSlot { &self.slots[self.find(owner, sym)] }
    pub fn slot(&mut self, owner: u32, sym: u32) -> &mut NameSlot {
        if self.n * 3 > self.mask * 2 {
            let old = std::mem::replace(&mut self.slots, vec![NIL; (self.mask + 1) * 2]);
            self.mask = self.slots.len() - 1;
            for e in old { if e.key != 0 { let i = self.find((e.key >> 32) as u32, e.key as u32 - 1); self.slots[i] = e; } }
        }
        let i = self.find(owner, sym);
        if self.slots[i].key == 0 { self.n += 1; self.slots[i].key = (owner as u64) << 32 | (sym as u64 + 1); }
        &mut self.slots[i]
    }
}

pub struct CompileError { pub tok: u32, pub msg: String }
#[cold]
pub fn fail(tok: u32, msg: impl Into<String>) -> ! {
    std::panic::resume_unwind(Box::new(CompileError { tok, msg: msg.into() }))
}

impl G {
    #[inline]
    pub fn tok(&self, i: u32) -> u32 { unsafe { *self.toks.add(i as usize) } }
    pub fn name(&self, sym: u32) -> &str {
        if sym < s::NPRE { return PRE[sym as usize]; }
        let l = self.lit(sym);
        let e = l.iter().position(|c| !c.is_ascii_alphanumeric() && *c != b'_').unwrap();
        std::str::from_utf8(&l[..e]).unwrap()
    }

    // ---- types
    pub fn intern(&self, k: Tk) -> Ty {
        self.tymap.get(Bh.hash_one(k), |t| self.tys[t as usize] == k, || {
            let gp = match k { Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnDef(_, e) | Tk::FnPtr(e) => self.gp(e & BASE) & 97, Tk::Proj(_, e) => self.gp(e & BASE) & 65 | 32, Tk::Closure(_, e) => self.gp(e & BASE) & 33 | 64, _ => 0 };
            self.new_ty(k, gp)
        })
    }
    /// Several threads may be here: elements of `tys`, `lay` and `gp` are claimed first and published by `tymap`.
    fn new_ty(&self, k: Tk, gp: u8) -> Ty {
        let t = self.tys.extend(&[k]);
        if t >= LOCAL - 1 { fail(0, "too many types"); }
        self.lay.publish(t as usize, match k { Tk::FnPtr(_) => Layout { size: 8, align: 8, kind: KPTR }.pack(), _ => UNSET.pack() });
        self.set_gp(t, gp);
        t
    }
    #[inline]
    fn gp(&self, t: Ty) -> u8 { unsafe { AtomicU8::from_ptr(self.gp.raw().add(t as usize)).load(Relaxed) } }
    fn set_gp(&self, t: Ty, b: u8) { unsafe { AtomicU8::from_ptr(self.gp.raw().add(t as usize)).store(b, Relaxed) } }
    /// Does a generic parameter occur in this (global) type?
    #[inline]
    pub fn hasp(&self, t: Ty) -> bool { self.gp(t & BASE) & 1 != 0 }
    /// Neither a parameter nor a closure occurs in it: the layout can be computed while bodies are checked.
    #[inline]
    pub fn plain(&self, t: Ty) -> bool { self.gp(t & BASE) & 65 == 0 }
    /// Does an associated type occur in this (global) type?
    #[inline]
    pub fn hasj(&self, t: Ty) -> bool { self.gp(t & BASE) & 32 != 0 }
    /// May `subst` change this (global) type?
    #[inline]
    pub fn hasv(&self, t: Ty) -> bool { self.gp(t & BASE) & 33 != 0 }
    /// Is this (global, pointer-free) type a tuple of, or a generic type applied to exactly the parameters `0..n`, as `Self` is in most impls?
    /// Substituting its arguments then changes nothing.
    #[inline]
    pub fn canon(&self, t: Ty) -> bool { self.gp(t) & 2 != 0 }
    pub fn intern_tuple(&self, l: &[Ty]) -> Ty { self.intern_list(NONE, l) }
    pub fn intern_app(&self, adt: u32, l: &[Ty]) -> Ty { self.intern_list(adt, l) }
    /// Tuple (`adt == NONE`) or applied generic type.
    fn intern_list(&self, adt: u32, l: &[Ty]) -> Ty {
        let mut h = mix(adt as u64 ^ 0x243f_6a88_85a3_08d3, 0x9E37_79B9_7F4A_7C15);
        for x in l { h = mix(h ^ *x as u64 ^ 0x5bd1, 0x9E37_79B9_7F4A_7C15); }
        self.tymap.get(h, |t| match self.tys[t as usize] { Tk::Tuple(a, n) if adt == NONE => same(self.tylist.slice(a as usize, n as usize), l), Tk::App(d, a, n) if d == adt => same(self.tylist.slice(a as usize, n as usize), l), _ => false }, || {
            let a = self.tylist.extend(l);
            let canon = !l.is_empty() && l.iter().enumerate().all(|(i, t)| *t == t::PARAM0 + i as u32);
            let gp = l.iter().fold(0, |a, t| a | self.gp(t & BASE) & 97) | (canon as u8) << 1;
            self.new_ty(if adt == NONE { Tk::Tuple(a, l.len() as u32) } else { Tk::App(adt, a, l.len() as u32) }, gp)
        })
    }
    /// Re-applies pointer levels to a base type.
    pub fn remod(&self, mut b: Ty, ms: u32) -> Ty { if ms & 7 != 0 { b = self.ptr_to(b, ms & 7); } if ms >> 3 != 0 { b = self.ptr_to(b, ms >> 3); } b }
    /// Replaces generic parameters by `args`, and associated types that are then known.
    pub fn subst(&self, t: Ty, args: &[Ty]) -> Ty {
        if !self.hasv(t) { return t; }
        let r = match self.tys[(t & BASE) as usize] {
            Tk::Param(i) => args[i as usize],
            Tk::Array(e, n) => self.intern(Tk::Array(self.subst(e, args), n)),
            Tk::Slice(e) => self.intern(Tk::Slice(self.subst(e, args))),
            Tk::Ptr(e) => self.intern(Tk::Ptr(self.subst(e, args))),
            Tk::FnDef(f, e) => self.intern(Tk::FnDef(f, self.subst(e, args))),
            Tk::FnPtr(e) => self.intern(Tk::FnPtr(self.subst(e, args))),
            Tk::Closure(c, e) => self.intern(Tk::Closure(c, self.subst(e, args))),
            Tk::Tuple(a, n) => self.intern_tuple(&Few::new(a, n, |i| self.subst(self.tylist[i as usize], args))),
            Tk::App(d, a, n) => self.intern_app(d, &Few::new(a, n, |i| self.subst(self.tylist[i as usize], args))),
            Tk::Proj(it, a) => { let a = self.subst(a, args); if self.hasp(a) || *self.ready == 0 { self.intern(Tk::Proj(it, a)) } else { self.proj(it, a) } }
            _ => t & BASE,
        };
        self.remod(r, mods(t))
    }
    /// The instance of generic fn `f` for the tuple type `args`.
    pub fn instance(&self, f: u32, args: Ty, depth: u32) -> u32 {
        self.instmap.get(mix((f as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15), |i| { let x = &self.insts[i as usize]; (x.f, x.args) == (f, args) }, || {
            if depth > 128 { fail(self.ftok(f), "reached the recursion limit while instantiating a generic function"); }
            let x = self.insts.alloc(1);
            // `depth` is left alone until the end: another worker may be waiting for it.
            let i = unsafe { (&raw mut (*x).f).write(f); (&raw mut (*x).args).write(args); x.offset_from(self.insts.raw()) };
            self.inst_depth(i as usize).store(depth + 1, Release);
            i as u32
        })
    }
    /// The depth of instance `i`, + 1: 0 until all of the instance is there. Only the list `insts` itself tells of it before.
    fn inst_depth(&self, i: usize) -> &AtomicU32 { unsafe { AtomicU32::from_ptr(&raw mut (*self.insts.raw().add(i)).depth) } }
    /// Instance `i < insts.len()`, which another thread may just be adding.
    pub fn inst_at(&self, i: usize) -> Instance {
        let d = loop { match self.inst_depth(i).load(Acquire) { 0 => std::hint::spin_loop(), d => break d - 1 } };
        Instance { depth: d, ..self.insts[i] }
    }
    /// Where fn or closure `f` of an instance is defined.
    pub fn ftok(&self, f: u32) -> u32 { if f & CLOF != 0 { self.clos[(f & !CLOF) as usize].tok } else { self.fns[f as usize].sig } }
    pub fn tuple_of(&self, t: Ty) -> &[Ty] { let Tk::Tuple(a, n) = self.tys[t as usize] else { unreachable!() }; self.tylist.slice(a as usize, n as usize) }
    /// How a value of concrete type `t` can be called: (kind as in `Clo`, parameters, result).
    pub fn callable(&self, t: Ty) -> Option<(u8, Ty, Ty)> {
        if mods(t) != 0 {
            let (k, i) = self.deref(t);
            let (c, p, r) = self.callable(i)?;
            return match k { REF if c == 3 => Some((3, p, r)), MUTREF if c >= 2 => Some((2, p, r)), _ => None };
        }
        match self.tys[t as usize] {
            Tk::FnPtr(l) => { let (r, p) = self.tuple_of(l).split_last().unwrap(); Some((3, self.intern_tuple(p), *r)) }
            Tk::FnDef(f, a) => { let f = &self.fns[f as usize]; let a = self.tuple_of(a); let l: Vec<Ty> = self.tylist.slice(f.params as usize, f.nparams as usize).iter().map(|t| self.subst(*t, a)).collect(); Some((3, self.intern_tuple(&l), self.subst(f.ret, a))) }
            Tk::Closure(c, a) => { let c = &self.clos[c as usize]; let a = self.tuple_of(a); Some((c.kind, self.subst(c.params, a), self.subst(c.ret, a))) }
            _ => None,
        }
    }
    /// The code of a fn item or closure type without captures: `Reloc::target`.
    pub fn code_of(&self, t: Ty, depth: u32) -> u32 {
        match self.tys[t as usize] {
            Tk::FnDef(f, _) if self.fns[f as usize].np == 0 => f,
            Tk::FnDef(f, a) if self.fns[f as usize].of_trait().is_some() => match self.resolve(f, a, depth) { Ok(f) => f, Err(i) => RINST | i },
            Tk::FnDef(f, a) => RINST | self.instance(f, a, depth),
            Tk::Closure(c, a) => RINST | self.instance(CLOF | c, a, depth),
            _ => unreachable!(),
        }
    }
    /// The object that stands for the code `target`.
    pub fn fn_obj(&self, target: u32) -> u32 {
        let mut m = self.fnobjs.lock().unwrap();
        if let Some(x) = m.iter().find(|x| x.1 == target) { return x.0; }
        let o = self.obj(Obj { bytes: vec![], relocs: vec![], align: 8, cst: false });
        m.push((o, target));
        o
    }
    // ---- drop
    /// Does dropping a value of type `t` do anything? 0 no, 1 that depends on parameters, 2 yes. Closures in it must be finished.
    #[inline]
    pub fn nd(&self, t: Ty) -> u8 {
        if mods(t) != 0 || t < t::NPRIM { return 0; }
        match unsafe { AtomicU8::from_ptr(self.nds.raw().add(t as usize)).load(Relaxed) } { 0 => self.find_nd(t), x => x - 1 }
    }
    #[inline]
    pub fn needs_drop(&self, t: Ty) -> bool { self.nd(t) == 2 }
    #[inline(never)]
    fn find_nd(&self, t: Ty) -> u8 {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if DEPTH.get() > 200 { DEPTH.set(0); fail(self.adt(t).map_or(0, |a| a.tok), format!("recursive type `{}` has infinite size", self.tyname(t))); }
        DEPTH.set(DEPTH.get() + 1);
        let r = if !*self.dr { 0 } else { match self.tys[t as usize] {
            Tk::Param(_) | Tk::Proj(..) => 1,
            Tk::Array(e, n) => if n == 0 { 0 } else { self.nd(e) },
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].drop != 0 => 2,
            _ => self.drop_fields(t).iter().map(|x| self.nd(x.2)).max().unwrap_or(0),
        } };
        DEPTH.set(DEPTH.get() - 1);
        unsafe { AtomicU8::from_ptr(self.nds.raw().add(t as usize)).store(r + 1, Relaxed); }
        r
    }
    /// The fields of `t` that may need drop, in the order they are dropped: (variant or NONE, field as in `FIELD`, type).
    pub fn drop_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> { self.parts(t, |t| self.nd(t) != 0) }
    fn parts(&self, t: Ty, which: impl Fn(Ty) -> bool) -> Vec<(u32, u32, Ty)> {
        let (a, args): (u32, &[Ty]) = match self.tys[t as usize] {
            Tk::Tuple(a, n) => return self.tylist.slice(a as usize, n as usize).iter().enumerate().filter(|x| which(*x.1)).map(|(i, t)| (NONE, i as u32, *t)).collect(),
            Tk::Closure(c, a) => { let c = &self.clos[c as usize]; let a = self.tuple_of(a); return self.tylist.slice(c.caps as usize, c.ncaps as usize).iter().map(|t| self.subst(*t, a)).enumerate().filter(|x| which(x.1)).map(|(i, t)| (NONE, i as u32, t)).collect(); }
            Tk::Struct(a) | Tk::Enum(a) => (a, &[]),
            Tk::App(a, s, n) => (a, self.tylist.slice(s as usize, n as usize)),
            _ => return vec![],
        };
        let ad = &self.adts[a as usize];
        let mut l = vec![];
        let mut add = |v: u32, f: u32, n: u32| for i in f..f + n { let t = self.subst(self.fields[i as usize].ty, args); if which(t) { l.push((v, i, t)); } };
        if ad.kind != 3 { add(NONE, ad.fields, ad.nfields); } else { for v in ad.variants..ad.variants + ad.nvariants { let x = &self.variants[v as usize]; add(v, x.fields, x.nfields); } }
        l
    }
    /// Does `clone` just copy the bits of concrete type `t`?
    pub fn flat(&self, t: Ty) -> bool {
        if mods(t) != 0 || t < t::NPRIM { return true; }
        match self.tys[t as usize] {
            Tk::Array(e, n) => n == 0 || self.flat(e),
            Tk::Struct(a) | Tk::Enum(a) if self.adts[a as usize].derive & 3 == 3 => true, // as rustc's `derive` does it
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].derive >> CLONE & 1 == 0 => self.adts[a as usize].derive >> (HAND + CLONE) & 1 == 0,
            _ => self.clone_fields(t).is_empty(),
        }
    }
    /// The fields whose `clone` does more, as in `drop_fields`.
    pub fn clone_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> { self.parts(t, |t| !self.flat(t)) }
    /// The nominal type definition behind `t`, if any.
    pub fn adt(&self, t: Ty) -> Option<&Adt> { if mods(t) != 0 { return None; } match self.tys[t as usize] { Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(&self.adts[a as usize]), _ => None } }
    /// The code of the `drop` that type `t` itself implements: `Reloc::target`.
    pub fn own_drop(&self, a: &Adt, t: Ty, depth: u32) -> u32 {
        let f = di(self.iitems[self.timpls[a.drop as usize - 1].items as usize]) as u32;
        if self.fns[f as usize].np == 0 { return f; }
        let Some(s) = self.select(DROP, t, 0) else { fail(a.tok, "`Drop` is not implemented for all types of this kind") };
        RINST | self.instance(f, s.iargs, depth)
    }
    /// What to call, and with what offset into the value, to drop a value of type `t`, which needs it: the one `drop` that is
    /// concerned if there is only one, else the drop glue of the type.
    pub fn drop_target(&self, t: Ty, depth: u32) -> (u32, u32) {
        let w = self.dtarget.read(t);
        if w != 0 { return ((w >> 32) as u32, w as u32 - 1); }
        let (mut u, mut off) = (t, 0);
        let r = loop {
            if let Tk::Array(e, n) = self.tys[u as usize] { if n == 1 { u = e; continue; } break NONE; }
            let l = self.drop_fields(u);
            if let Some(a) = self.adt(u).filter(|a| a.drop != 0) { break if l.is_empty() { self.own_drop(a, u, depth) } else { NONE }; }
            if l.len() != 1 || l[0].0 != NONE { break NONE; }
            off += self.field_off(u, l[0].1) as u32; u = l[0].2;
        };
        let r = if r == NONE { RINST | self.instance(FDROP, u, depth) } else { r };
        self.dtarget.publish(t as usize, (r as u64) << 32 | (off + 1) as u64);
        (r, off)
    }
    /// Does a closure occur in this (global) type?
    #[inline]
    pub fn hasc(&self, t: Ty) -> bool { self.gp(t & BASE) & 64 != 0 }
    // ---- traits
    /// Associated type `it` of concrete trait reference `args`, if there is an impl.
    pub fn try_proj(&self, it: u32, args: Ty) -> Option<Ty> {
        let p = self.intern(Tk::Proj(it, args));
        let r = self.appoff.read(p); // memoised here, + 1
        if r != 0 { return Some(r - 1); }
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let tr = self.atys[it as usize].tr;
        if DEPTH.get() > 128 { DEPTH.set(0); fail(0, format!("overflow evaluating the requirement `{}`", self.brname(tr, args))); }
        if it == OUTPUT { let (f, a) = self.pair(args); let (_, q, r) = self.callable(f)?; if q != a { return None; } self.appoff.publish(p as usize, r + 1); return Some(r); }
        let s = self.select(tr, args, 0)?;
        let v = self.iitems[(self.timpls[s.im as usize - 1].items + self.iitem(mkdef(d::ATYPE, it), tr)) as usize];
        if v == 0 { fail(self.timpls[s.im as usize - 1].tok, "unsupported: a constant used in an associated type depends on that type"); }
        DEPTH.set(DEPTH.get() + 1);
        let Tk::Tuple(a, n) = self.tys[s.iargs as usize] else { unreachable!() };
        let r = self.subst(v - 1, self.tylist.slice(a as usize, n as usize));
        DEPTH.set(DEPTH.get() - 1);
        self.appoff.publish(p as usize, r + 1);
        Some(r)
    }
    pub fn proj(&self, it: u32, args: Ty) -> Ty { self.try_proj(it, args).unwrap_or_else(|| fail(0, format!("the trait bound `{}` is not satisfied", self.brname(self.atys[it as usize].tr, args)))) }
    /// Position of a trait's fn, const or type among the items of an impl.
    pub fn iitem(&self, x: Def, tr: u32) -> u32 {
        let t = &self.traits[tr as usize];
        di(x) as u32 - match dk(x) { d::FN => t.f0, d::CONST => t.c0.wrapping_sub(t.nf), _ => t.t0.wrapping_sub(t.nf + t.nc) }
    }
    /// The two parts of the arguments of a `BIND`.
    pub fn pair(&self, t: Ty) -> (Ty, Ty) { let Tk::Tuple(a, _) = self.tys[t as usize] else { unreachable!() }; (self.tylist[a as usize], self.tylist[a as usize + 1]) }
    /// The type a bound is about.
    pub fn bself(&self, b: &Bound) -> Ty { if b.tr & BIND != 0 { let a = self.pair(b.args).0; self.trargs(self.atys[(b.tr & !BIND) as usize].tr, &a)[0] } else { self.trargs(b.tr, &b.args)[0] } }
    /// The next `where` before a body or `;`, or 0.
    pub fn find_where(&self, mut q: u32) -> u32 { loop { let t = self.tok(q); if t == kw(s::WHERE) { return q; } match t & 63 { k::LC | k::SEMI | k::EOF => return 0, k::LP | k::LB => q += t >> 6, _ => {} } q += 1; } }
    /// The outermost constructor of a type.
    pub fn head(&self, t: Ty) -> u32 {
        if mods(t) != 0 { return 1 << 25 | 2 + self.deref(t).0; }
        match self.tys[t as usize] { Tk::Param(_) => ANY, Tk::App(a, ..) => self.adts[a as usize].ty, Tk::Tuple(_, n) => 1 << 24 | n, Tk::Array(..) => 1 << 25, Tk::Slice(_) => 1 << 25 | 1, Tk::FnPtr(_) => 1 << 25 | 9, Tk::FnDef(..) | Tk::Closure(..) => 1 << 25 | 10, _ => t }
    }
    /// The arguments of trait reference `args`, `Self` first.
    pub fn trargs(&self, tr: u32, args: &Ty) -> &[Ty] {
        if self.traits[tr as usize].np == 1 { return unsafe { std::slice::from_raw_parts(args, 1) }; }
        let Tk::Tuple(a, n) = self.tys[*args as usize] else { unreachable!() };
        self.tylist.slice(a as usize, n as usize)
    }
    /// Does parameter `i` occur in `t`?
    pub fn occurs(&self, t: Ty, i: u32) -> bool {
        self.hasp(t) && match self.tys[(t & BASE) as usize] { Tk::Param(j) => i == j, Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e) => self.occurs(e, i), Tk::Proj(..) => false, Tk::Tuple(a, n) | Tk::App(_, a, n) => self.tylist.slice(a as usize, n as usize).iter().any(|e| self.occurs(*e, i)), _ => false }
    }
    /// Does a parameter for which `f` holds occur in `t`, also in associated types?
    fn mentions(&self, t: Ty, f: &dyn Fn(u32) -> bool) -> bool {
        self.hasp(t) && match self.tys[(t & BASE) as usize] { Tk::Param(j) => f(j), Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e) | Tk::Proj(_, e) => self.mentions(e, f), Tk::Tuple(a, n) | Tk::App(_, a, n) => self.tylist.slice(a as usize, n as usize).iter().any(|e| self.mentions(*e, f)), _ => false }
    }
    /// Is every parameter of an impl settled by its header `args`, or by what its bounds say about those that are?
    pub fn settled(&self, args: Ty, np: u32, l: &[Bound]) -> bool {
        let mut k: Vec<bool> = (0..np).map(|i| self.occurs(args, i)).collect();
        loop {
            let old = k.clone();
            for b in l { if b.tr & BIND != 0 { let (a, t) = self.pair(b.args); if !self.mentions(a, &|i| !k[i as usize]) { for i in 0..np { k[i as usize] |= self.occurs(t, i); } } } }
            if k == old { return !k.contains(&false); }
        }
    }
    /// Binds the parameters that only bounds settle, see `settled`; false if a bound does not hold.
    #[cold]
    fn bind_rest(&self, l: &[Bound], b: &mut [Ty]) -> bool {
        while b.contains(&NONE) {
            let n = b.iter().filter(|x| **x == NONE).count();
            for x in l { if x.tr & BIND != 0 { let (a, t) = self.pair(x.args); if !self.mentions(a, &|i| b[i as usize] == NONE) { let Some(r) = self.try_proj(x.tr & !BIND, self.subst(a, b)) else { return false }; if !self.mat(t, r, b) { return false; } } } }
            if n == b.iter().filter(|x| **x == NONE).count() { return false; }
        }
        true
    }
    /// Is concrete type `t` an instance of `p`? Binds the parameters of `p` in `b`.
    fn mat(&self, p: Ty, t: Ty, b: &mut [Ty]) -> bool {
        if !self.hasv(p) { return p == t; }
        if mods(p) != 0 { if mods(t) == 0 { return false; } let ((kp, ip), (kt, it)) = (self.deref(p), self.deref(t)); return kp == kt && self.mat(ip, it, b); }
        if let Tk::Param(i) = self.tys[p as usize] { let x = &mut b[i as usize]; if *x == NONE { *x = t; } return *x == t && !(mods(t) == 0 && (t == t::STR || matches!(self.tys[t as usize], Tk::Slice(_)))); }
        if let Tk::Proj(..) = self.tys[p as usize] { return true; } // compared when all parameters are bound
        if mods(t) != 0 { return false; }
        let mut list = |a: u32, c: u32, n: u32| (0..n).all(|i| self.mat(self.tylist[(a + i) as usize], self.tylist[(c + i) as usize], b));
        match (self.tys[p as usize], self.tys[t as usize]) {
            (Tk::Array(e, n), Tk::Array(f, m)) => n == m && self.mat(e, f, b),
            (Tk::Slice(e), Tk::Slice(f)) | (Tk::FnPtr(e), Tk::FnPtr(f)) => self.mat(e, f, b),
            (Tk::App(d, a, n), Tk::App(e, c, _)) => d == e && list(a, c, n),
            (Tk::Tuple(a, n), Tk::Tuple(c, m)) => n == m && list(a, c, n),
            _ => false,
        }
    }
    /// Does concrete type `t` have builtin trait `tr`?
    pub fn builtin(&self, tr: u32, t: Ty) -> bool {
        if mods(t) != 0 { return self.deref(t).0 != MUTREF; }
        let b = self.gp(t);
        if b & 4 != 0 { return b >> (3 + tr) & 1 != 0; }
        let list = |a: u32, n: u32| { let (mut c, mut l) = (true, true); for x in self.tylist.slice(a as usize, n as usize) { c &= self.builtin(COPY, *x); l &= self.builtin(CLONE, *x); } c as u8 | (l as u8) << 1 };
        let r = match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].derive >> HAND != 0 => (COPY..=CLONE).map(|i| (self.holds(i, t, 0) as u8) << i).sum(),
            Tk::Struct(a) | Tk::Enum(a) => self.adts[a as usize].derive,
            Tk::App(d, a, n) => self.adts[d as usize].derive & list(a, n),
            Tk::Tuple(a, n) => list(a, n),
            Tk::Closure(c, a) => { let c = &self.clos[c as usize]; let a = self.tuple_of(a); let l: Vec<Ty> = self.tylist.slice(c.caps as usize, c.ncaps as usize).iter().map(|t| self.subst(*t, a)).collect(); self.builtin(COPY, self.intern_tuple(&l)) as u8 | (self.builtin(CLONE, self.intern_tuple(&l)) as u8) << 1 }
            Tk::FnDef(..) | Tk::FnPtr(_) => 3,
            Tk::Array(e, _) => self.builtin(COPY, e) as u8 | (self.builtin(CLONE, e) as u8) << 1,
            _ => if t == t::STR || t >= t::NPRIM { 0 } else { 3 },
        };
        self.set_gp(t, b | 4 | r << 3); // racing workers write the same
        r >> tr & 1 != 0
    }
    /// Does an impl say if `t` has `Copy` or `Clone`?
    pub fn by_hand(&self, tr: u32, t: Ty) -> bool { self.adt(t).is_some_and(|a| a.derive >> (HAND + tr) & 1 != 0) }
    /// Does concrete type `t`, a struct or enum, have `tr` by `derive`?
    fn derived(&self, tr: u32, t: Ty) -> bool { self.adt(t).unwrap().derive >> tr & 1 != 0 && if let Tk::App(_, a, n) = self.tys[t as usize] { self.tylist.slice(a as usize, n as usize).iter().all(|x| self.builtin(tr, *x)) } else { true } }
    /// Does `args: tr` follow from `env`, also with parameters in the types? Says no when that takes inference.
    pub fn follows(&self, tr: u32, args: Ty, env: &[Bound], depth: u32) -> bool {
        if env.iter().any(|b| (b.tr, b.args) == (tr, args)) { return true; }
        if !self.hasp(args) { return self.holds(tr, args, depth); }
        if depth > 32 || tr & BIND != 0 || tr > CLONE && tr <= FN { return false; }
        if tr <= CLONE && !self.by_hand(tr, args) {
            let all = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize).iter().all(|x| self.follows(tr, *x, env, depth + 1));
            if mods(args) != 0 { return self.deref(args).0 != MUTREF; }
            return match self.tys[args as usize] {
                Tk::App(d, a, n) => self.adts[d as usize].derive >> tr & 1 != 0 && all(a, n),
                Tk::Tuple(a, n) => all(a, n),
                Tk::Array(e, _) => self.follows(tr, e, env, depth + 1),
                Tk::FnDef(..) | Tk::FnPtr(_) => true,
                _ => false,
            };
        }
        [self.head(self.trargs(tr, &args)[0]), ANY].into_iter().any(|h| {
            let mut c = self.names.get(TROWN | tr, HEAD | h).val;
            while c != 0 {
                let im = self.timpls[c as usize - 1];
                let mut b = vec![NONE; im.np as usize];
                if self.mat(im.args, args, &mut b) && !b.contains(&NONE) && self.bounds.slice(im.b0 as usize, im.nb as usize).iter().all(|x| self.follows(x.tr, self.subst(x.args, &b), env, depth + 1)) { return true; }
                c = im.next;
            }
            false
        })
    }
    /// Is `args: tr` true for concrete types?
    pub fn holds(&self, tr: u32, args: Ty, depth: u32) -> bool { if tr & BIND != 0 { let (a, t) = self.pair(args); self.try_proj(tr & !BIND, a) == Some(t) } else if tr <= CLONE && !self.by_hand(tr, args) { if self.adt(args).is_some_and(|a| a.derive >> HAND != 0) { self.derived(tr, args) } else { self.builtin(tr, args) } } else if tr > CLONE && tr <= FN { let (f, a) = self.pair(args); self.callable(f).is_some_and(|(k, p, _)| k as u32 > tr - FNONCE && p == a) } else { self.select(tr, args, depth).is_some() } }
    /// The impl that proves `args: tr` for concrete types, if any.
    pub fn select(&self, tr: u32, args: Ty, depth: u32) -> Option<Sel> {
        let h = mix((tr as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15);
        let eq = |i: u32| { let x = &self.sels[i as usize]; (x.tr, x.args) == (tr, args) };
        let i = self.selmap.find(h, eq).unwrap_or_else(|| { let s = self.find_impl(tr, args, depth); self.selmap.add(h, eq, || self.sels.push(s)) });
        let s = self.sels[i as usize];
        if s.im != 0 { Some(s) } else { None }
    }
    #[inline(never)]
    fn find_impl(&self, tr: u32, args: Ty, depth: u32) -> Sel {
        if depth > 128 { fail(0, format!("overflow evaluating the requirement `{}`", self.brname(tr, args))); }
        let h = self.head(self.trargs(tr, &args)[0]);
        let mut r = Sel { tr, args, im: 0, iargs: 0 };
        for h in [h, ANY] {
            let mut c = self.names.get(TROWN | tr, HEAD | h).val;
            while c != 0 {
                let im = self.timpls[c as usize - 1];
                let mut b = vec![NONE; im.np as usize];
                if self.mat(im.args, args, &mut b) && (!b.contains(&NONE) || self.bind_rest(self.bounds.slice(im.b0 as usize, im.nb as usize), &mut b)) && (!self.hasj(im.args) || self.subst(im.args, &b) == args) && self.bounds.slice(im.b0 as usize, im.nb as usize).iter().all(|x| self.holds(x.tr, self.subst(x.args, &b), depth + 1)) {
                    if r.im != 0 { fail(im.tok, format!("multiple impls satisfy `{}`", self.brname(tr, args))); }
                    (r.im, r.iargs) = (c, self.intern_tuple(&b));
                }
                c = im.next;
            }
        }
        r
    }
    pub fn brname(&self, tr: u32, args: Ty) -> String {
        if tr & BIND != 0 { let (a, t) = self.pair(args); return format!("{} == {}", self.tyname(self.intern(Tk::Proj(tr & !BIND, a))), self.tyname(t)); }
        let l = if args & LOCAL != 0 { &[] } else { self.trargs(tr, &args) };
        let n = self.name(self.traits[tr as usize].name);
        match l { [] => n.into(), [s] => format!("{}: {n}", self.tyname(*s)), [s, r @ ..] => format!("{}: {n}<{}>", self.tyname(*s), r.iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", ")) }
    }
    /// What a call of trait fn `f` with concrete arguments (a tuple type) calls: a plain fn, or Err(instance).
    /// Must what implements `tr` be `Sized`?
    pub fn self_sized(&self, tr: u32) -> bool { let t = &self.traits[tr as usize]; tr <= CLONE || t.sized || self.bounds.slice(t.b0 as usize, t.ns as usize).iter().any(|b| b.tr & BIND == 0 && self.self_sized(b.tr)) }
    /// Does type `t`, in a trait, hold `Self` by value, or is it `Self` if `top`?
    pub fn holds_self(&self, t: Ty, top: bool) -> bool {
        if t == NONE || t & LOCAL != 0 || !self.hasp(t) { return false; }
        if t & BASE == t::PARAM0 { return top && mods(t) == 0; }
        match self.tys[(t & BASE) as usize] { Tk::Array(e, _) | Tk::Slice(e) => self.holds_self(e, true), Tk::Ptr(e) => self.holds_self(e, false), Tk::App(_, a, n) | Tk::Tuple(a, n) => self.tylist.slice(a as usize, n as usize).iter().any(|t| self.holds_self(*t, true)), _ => false }
    }
    pub fn resolve(&self, f: u32, args: Ty, depth: u32) -> Result<u32, u32> {
        let Tk::Tuple(a, n) = self.tys[args as usize] else { unreachable!() };
        let l = self.tylist.slice(a as usize, n as usize);
        let tr = self.fns[f as usize].tr - 1;
        let t = self.traits[tr as usize];
        let (own, rest) = l.split_at(t.np as usize);
        let ta = if t.np == 1 { own[0] } else { self.intern_tuple(own) };
        if f == FCLONE && !self.by_hand(CLONE, ta) { return Err(self.instance(f, ta, depth)); }
        let Some(s) = self.select(tr, ta, 0) else { fail(0, format!("the trait bound `{}` is not satisfied", self.brname(tr, ta))) };
        let m = self.iitems[(self.timpls[s.im as usize - 1].items + f - t.f0) as usize];
        if m == 0 {
            if own[0] == t::STR || mods(own[0]) == 0 && matches!(self.tys[own[0] as usize], Tk::Slice(_)) { fail(0, "unsupported: provided method on an unsized type"); }
            return Err(self.instance(f, args, depth));
        }
        let Tk::Tuple(a, n) = self.tys[s.iargs as usize] else { unreachable!() };
        let k = n + rest.len() as u32;
        if k == 0 { return Ok(di(m) as u32); }
        let l = if rest.is_empty() { s.iargs } else { self.intern_tuple(&Few::new(0, k, |i| if i < n { self.tylist[(a + i) as usize] } else { rest[(i - n) as usize] })) };
        Err(self.instance(di(m) as u32, l, depth))
    }
    /// The definition, with its arguments, of const `c` applied to `args`.
    pub fn resolve_const(&self, c: u32, args: Ty) -> (u32, Ty) {
        let k = &self.consts[c as usize];
        if k.tr == 0 || k.tr & IMPLF != 0 { return (c, args); }
        let tr = k.tr - 1;
        let Tk::Tuple(a, _) = self.tys[args as usize] else { unreachable!() };
        let ta = if k.np == 1 { self.tylist[a as usize] } else { args };
        let Some(s) = self.select(tr, ta, 0) else { fail(0, format!("the trait bound `{}` is not satisfied", self.brname(tr, ta))) };
        let m = self.iitems[(self.timpls[s.im as usize - 1].items + self.iitem(mkdef(d::CONST, c), tr)) as usize];
        if m == 0 { (c, args) } else { (di(m) as u32, s.iargs) }
    }
    /// Pushes a pointer level.
    #[inline]
    pub fn ptr_to(&self, t: Ty, m: u32) -> Ty {
        let ms = mods(t);
        if ms >> 3 == 0 { return if ms == 0 { t | m << 24 } else { t | m << 27 }; }
        if t & LOCAL != 0 { fail(0, "pointer to inferred type nested too deeply"); }
        self.intern(Tk::Ptr(t)) | m << 24
    }
    /// Types passed in no register at all (must agree with the body pass).
    pub fn is_unit(&self, t: Ty) -> bool { t <= t::NEVER }
    /// Pops the outermost pointer level: (kind, pointee).
    #[inline]
    pub fn deref(&self, t: Ty) -> (u32, Ty) {
        let ms = mods(t);
        if ms >> 3 != 0 { return (ms >> 3, t & (BASE | 7 << 24)); }
        let b = t & BASE;
        if b & LOCAL == 0 { if let Tk::Ptr(i) = self.tys[b as usize] { return (ms, i); } }
        (ms, b)
    }
    #[inline]
    pub fn is_fat(&self, t: Ty) -> bool {
        // Exactly one pointer level over str or a slice.
        mods(t) != 0 && mods(t) >> 3 == 0 && { let b = t & BASE; b == t::STR || b & LOCAL == 0 && b >= t::NPRIM && matches!(self.tys[b as usize], Tk::Slice(_)) }
    }
    pub fn layout(&self, t: Ty) -> Layout {
        if is_ptr(t) { return if self.is_fat(t) { Layout { size: 16, align: 8, kind: 0 } } else { Layout { size: 8, align: 8, kind: KPTR } }; }
        let l = Layout::unpack(self.lay.read(t));
        if l.align > 1 || l.size != u32::MAX { return l; }
        self.compute_layout(t)
    }
    #[cold]
    fn compute_layout(&self, ty: Ty) -> Layout {
        let i = ty as usize;
        let l = match self.tys[i] {
            Tk::Tuple(a, n) => { let mut sz = 0u64; let mut al = 1; for j in 0..n { let f = self.layout(self.tylist[(a + j) as usize]); sz = up(sz, f.align) + f.size as u64; al = al.max(f.align); } self.lay_ok(up(sz, al), al) }
            Tk::FnDef(..) => Layout { size: 0, align: 1, kind: 0 },
            Tk::Closure(c, a) => {
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                let (mut sz, mut al) = (0, 1);
                // The most aligned captures first: no padding between them.
                let ls: Vec<Layout> = self.tylist.slice(c.caps as usize, c.ncaps as usize).iter().map(|t| self.layout(self.subst(*t, a))).collect();
                let mut of = vec![0u32; ls.len()];
                for q in [16, 8, 4, 2, 1] { for (o, l) in of.iter_mut().zip(&ls) { if l.align == q { *o = sz as u32; sz += l.size as u64; al = al.max(q); } } }
                self.appoff.publish(i, self.offs.extend(&of));
                self.lay_ok(up(sz, al), al)
            }
            Tk::Array(e, n) => { let f = self.layout(e); self.lay_ok(f.size as u64 * n as u64, f.align) }
            Tk::Struct(a) | Tk::Enum(a) => {
                let ad = self.adts[a as usize];
                if Layout::unpack(self.lay.read(ty)).align == 1 { fail(ad.tok, format!("recursive type `{}` has infinite size", self.name(ad.name))); }
                self.lay.publish(i, ACTIVE.pack());
                if ad.np != 0 { fail(ad.tok, format!("missing generic arguments for `{}`", self.name(ad.name))); }
                if ad.kind != 3 { let (sz, al) = self.lay_fields(ad.fields, ad.nfields, 0); self.lay_ok(up(sz, al), al) } else {
                    let vs = self.variants.slice(ad.variants as usize, ad.nvariants as usize);
                    let kind = self.enum_tag(a);
                    let lg = kind & 3;
                    if vs.iter().all(|v| v.nfields == 0) && ad.drop == 0 { Layout { size: 1 << lg, align: 1 << lg, kind } } else {
                        let (mut ms, mut ma) = (1u64 << lg, 1u8 << lg);
                        for v in vs { let (s, a) = self.lay_fields(v.fields, v.nfields, 1 << lg); ms = ms.max(s); ma = ma.max(a); }
                        self.lay_ok(up(ms, ma), ma)
                    }
                }
            }
            Tk::App(a, s, n) => {
                // Computed on demand by any worker; racing workers write equal values. There is no
                // ACTIVE marker (another thread's would look like recursion), only a depth limit.
                thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
                let ad = self.adts[a as usize];
                if DEPTH.get() > 200 { DEPTH.set(0); fail(ad.tok, format!("recursive type `{}` has infinite size", self.name(ad.name))); }
                DEPTH.set(DEPTH.get() + 1);
                let args = self.tylist.slice(s as usize, n as usize);
                let mut of = Vec::with_capacity(ad.nf as usize);
                let run = |of: &mut Vec<u32>, f: u32, n: u32, start: u64| { let (mut sz, mut al) = (start, 1u8); for j in f..f + n { let l = self.layout(self.subst(self.fields[j as usize].ty, args)); sz = up(sz, l.align); of.push(sz as u32); sz += l.size as u64; al = al.max(l.align); } (sz, al) };
                let r = if ad.kind != 3 { let (sz, al) = run(&mut of, ad.fields, ad.nfields, 0); self.lay_ok(up(sz, al), al) } else {
                    let lg = ad.tag & 3;
                    let (mut ms, mut ma) = (1u64 << lg, 1u8 << lg);
                    for v in self.variants.slice(ad.variants as usize, ad.nvariants as usize) { let (s, a) = run(&mut of, v.fields, v.nfields, 1 << lg); ms = ms.max(s); ma = ma.max(a); }
                    self.lay_ok(up(ms, ma), ma)
                };
                self.appoff.publish(i, self.offs.extend(&of));
                DEPTH.set(DEPTH.get() - 1);
                r
            }
            _ => fail(0, "type has no size"),
        };
        // `align > 1 || size != MAX` marks completion.
        self.lay.publish(i, l.pack());
        l
    }
    /// Chooses and records the tag type of an enum.
    pub fn enum_tag(&self, a: u32) -> u8 {
        let ad = self.adts[a as usize];
        let vs = self.variants.slice(ad.variants as usize, ad.nvariants as usize);
        let (lo, hi) = vs.iter().fold((0, 0), |(l, h), v| (v.disc.min(l), v.disc.max(h)));
        let lg = if lo >= -128 && hi <= 127 || lo >= 0 && hi <= 255 { 0 } else if lo >= -32768 && hi <= 32767 || lo >= 0 && hi <= 65535 { 1 } else if lo >= i32::MIN as i64 && hi <= i32::MAX as i64 || lo >= 0 && hi <= u32::MAX as i64 { 2 } else { 3 };
        let kind = 8 | lg | ((lo < 0) as u8) << 2;
        self.adts.at(a as usize).tag = kind;
        kind
    }
    /// Byte offset of a tuple element, or of a field (global index) of an applied generic type.
    pub fn field_off(&self, t: Ty, i: u32) -> u64 {
        match self.tys[t as usize] {
            Tk::Tuple(a, _) => { let mut o = 0; for j in 0..=i { let l = self.layout(self.tylist[(a + j) as usize]); o = up(o, l.align); if j < i { o += l.size as u64; } } o }
            Tk::App(a, ..) => { self.layout(t); self.offs[(self.appoff.read(t) + i - self.adts[a as usize].f0) as usize] as u64 }
            Tk::Closure(..) => { self.layout(t); self.offs[(self.appoff.read(t) + i) as usize] as u64 }
            Tk::Struct(_) | Tk::Enum(_) => { self.layout(t); self.fields[i as usize].off as u64 }
            _ => 0,
        }
    }
    fn lay_ok(&self, size: u64, align: u8) -> Layout { if size >= 1 << 31 { fail(0, "type too large"); } Layout { size: size as u32, align, kind: 0 } }
    fn lay_fields(&self, f: u32, n: u32, start: u64) -> (u64, u8) {
        let (mut sz, mut al) = (start, 1);
        for j in f..f + n { let l = self.layout(self.fields[j as usize].ty); sz = up(sz, l.align); self.fields.at(j as usize).off = sz as u32; sz += l.size as u64; al = al.max(l.align); }
        (sz, al)
    }
    pub fn tyname(&self, t: Ty) -> String {
        if t == NONE { return "?".into(); }
        if is_ptr(t) { let (k, i) = self.deref(t); return format!("{}{}", ["", "&", "&mut ", "*const ", "*mut "][k as usize], self.tyname(i)); }
        if t & LOCAL != 0 { return "_".into(); }
        match self.tys[t as usize] {
            Tk::Prim => ["()", "!", "bool", "char", "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64", "usize", "str"][t as usize].into(),
            Tk::Struct(a) | Tk::Enum(a) => self.name(self.adts[a as usize].name).into(),
            Tk::Tuple(a, n) => format!("({})", self.tylist.slice(a as usize, n as usize).iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", ")),
            Tk::Array(e, n) => format!("[{}; {n}]", self.tyname(e)), Tk::Slice(e) => format!("[{}]", self.tyname(e)), Tk::Ptr(i) => self.tyname(i), Tk::Param(i) => format!("T{i}"), Tk::Proj(it, a) => { let x = &self.atys[it as usize]; format!("<{} as {}>::{}", self.tyname(self.trargs(x.tr, &a)[0]), self.name(self.traits[x.tr as usize].name), self.name(x.name)) }
            Tk::FnPtr(l) => { let (r, p) = self.tuple_of(l).split_last().unwrap(); format!("fn({}){}", p.iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", "), if *r == t::UNIT { String::new() } else { format!(" -> {}", self.tyname(*r)) }) }
            Tk::FnDef(f, _) => format!("fn item {{{}}}", self.name(self.fns[f as usize].name)), Tk::Closure(..) => "{closure}".into(),
            Tk::App(d, a, n) => format!("{}<{}>", self.name(self.adts[d as usize].name), self.tylist.slice(a as usize, n as usize).iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", ")),
        }
    }

    /// Token after the `<...>` that starts at `q`.
    pub fn skip_angles(&self, mut q: u32) -> u32 {
        let mut d = 0;
        loop {
            let t = self.tok(q);
            match t & 63 { k::LT => d += 1, k::GT => d -= 1, k::SHR => d -= 2, k::SHL => d += 2, k::LP | k::LB | k::LC => q += t >> 6, k::EOF | k::SEMI | k::RC => fail(q, "expected `>`"), _ => {} }
            q += 1;
            if d <= 0 { return q; }
        }
    }
    /// Walks a generic parameter list at `<`, reporting type parameter names: (count, token after `>`).
    pub fn generics(&self, mut q: u32, mut f: impl FnMut(u32)) -> (u32, u32) {
        let end = self.skip_angles(q);
        let mut n = 0;
        let mut head = true;
        let mut d = 0;
        while q < end {
            let t = self.tok(q);
            match t & 63 { k::LT => d += 1, k::GT => d -= 1, k::SHR => d -= 2, k::SHL => d += 2, k::LP | k::LB => q += t >> 6, k::COMMA if d == 1 => { head = true; q += 1; continue; } k::IDENT if head => { f(t >> 6); n += 1; } _ => {} }
            if q + 1 < end && t != k::LT { head = false; }
            q += 1;
        }
        (n, end)
    }

    // ---- names
    pub fn is_visible(&self, vis: u32, mut from: u32) -> bool { while from != vis { if from == 0 { return false; } from = self.modules[from as usize].parent; } true }
    /// Looks `sym` up in module `m`. `ns` 0 = types, 1 = values. Explicit names, then globs.
    #[inline]
    pub fn lookup(&self, m: u32, sym: u32, ns: usize) -> Def {
        let e = self.names.get(m, sym);
        let r = if ns == 0 { e.ty } else { e.val };
        if r != 0 && dk(r) != d::IMPORT { return r; }
        if self.modules[m as usize].globs != 0 { return self.lookup_globs(m, sym, ns); }
        0
    }
    fn lookup_globs(&self, m: u32, sym: u32, ns: usize) -> Def {
        let mut seen = Few::new(m, 1, |m| m);
        let mut i = 0;
        let mut found = 0;
        // Breadth-first over the glob graph; every hop must be visible from the module that globs.
        while i < seen.len() {
            let cur = seen[i];
            i += 1;
            let mut gl = self.modules[cur as usize].globs;
            while gl != 0 {
                let gb = self.globs[gl as usize - 1];
                gl = gb.next;
                if cur != m && !self.is_visible(gb.vis, m) { continue; }
                let (own, tm) = if dk(gb.target) == d::MOD { (di(gb.target) as u32, di(gb.target) as u32) } else { (TYOWN | di(gb.target) as u32, NONE) };
                let e = self.names.get(own, sym);
                let (r, v) = if ns == 0 { (e.ty, e.tvis) } else { (e.val, e.vvis) };
                if r != 0 && dk(r) != d::IMPORT && (tm == NONE && dk(r) == d::VARIANT || tm != NONE && self.is_visible(v, m)) { if found == 0 { found = r; } }
                else if tm != NONE && !seen.contains(&tm) { seen.push(tm); }
            }
            if found != 0 { return found; }
        }
        0
    }
    /// Next path segment inside `d`.
    pub fn member(&self, x: Def, sym: u32, ns: usize) -> Def {
        match dk(x) { d::MOD => self.lookup(di(x) as u32, sym, ns), d::TYPE => self.names.get(TYOWN | di(x) as u32, sym).val, _ => 0 }
    }
    /// First segment of a path (type namespace), handling crate/self/super.
    pub fn first(&self, m: u32, sym: u32, ns: usize) -> Def {
        match sym {
            s::CRATE => mkdef(d::MOD, 0), s::SELF => mkdef(d::MOD, m), s::SUPER => mkdef(d::MOD, self.modules[m as usize].parent),
            _ => { let r = self.lookup(m, sym, ns); if r == 0 && ns == 0 { prim(sym) } else { r } }
        }
    }
    pub fn obj(&self, o: Obj) -> u32 { let _g = self.objlock.lock().unwrap(); self.objs.push(Box::into_raw(Box::new(o))) }
    pub fn str_obj(&self, sym: u32) -> (u32, u32) {
        let mut m = self.strs.lock().unwrap();
        let o = *m.entry((sym, true)).or_insert_with(|| { let b = str_bytes(self.lit(sym), 0); self.obj(Obj { bytes: b, relocs: vec![], align: 1, cst: false }) });
        (o, unsafe { (*self.objs[o as usize]).bytes.len() as u32 })
    }
}
pub fn prim(sym: u32) -> Def {
    match sym { s::BOOL => mkdef(d::TYPE, t::BOOL), s::TCHAR => mkdef(d::TYPE, t::CHAR), s::TSTR => mkdef(d::TYPE, t::STR), s::I8..=s::USIZE => mkdef(d::TYPE, sym - s::I8 + t::I8), s::COPY => mkdef(d::TRAIT, COPY), s::CLONE => mkdef(d::TRAIT, CLONE), s::FNONCE => mkdef(d::TRAIT, FNONCE), s::FNMUT => mkdef(d::TRAIT, FNMUT), s::TFN => mkdef(d::TRAIT, FN), s::TDROP => mkdef(d::TRAIT, DROP), _ => 0 }
}
#[inline]
pub fn up(x: u64, a: u8) -> u64 { (x + a as u64 - 1) & !(a as u64 - 1) }
impl std::ops::Index<std::ops::RangeFull> for VArr<u32> { type Output = VArr<u32>; fn index(&self, _: std::ops::RangeFull) -> &VArr<u32> { self } }

// ---------------------------------------------------------------- item collection
/// Walks item tokens, skipping bodies via bracket partners, and fills the global tables.
pub struct Collect<'g> { pub g: &'g G, pub p: u32, pub m: u32, /// Only if there are macros.
    pub x: Option<Box<X<'static>>>, pub late: Vec<Late> }
impl<'g> Collect<'g> {
    pub fn new(g: &'g G, p: u32, m: u32) -> Self { Collect { g, p, m, x: None, late: vec![] } }
    #[inline]
    fn t(&self) -> u32 { self.g.tok(self.p) }
    #[inline]
    fn eat(&mut self, t: u32) -> bool { let r = self.t() == t; self.p += r as u32; r }
    fn want(&mut self, t: u32, what: &str) { if !self.eat(t) { fail(self.p, format!("expected {what}")); } }
    fn ident(&mut self) -> u32 { let t = self.t(); if t & 63 != k::IDENT { fail(self.p, "expected identifier"); } self.p += 1; t >> 6 }
    /// Skips `! (..)`, or the type `!`.
    #[cold]
    fn skip_call(&mut self) { if self.g.tok(self.p - 1) & 63 == k::MACID { self.p += 1; self.skip_group(); } else { self.p += 1; } }
    fn skip_group(&mut self) { self.p += (self.t() >> 6) + 1; }
    /// Skips attributes; returns the traits derived, as in `Adt::derive`, and `USED` or `EXPORTED`.
    pub fn attrs(&mut self) -> u8 {
        let mut r = 0;
        while self.t() == k::HASH {
            self.p += 1; self.eat(k::BANG);
            if self.t() & 63 != k::LB { fail(self.p, "expected `[`"); }
            let end = self.p + (self.t() >> 6);
            match self.g.tok(self.p + 1) >> 6 {
                s::ALLOW..=s::DOC => {}
                s::MACRO_USE => r |= USED,
                s::MACRO_EXPORT => r |= EXPORTED,
                s::DERIVE => for q in self.p + 3..end - 1 { let t = self.g.tok(q); if t == tok(k::IDENT, s::CLONE) { r |= 1 << CLONE; } else if t == tok(k::IDENT, s::COPY) { r |= 1 << COPY; } else if t != k::COMMA { fail(q, "unsupported derive"); } }
                _ => fail(self.p + 1, "unsupported attribute"),
            }
            self.p = end + 1;
        }
        r
    }
    /// Returns the module within which the item is visible (0 = everywhere).
    fn vis(&mut self) -> u32 {
        if !self.eat(kw(s::PUB)) { return self.m; }
        if self.t() & 63 != k::LP { return 0; }
        // `pub (T)` in tuple structs is not a restriction.
        let a = self.g.tok(self.p + 1);
        let r = if a == kw(s::CRATE) { 0 } else if a == kw(s::SELF) { self.m } else if a == kw(s::SUPER) { self.g.modules[self.m as usize].parent }
            else if a == kw(s::IN) { let mut m = self.m; let mut q = self.p + 2; let mut x = 0; while self.g.tok(q) & 63 != k::RP { let t = self.g.tok(q); if t != k::PATH { x = if x == 0 { self.g.first(m, t >> 6, 0) } else if t == kw(s::SUPER) { mkdef(d::MOD, self.g.modules[di(x)].parent) } else { self.g.member(x, t >> 6, 0) }; m = di(x) as u32; } q += 1; } m }
            else { return 0 };
        self.skip_group();
        r
    }
    fn define(&mut self, owner: u32, sym: u32, ty: Def, val: Def, vis: u32) {
        let e = self.g.names.get_mut().slot(owner, sym);
        // An import may turn out to be one of a macro only.
        if (dk(e.ty) == d::IMPORT && ty != 0 || dk(e.val) == d::IMPORT && val != 0) && self.g.syms.macs.load(Relaxed) { if ty != 0 { e.ty = 0; } if val != 0 { e.val = 0; } }
        if ty != 0 { if e.ty != 0 { fail(self.p, format!("`{}` is defined multiple times", self.g.name(sym))); } e.ty = ty; e.tvis = vis; }
        if val != 0 { if e.val != 0 { fail(self.p, format!("`{}` is defined multiple times", self.g.name(sym))); } e.val = val; e.vvis = vis; }
    }
    fn mark(&self, sym: u32) { self.g.patsym.set(sym as usize, 1) }
    /// Skips `<...>` if present: (token of `<` or 0, number of type parameters).
    fn skip_generics(&mut self) -> (u32, u32) {
        if self.t() != k::LT { return (0, 0); }
        let n = self.g.generics(self.p, |_| {});
        let r = (if n.0 == 0 { 0 } else { self.p }, n.0);
        self.p = n.1;
        r
    }
    fn skip_where(&mut self) { if self.t() == kw(s::WHERE) { while !matches!(self.t() & 63, k::LC | k::SEMI) { if self.t() == k::EOF { fail(self.p, "expected `{`"); } if matches!(self.t() & 63, k::LP | k::LB) { self.p += self.t() >> 6; } self.p += 1; } } }
    pub fn items(&mut self, end: u32) { while self.p < end { let t = self.t(); if t & 63 == k::GAP { self.p += t >> 6; } else { self.item(); } } }
    fn skip_to_semi(&mut self) { loop { match self.t() & 63 { k::SEMI => break, k::LP | k::LB | k::LC => self.skip_group(), k::EOF => fail(self.p, "expected `;`"), _ => self.p += 1 } } self.p += 1; }
    pub fn item(&mut self) {
        let first = self.p;
        let flags = self.attrs();
        if flags & 3 == 1 << COPY { *self.g.hc.get_mut() = true; }
        let start = self.p;
        let vis = self.vis();
        let g = self.g;
        let mut t = self.t();
        if t == kw(s::UNSAFE) && matches!(g.tok(self.p + 1), x if x == kw(s::TRAIT) || x == kw(s::IMPL)) { self.p += 1; t = self.t(); }
        if t & 63 != k::KW { if self.p == start && self.at_mac() { return self.mac(flags, true, &mut |c, e| c.items(e)); } fail(self.p, "expected item"); }
        self.p += 1;
        match t >> 6 {
            s::MOD => {
                let n = self.ident();
                if self.t() & 63 != k::LC { fail(self.p, "expected `{`"); }
                let end = self.p + (self.t() >> 6);
                let id = g.modules.push(Module { name: n, parent: self.m, globs: 0 });
                self.define(self.m, n, mkdef(d::MOD, id), 0, vis);
                let old = std::mem::replace(&mut self.m, id);
                let scope = self.scope();
                self.p += 1; self.items(end); self.p = end + 1; self.m = old;
                if flags & USED == 0 { self.leave_scope(scope); }
            }
            s::USE => { self.use_tree(vec![], vis); self.want(k::SEMI, "`;`"); }
            s::UNSAFE | s::FN | s::EXTERN if t == kw(s::EXTERN) || self.t() == kw(s::EXTERN) => {
                self.eat(kw(s::EXTERN)); if self.t() & 63 != k::STR { fail(self.p, "expected ABI string"); } self.p += 1;
                if self.t() & 63 != k::LC { fail(self.p, "expected `{`"); }
                let end = self.p + (self.t() >> 6); self.p += 1;
                self.extern_items(end);
                self.p = end + 1;
            }
            s::UNSAFE | s::FN => { if t == kw(s::UNSAFE) { self.want(kw(s::FN), "`fn`"); } let (n, f) = self.func(0); if n == s::MAIN && self.m == 0 { *g.main.get_mut() = di(f) as u32; } self.define(self.m, n, 0, f, vis); }
            s::STRUCT | s::ENUM => {
                let tk = self.p; let name = self.ident(); let (gt, np) = self.skip_generics(); let wh = if gt != 0 { self.g.find_where(self.p) } else { 0 }; self.skip_where();
                let id = g.adts.len() as u32;
                let isen = t == kw(s::ENUM);
                let ty = g.new_ty(if isen { Tk::Enum(id) } else { Tk::Struct(id) }, 0);
                let mut a = Adt { name, module: self.m, tok: self.p, ty, fields: 0, nfields: 0, kind: 3, tag: 0, derive: flags & 3, variants: g.variants.len() as u32, nvariants: 0, gt, np, f0: 0, nf: 0, wh, b0: 0, nb: 0, drop: 0 };
                let td = mkdef(d::TYPE, ty);
                if isen {
                    if self.t() & 63 != k::LC { fail(self.p, "expected `{`"); }
                    let end = self.p + (self.t() >> 6); self.p += 1;
                    while self.p < end {
                        self.attrs(); let vn = self.ident();
                        let kind = match self.t() & 63 { k::LP => 1, k::LC => 0, _ => 2 };
                        let v = g.variants.push(Variant { name: vn, adt: id, disc: 0, fields: 0, nfields: 0, kind });
                        if kind == 2 { self.mark(vn); } else { self.skip_group(); }
                        self.define(TYOWN | ty, vn, 0, mkdef(d::VARIANT, v), 0);
                        while self.p < end && self.t() != k::COMMA { if matches!(self.t() & 63, k::LP | k::LB | k::LC) { self.skip_group() } else { self.p += 1 } }
                        self.p += 1; a.nvariants += 1;
                    }
                    self.p = end + 1;
                    self.define(self.m, name, td, 0, vis);
                } else {
                    a.kind = match self.t() & 63 { k::LC => 0, k::LP => 1, _ => 2 };
                    if a.kind != 2 { self.skip_group(); }
                    self.skip_where();
                    if a.kind != 0 { self.want(k::SEMI, "`;`"); }
                    if a.kind == 2 { self.mark(name); }
                    self.p = self.p.max(tk);
                    self.define(self.m, name, td, if a.kind == 0 { 0 } else { mkdef(d::CTOR, id) }, vis);
                }
                g.adts.push(a);
            }
            s::IMPL => {
                let (gt, _) = self.skip_generics();
                let ty_tok = self.p;
                let mut for_tok = 0;
                while self.t() & 63 != k::LC { if self.t() == k::EOF { fail(self.p, "expected `{`"); } if self.t() == kw(s::FOR) { for_tok = if for_tok == 0 { self.p } else { for_tok }; } if self.t() == k::BANG { self.skip_call(); } else { self.p += 1; } }
                let end = self.p + (self.t() >> 6);
                if self.waits() { self.p = end + 1; return self.wait(first); }
                self.p += 1;
                let mut items = vec![];
                self.impl_items(end, &mut items);
                self.p = end + 1;
                g.impls.get_mut().push(Impl { module: self.m, gt, ty_tok, for_tok, items });
            }
            s::TRAIT => {
                let name = self.ident(); let (gt, n) = self.skip_generics();
                let id = g.traits.len() as u32;
                let mut a = Trait { name, module: self.m, gt, tok: self.p, np: n + 1, f0: g.fns.len() as u32, nf: 0, c0: g.consts.len() as u32, nc: 0, t0: g.atys.len() as u32, nt: 0, b0: 0, ns: 0, nb: 0, state: 0, sized: false };
                while self.t() & 63 != k::LC { if self.t() == k::EOF { fail(self.p, "expected `{`"); } self.p += 1; }
                let end = self.p + (self.t() >> 6);
                if self.waits() { self.p = end + 1; return self.wait(first); }
                self.p += 1;
                self.trait_items(end, id, gt, n);
                self.p = end + 1;
                a.nf = g.fns.len() as u32 - a.f0; a.nc = g.consts.len() as u32 - a.c0; a.nt = g.atys.len() as u32 - a.t0;
                g.traits.push(a);
                self.define(self.m, name, mkdef(d::TRAIT, id), 0, vis);
                self.define(self.m, SCOPE | id, mkdef(d::TRAIT, id), 0, vis);
            }
            s::CONST => { let (n, c) = self.konst(0); if n != s::UNDERSCORE { self.mark(n); self.define(self.m, n, 0, c, vis); } }
            s::STATIC => { let m = self.eat(kw(s::MUT)); let (n, c) = self.konst(1 + m as u8); self.define(self.m, n, 0, c, vis); }
            s::TYPE => { let n = self.ident(); self.skip_generics(); self.want(k::EQ, "`=`"); let a = g.aliases.push(Alias { module: self.m, tok: self.p, ty: 0, state: 0, self_ty: NONE }); self.define(self.m, n, mkdef(d::ALIAS, a), 0, vis); self.skip_to_semi(); }
            _ => { self.p = start; if self.at_mac() { return self.mac(flags, true, &mut |c, e| c.items(e)); } fail(start, "expected item") }
        }
    }
    fn extern_items(&mut self, end: u32) {
        while self.p < end {
            let flags = self.attrs();
            if self.t() & 63 != k::KW && self.at_mac() { self.mac(flags, false, &mut |c, e| c.extern_items(e)); continue; }
            let vis = self.vis(); self.want(kw(s::FN), "`fn`"); let (n, f) = self.func(1); self.define(self.m, n, 0, f, vis);
        }
    }
    fn impl_items(&mut self, end: u32, items: &mut Vec<(u32, Def)>) {
        while self.p < end {
            let flags = self.attrs(); self.vis();
            if self.eat(kw(s::FN)) { items.push(self.func(0)); continue; }
            if self.eat(kw(s::TYPE)) { let n = self.ident(); self.want(k::EQ, "`=`"); items.push((n, mkdef(d::ATYPE, self.p))); self.skip_to_semi(); continue; }
            if self.eat(kw(s::CONST)) { items.push(self.konst(0)); continue; }
            if self.t() != kw(s::UNSAFE) && self.at_mac() { self.mac(flags, false, &mut |c, e| c.impl_items(e, items)); continue; }
            self.eat(kw(s::UNSAFE)); self.want(kw(s::FN), "`fn`"); items.push(self.func(0));
        }
    }
    /// The items of trait `id`, which has `n` parameters at `gt`.
    fn trait_items(&mut self, end: u32, id: u32, gt: u32, n: u32) {
        let g = self.g;
        while self.p < end {
            let flags = self.attrs();
            let (nm, x);
            if self.eat(kw(s::TYPE)) {
                nm = self.ident(); x = mkdef(d::ATYPE, g.atys.push(AType { name: nm, tr: id, tok: self.p, b0: 0, nb: 0 }));
                if !matches!(self.t(), k::COLON | k::SEMI) { fail(self.p, "expected `:` or `;`"); }
                self.skip_to_semi();
                self.define(TROWN | id, nm, x, 0, 0);
            } else {
                if self.eat(kw(s::CONST)) { (nm, x) = self.konst(0); let c = g.consts.at(di(x)); (c.tr, c.self_ty, c.igt, c.np) = (id + 1, t::PARAM0, gt, n + 1); }
                else if self.t() & 63 != k::KW && self.at_mac() { self.mac(flags, false, &mut |c, e| c.trait_items(e, id, gt, n)); continue; }
                else { self.eat(kw(s::UNSAFE)); self.want(kw(s::FN), "`fn`"); (nm, x) = self.func(2); let f = g.fns.at(di(x)); (f.tr, f.self_ty, f.igt) = (id + 1, t::PARAM0, gt); }
                self.define(TROWN | id, nm, 0, x, 0);
            }
            g.tsym.set(nm as usize, g.titems.push(TItem { def: x, tr: id, next: g.tsym.raw_get(nm) }) + 1);
        }
    }
    fn konst(&mut self, kind: u8) -> (u32, Def) {
        let name = if kind == 0 && self.eat(kw(s::UNDERSCORE)) { s::UNDERSCORE } else { self.ident() };
        let c = self.g.consts.push(Konst { name, module: self.m, self_ty: NONE, tok: self.p, ty: 0, state: 0, kind, val: 0, obj: 0, scalar: false, igt: 0, tr: 0, np: 0, b0: 0, nb: 0 });
        self.skip_to_semi();
        (name, mkdef(d::CONST, c))
    }
    /// `kind`: 0 with a body, 1 extern, 2 in a trait.
    fn func(&mut self, kind: u32) -> (u32, Def) {
        let name = self.ident(); let (gt, _) = self.skip_generics();
        if self.t() & 63 != k::LP { fail(self.p, "expected `(`"); }
        let sig = self.p; self.skip_group();
        let body = if kind == 1 { while self.t() != k::SEMI { if self.t() == k::EOF { fail(self.p, "expected `;`"); } self.p += 1; } self.p += 1; 0 } else {
            loop { match self.t() & 63 { k::LC => break, k::LB | k::LP => self.skip_group(), k::BANG => self.skip_call(), k::SEMI if kind == 2 => break, k::SEMI | k::EOF => fail(self.p, "expected fn body"), _ => self.p += 1 } }
            if self.t() == k::SEMI { self.p += 1; 0 } else { let b = self.p; self.skip_group(); b } };
        let f = self.g.fns.push(Func { name, module: self.m, self_ty: NONE, sig, body, params: 0, nparams: 0, ret: 0, has_self: false, sized: false, import: 0, igt: 0, gt, tr: 0, b0: 0, nb: 0, nig: 0, np: 0 });
        (name, mkdef(d::FN, f))
    }
    fn use_tree(&mut self, mut path: Vec<(u32, u32)>, vis: u32) {
        loop {
            let tk = self.p; let t = self.t();
            match t & 63 {
                k::STAR => { self.p += 1; if path.is_empty() { fail(tk, "bare glob"); } self.push_import(path, 0, vis, true, false); return; }
                k::LC => {
                    let end = self.p + (t >> 6); self.p += 1;
                    while self.p < end { self.use_tree(path.clone(), vis); if self.p < end { self.want(k::COMMA, "`,`"); } }
                    self.p = end + 1; return;
                }
                k::IDENT | k::KW => {
                    self.p += 1; let sym = t >> 6;
                    let only = sym == s::SELF && !path.is_empty();
                    if !only { path.push((sym, tk)); }
                    if self.eat(k::PATH) { continue; }
                    let name = if self.eat(kw(s::AS)) { if self.eat(kw(s::UNDERSCORE)) { s::UNDERSCORE } else { self.ident() } } else { path.last().unwrap().0 };
                    self.push_import(path, name, vis, false, only || name == s::UNDERSCORE); return;
                }
                _ => fail(tk, "expected path"),
            }
        }
    }
    fn push_import(&mut self, path: Vec<(u32, u32)>, name: u32, vis: u32, glob: bool, type_only: bool) {
        if !glob {
            let e = self.g.names.get_mut().slot(self.m, name);
            if e.ty == 0 { e.ty = mkdef(d::IMPORT, 0); }
            if e.val == 0 && !type_only { e.val = mkdef(d::IMPORT, 0); }
        }
        self.g.imports.get_mut().push(Import { module: self.m, path, name, vis, glob, type_only, done: false });
    }
}

/// Resolves all `use` declarations.
pub fn resolve_imports(g: &G, c: &mut Collect) {
    if g.syms.macs.load(Relaxed) { resolve_macros(g, c); } else { resolve_names(g); }
    for im in g.imports.iter() {
        if im.done { continue; }
        if im.glob { fail(im.path[0].1, "unresolved import"); }
        let e = g.names.get_mut().slot(im.module, im.name);
        if dk(e.ty) == d::IMPORT { e.ty = 0; }
        if dk(e.val) == d::IMPORT { e.val = 0; }
        if e.ty == 0 && e.val == 0 && g.names.get(im.module, MACSYM | im.name).ty == 0 { fail(im.path.last().unwrap().1, format!("unresolved import `{}`", g.name(im.name))); }
    }
}
/// Resolves them as far as possible, to a fixpoint.
pub fn resolve_names(g: &G) {
    let imports = g.imports.get_mut();
    let macs = g.syms.macs.load(Relaxed);
    let mut last = usize::MAX;
    loop {
        let mut left = 0;
        let mut progress = false;
        for im in imports.iter_mut().filter(|i| !i.done) {
            let mut cur = 0;
            let n = im.path.len();
            let (mut a, mut b) = (0, 0);
            let mut seen_super = false;
            for (i, &(sym, _)) in im.path.iter().enumerate() {
                if i + 1 == n && !im.glob && !matches!(sym, s::CRATE | s::SELF | s::SUPER) {
                    if i == 0 { a = g.first(im.module, sym, 0); b = g.lookup(im.module, sym, 1); } else if cur != 0 { a = g.member(cur, sym, 0); b = g.member(cur, sym, 1); if dk(cur) == d::TYPE { a = 0; } }
                    // An import must not resolve to itself.
                    break;
                }
                cur = if i == 0 { seen_super = sym == s::SUPER; g.first(im.module, sym, 0) } else if sym == s::SUPER && seen_super { mkdef(d::MOD, g.modules[di(cur)].parent) } else { seen_super = false; if cur == 0 { break; } g.member(cur, sym, 0) };
                if dk(cur) == d::ALIAS { cur = alias_target(g, cur); }
                if cur == 0 { break; }
                a = cur;
            }
            if im.glob {
                if cur == 0 { left += 1; continue; }
                let m = g.modules.at(im.module as usize);
                m.globs = g.globs.push(Glob { target: cur, vis: im.vis, next: m.globs }) + 1;
                im.done = true; progress = true; continue;
            }
            let e = g.names.get_mut().slot(im.module, im.name);
            let mut set = false;
            if macs && im.name != s::UNDERSCORE { for (new, old) in [(a, e.ty), (if im.type_only { 0 } else { b }, e.val)] { if new != 0 && old != 0 && dk(old) != d::IMPORT && (new != old || n == 1 && dk(old) == d::FN && g.fns[di(old)].module == im.module && im.path[0].0 == im.name) { fail(im.path.last().unwrap().1, format!("`{}` is defined multiple times", g.name(im.name))); } } }
            if a != 0 && (dk(e.ty) == d::IMPORT || e.ty == 0) { e.ty = a; e.tvis = im.vis; set = true; }
            if b != 0 && !im.type_only && (dk(e.val) == d::IMPORT || e.val == 0) { e.val = b; e.vvis = im.vis; set = true; }
            if dk(a) == d::TRAIT { let e = g.names.get_mut().slot(im.module, SCOPE | di(a) as u32); if e.ty == 0 || im.vis == 0 { e.ty = a; e.tvis = im.vis; } }
            if set { progress = true; if b != 0 && matches!(dk(b), d::CONST | d::CTOR | d::VARIANT) { g.patsym.set(im.name as usize, 1); } }
            // Keep retrying until stable: the other namespace may appear later through a glob.
            im.done = a != 0 && b != 0 || a != 0 && im.type_only;
            if !im.done { left += 1; }
        }
        if left == 0 || (!progress && left == last) { break; }
        last = left;
    }
}
/// Alias to a nominal type used as a path prefix; only simple path aliases can be prefixes.
fn alias_target(g: &G, a: Def) -> Def {
    let al = g.aliases[di(a)];
    let (mut p, mut cur) = (al.tok, 0);
    for hop in 0.. {
        let t = g.tok(p);
        if !matches!(t & 63, k::IDENT | k::KW) || hop > 64 { return 0; }
        cur = if hop == 0 { g.first(al.module, t >> 6, 0) } else { g.member(cur, t >> 6, 0) };
        if g.tok(p + 1) != k::PATH { break; }
        p += 2;
    }
    if dk(cur) == d::ALIAS && di(cur) != di(a) { alias_target(g, cur) } else { cur }
}
#[allow(dead_code)]
pub fn next_import(g: &G) -> u32 { g.nimports.fetch_add(1, SeqCst) }
/// Resolves inferred types and those that depend on generic parameters (see `Body::keep`).
#[inline]
pub fn res(g: &G, lt: &[Ty], t: Ty) -> Ty {
    if t & LOCAL == 0 { return t; }
    let r = lt[(t & (LOCAL - 1)) as usize];
    let m = mods(t);
    if m == 0 { r } else { let r = g.ptr_to(r, m & 7); if m >> 3 != 0 { g.ptr_to(r, m >> 3) } else { r } }
}

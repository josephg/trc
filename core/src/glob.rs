//! Global program tables: types, items, names. Written in serial phases (or under `lock`), then
//! read lock-free by the body workers.
use crate::{
    attr,
    ir::wrap,
    layout::{self, *},
    lex::*,
    mac::*,
    util::*,
};
use std::collections::{HashMap, HashSet};
use std::hash::BuildHasher;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicU8, Ordering::*};
use std::sync::Mutex;

// ---------------------------------------------------------------- types
/// Type = 23-bit base index, bit 23 = body-local (inference) base, then two inline pointer levels
/// of 3 bits (innermost first). `&T`, `*mut T`, deref etc. never touch memory.
pub type Ty = u32;
pub const LOCAL: u32 = 1 << 23;
pub const BASE: u32 = (1 << 24) - 1;
/// In the length of an array type: the rest is a type that stands for it, a parameter (in `Fx` also a variable). Never
/// one whose value is known.
pub const LEN: u32 = 1 << 31;
/// In the token of a generic parameter list: there is a `const` in it.
pub const GC: u32 = 1 << 31;
pub const NONE: u32 = u32::MAX; // "no expectation"
pub const REF: u32 = 1;
pub const MUTREF: u32 = 2;
pub const CPTR: u32 = 3;
pub const MPTR: u32 = 4;
pub mod t {
    pub const UNIT: u32 = 0;
    pub const NEVER: u32 = 1;
    pub const BOOL: u32 = 2;
    pub const CHAR: u32 = 3;
    pub const I128: u32 = 4;
    pub const I8: u32 = 5;
    pub const I16: u32 = 6;
    pub const I32: u32 = 7;
    pub const I64: u32 = 8;
    pub const ISIZE: u32 = 9;
    pub const U8: u32 = 10;
    pub const U16: u32 = 11;
    pub const U32: u32 = 12;
    pub const U64: u32 = 13;
    pub const USIZE: u32 = 14;
    pub const U128: u32 = 15;
    pub const STR: u32 = 16;
    pub const F32: u32 = 17;
    pub const F64: u32 = 18;
    pub const F16: u32 = 19;
    pub const F128: u32 = 20;
    pub const NPRIM: u32 = 21;
    /// After the result in the tuple of a `FnPtr`: the pointer is `extern "C"`. A result is never `str`.
    pub const CABI: u32 = STR;
    /// `PARAM0 + i` is generic parameter `i` of the enclosing item (impl parameters come first).
    pub const PARAM0: u32 = NPRIM;
    pub const NPARAM: u32 = 512;
    /// More parameters than any list has had so far, and at least 64: what makes room for all of them need not do so
    /// for `NPARAM`.
    #[inline]
    pub fn params() -> u32 {
        ROOM.load(Relaxed)
    }
    static ROOM: AtomicU32 = AtomicU32::new(64);
    /// There is a parameter `n`, of which no type has been made yet.
    #[cold]
    pub fn one_more(n: u32) {
        ROOM.fetch_max(n + 1, Relaxed);
    }
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
/// `App(adt, start, n)`: generic struct or enum applied to `tylist[start..start + n]`. `Proj(item, args)`: associated
/// type `item` of the trait reference `args`, see `Bound`. Those that depend on no parameter are replaced by what they
/// stand for once impls are known; the others are opaque in bodies, like parameters. `FnDef(fn, args)`: the zero-sized
/// type of fn item `fn` with type arguments `args` (a tuple). `FnPtr(t, m)`: `t` is the tuple (parameters.., result),
/// `m` its mark or 0, as that of `Dyn`, see slots.rs. `Val(ty, lo, hi)`: a constant as generic argument; `ty` is
/// `NEVER` for an integer literal of a type not known yet. `Closure(c, args)`: closure `clos[c]`, with the arguments of
/// the fn it is in.
#[repr(u32)]
pub enum Tk {
    Prim,
    Struct(u32),
    Enum(u32),
    Tuple(u32, u32),
    Array(Ty, u32),
    Slice(Ty),
    Ptr(Ty),
    Param(u32),
    App(u32, u32, u32),
    Proj(u32, Ty),
    FnDef(u32, Ty),
    FnPtr(Ty, Ty),
    Closure(u32, Ty),
    Val(Ty, u32, u32),
    Dyn(u32, Ty, Ty),
}
/// How to tell that an enum is of a variant: the scalar at an offset, of a kind, is one (or none) of so many from a
/// value on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Is {
    Always,
    Never,
    In(u32, u8, i64, u32),
    Out(u32, u8, i64, u32),
}
/// Is `x`, of kind `k`, one of the `n` values from `s` on?
pub fn holds(k: u8, x: i64, s: i64, n: u32) -> bool {
    (x.wrapping_sub(s) as u64) << (64 - (8 << (k & 3))) >> (64 - (8 << (k & 3))) < n as u64
}
/// Scalar kind: log2(size) | signed << 2 | 8, of a float also `FL`. Zero means "not a scalar".
#[derive(Clone, Copy)]
pub struct Layout {
    pub size: u32,
    pub lg: u8, // of the alignment
    pub kind: u8,
}
impl Layout {
    #[inline]
    pub const fn align(self) -> u32 {
        1 << self.lg
    }
    /// One word, so that no thread sees half of a layout that another one stores.
    pub const fn pack(self) -> u64 {
        self.size as u64 | (self.lg as u64) << 32 | (self.kind as u64) << 40
    }
    #[inline]
    pub const fn unpack(w: u64) -> Self {
        Layout { size: w as u32, lg: (w >> 32) as u8, kind: (w >> 40) as u8 }
    }
}
pub const FL: u8 = 1 << 4;
pub const KF32: u8 = FL | 8 | 2;
pub const KF64: u8 = FL | 8 | 3;
/// Only for `fold` and `fcast`: the layout of `f16` says that it is an integer.
pub const KF16: u8 = FL | 8 | 1;
/// Of the tag of an enum: it is 0 if both words are, `Is::In(.., 0, 1)` or `Is::Out(.., 0, 1)`.
pub const BOTHW: u8 = 1 << 5;

/// Of the tag of an enum with `repr(i128)` or `repr(u128)`: 16 bytes are read, and `mixed` tells.
pub const MIXW: u8 = 1 << 6;
/// One number for the two halves of a discriminant of 128 bits: another one for each variant of an enum, which `discs`
/// checks.
pub fn mixed(v: i128) -> i64 {
    let (lo, hi) = (v as u64, (v >> 64) as u64);
    let x = hi.rotate_right(7);
    (lo ^ hi ^ x ^ x >> 12) as i64
}
pub const KPTR: u8 = 8 | 3; // where registers have 64 bits; else see `G::pk`
const UNSET: Layout = Layout { size: u32::MAX, lg: 0, kind: 0 };
/// No type may have so many bytes. While the body of a generic fn is checked that is no error: impls by macro for
/// arrays of all lengths are never used.
pub const TOO_LARGE: u64 = (1 << 31) - (1 << 16);
thread_local!(pub static GENERIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
thread_local!(static LAYING: std::cell::RefCell<Vec<Ty>> = const { std::cell::RefCell::new(vec![]) });
thread_local!(static GOALS: std::cell::RefCell<Goals> = const { std::cell::RefCell::new(Goals { l: vec![],
    low: usize::MAX, n: 0 }) });
/// One level more in what a thread counts, until it is dropped: also if an error leaves it that is caught.
pub struct Nest(&'static std::thread::LocalKey<std::cell::Cell<u32>>);
impl Nest {
    #[inline]
    pub fn on(of: &'static std::thread::LocalKey<std::cell::Cell<u32>>) -> Nest {
        of.set(of.get() + 1);
        Nest(of)
    }
}
impl Drop for Nest {
    #[inline]
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}
/// The bounds that this thread looks for impls for, each needed by the one before, the first of them on which an answer
/// that is not final depends, and how many of these there were.
struct Goals {
    l: Vec<(u32, Ty)>,
    low: usize,
    n: u32,
}
impl Goals {
    /// `f()`, which finds the impl for `args: tr`, and whether that is the last word. What needs itself does not hold,
    /// or does if all on the way are `#[rustc_coinductive]`.
    fn with(g: &G, tr: u32, args: Ty, f: impl FnOnce() -> Sel) -> (Sel, bool) {
        struct Out;
        impl Drop for Out {
            fn drop(&mut self) {
                GOALS.with_borrow_mut(|x| {
                    x.l.pop();
                });
            }
        }
        let again = GOALS.with_borrow_mut(|x| {
            let Some(k) = x.l.iter().position(|y| *y == (tr, args)) else {
                x.l.push((tr, args));
                return None;
            };
            (x.low, x.n) = (x.low.min(k), x.n + 1);
            Some((x.l[k..].iter().all(|y| g.coind(y.0)), x.n > 20000))
        });
        if let Some((yes, many)) = again {
            if many {
                GOALS.with_borrow_mut(|x| x.n = 0);
                g.too_deep(tr, args);
            }
            return (Sel { tr, args, im: if yes { VIRT } else { 0 }, iargs: 0 }, false);
        }
        let out = Out;
        let r = f();
        drop(out);
        (
            r,
            GOALS.with_borrow_mut(|x| {
                let last = x.low >= x.l.len();
                if last {
                    (x.low, x.n) = (usize::MAX, 0);
                }
                last
            }),
        )
    }
}
/// The value of `a` has one of itself in it. If the last field of a struct says so by a projection, rustc finds no end
/// of it before it looks at the layout.
#[cold]
fn endless(g: &G, a: &Adt) -> ! {
    if a.kind == 0 && a.nfields != 0 && g.tok(a.tok - 1) == a.name << 6 | k::IDENT {
        let mut q = a.tok;
        while g.tok(q) & 63 != k::LC {
            q += 1;
        }
        let end = q + (g.tok(q) >> 6);
        let last = (q..end).rev().find(|q| g.tok(*q) == k::COLON && g.tok(*q - 1) & 63 == k::IDENT);
        if last.is_some_and(|q| g.tok(q + 1) == k::LT) {
            fail(0, format!("reached the recursion limit finding the struct tail for `{}`", g.name(a.name)));
        }
    }
    fail(crate::attr::head_of(g, a.tok - 1), format!("recursive type `{}` has infinite size", g.name(a.name)))
}
/// A type whose layout this thread is computing.
struct Inside;
impl Inside {
    fn enter(g: &G, t: Ty, a: &Adt) -> Self {
        LAYING.with_borrow_mut(|l| {
            if l.len() > 200 || l.contains(&t) {
                endless(g, a)
            } else {
                l.push(t)
            }
        });
        Inside
    }
    /// The same for a closure or the body of an `async`. `G::endless` finds the circles that are there whatever the
    /// parameters of the fns are, but not all others.
    fn closure(g: &G, t: Ty) -> Self {
        let circle = LAYING.with_borrow(|l| {
            if l.len() > 200 {
                Some(l.clone())
            } else {
                l.iter().position(|x| *x == t).map(|i| l[i..].to_vec())
            }
        });
        if let Some(l) = circle {
            endless_closure(g, &l);
        }
        LAYING.with_borrow_mut(|l| l.push(t));
        Inside
    }
}
/// The types in `circle` consist of each other. The error is for one without parameters, if there is any: with other
/// arguments the rest may well end.
#[cold]
#[inline(never)]
fn endless_closure(g: &G, circle: &[Ty]) -> ! {
    let all: Vec<(u32, Ty)> = circle
        .iter()
        .filter_map(|t| match g.tys[(*t & BASE) as usize] {
            Tk::Closure(c, a) => Some((c, a)),
            _ => None,
        })
        .collect();
    let is_coro = |c: u32| g.clos[c as usize].kind >= CORO;
    let plain = |x: &&(u32, Ty)| is_coro(x.0) && g.tuple_of(x.1).is_empty();
    let c = all
        .iter()
        .find(plain)
        .or(all.iter().find(|x| is_coro(x.0)))
        .unwrap_or(&all[0])
        .0;
    let c = &g.clos[c as usize];
    if c.kind < CORO {
        fail(c.tok, "cannot resolve opaque type");
    }
    let f = c.own;
    let of_fn = f != NOWN && g.fns[f as usize].asyn && c.tok <= g.fns[f as usize].body;
    fail(
        c.tok,
        format!(
            "recursion in {} requires boxing",
            match c.kind {
                CORO if of_fn => "an async fn",
                CORO => "an async block",
                GENR if of_fn => "a gen fn",
                GENR => "a gen block",
                _ => "a coroutine",
            }
        ),
    )
}
impl Drop for Inside {
    fn drop(&mut self) {
        LAYING.with_borrow_mut(|l| l.pop());
    }
}

#[inline]
pub fn mods(t: Ty) -> u32 {
    t >> 24
}
#[inline]
pub fn is_ptr(t: Ty) -> bool {
    mods(t) != 0
}
#[inline]
pub fn is_int(t: Ty) -> bool {
    t.wrapping_sub(t::I128) <= t::U128 - t::I128
}
/// The signature of a fn pointer: parameters, result, and as many `CABI` as this says: 1 `extern "C"`, 2 `unsafe`, 4
/// `...`, 8 for each step in `ABIS`, or a sum of these. The place of the result. Types of their own, though only two of
/// them differ for us, see `G::win_abi`.
pub const ABIS: [&str; 12] = [
    "C",
    "system",
    "cdecl",
    "sysv64",
    "efiapi",
    "C-unwind",
    "system-unwind",
    "cdecl-unwind",
    "sysv64-unwind",
    "win64",
    "win64-unwind",
    CUSTOM,
];
pub const CUSTOM: &str = "custom";
/// Others that rustc knows. Where they mean something here, `G::abi` has them.
const FOREIGN: [&str; 27] = [
    CUSTOM,
    "Swift",
    "aapcs",
    "aapcs-unwind",
    "avr-interrupt",
    "avr-non-blocking-interrupt",
    "cmse-nonsecure-call",
    "cmse-nonsecure-entry",
    "fastcall",
    "fastcall-unwind",
    "gpu-kernel",
    "msp430-interrupt",
    "ptx-kernel",
    "riscv-interrupt-m",
    "riscv-interrupt-s",
    "stdcall",
    "stdcall-unwind",
    "thiscall",
    "thiscall-unwind",
    "vectorcall",
    "vectorcall-unwind",
    "x86-interrupt",
    "sysv64",
    "sysv64-unwind",
    "win64",
    "win64-unwind",
    "efiapi",
];
pub const NOCALL: &str = "functions with the \"custom\" ABI cannot be called";
/// `extern ".." `, of the marks `m`.
pub fn abi_text(m: u8) -> String {
    if m & 1 == 0 {
        String::new()
    } else {
        format!("extern \"{}\" ", ABIS[m as usize >> 3])
    }
}
pub fn marks(l: &[Ty]) -> (usize, u8) {
    let m = l.iter().rev().take_while(|x| **x == t::CABI).count();
    (l.len() - 1 - m, m as u8)
}
#[inline]
pub fn is_float(t: Ty) -> bool {
    t.wrapping_sub(t::F32) <= t::F128 - t::F32
}
#[inline]
pub fn is_signed(t: Ty) -> bool {
    t.wrapping_sub(t::I128) <= t::ISIZE - t::I128
}

// ---------------------------------------------------------------- items
/// Definition reference: kind in the top 4 bits.
pub type Def = u32;
pub mod d {
    pub const MOD: u32 = 1;
    pub const TYPE: u32 = 2;
    pub const VARIANT: u32 = 3;
    pub const ALIAS: u32 = 4;
    pub const FN: u32 = 5;
    pub const CONST: u32 = 6;
    pub const CTOR: u32 = 7;
    pub const IMPORT: u32 = 8;
    /// Associated items of one name on one type, from impls for different arguments: head of a list in `G::cands`.
    pub const CANDS: u32 = 9;
    pub const TRAIT: u32 = 10;
    /// Associated type: of a trait, index in `G::atys`; as item of an impl, the token of its value.
    pub const ATYPE: u32 = 11;
    /// Index in `mac::Shared::list`.
    pub const MACRO: u32 = 12;
}
pub fn mkdef(k: u32, i: u32) -> Def {
    k << 28 | i
}
pub fn dk(x: Def) -> u32 {
    x >> 28
}
/// What `Name {` means where `Name` is type `td` and value `vd`: types count, and variants are both.
pub fn braced(td: Def, vd: Def) -> Def {
    if dk(td) == d::VARIANT || dk(vd) == d::VARIANT && td != 0 {
        td
    } else {
        vd
    }
}
pub fn di(x: Def) -> usize {
    (x & 0xfff_ffff) as usize
}

#[derive(Clone, Copy)]
pub struct Cand {
    pub def: Def,
    pub next: u32, // + 1
}
#[derive(Clone, Copy, Default)]
/// Module 0 stands above all crates: what is visible in it is visible everywhere, and `::x` looks there, see
/// `G::outside`. The roots of all crates are below it.
pub struct Module {
    // a block with items in it, see `Collect::inside`; `parent` is what it is in, which may be another one
    pub block: bool,
    // one of `Collect::veiled`: `tok` is where its expansion begins
    pub veiled: bool,
    // `#![no_implicit_prelude]`
    pub bare: bool,
    pub name: u32,
    // of its name or `{`, in the crate that is compiled
    pub tok: u32,
    pub parent: u32,
    pub globs: u32, // head of glob list + 1
    pub open: u32,  // glob imports not resolved yet
}
/// In `vis` of a fn, const or field: its type names one that is visible in fewer modules, see `G::hidden`.
pub const LEAK: u32 = 1 << 31;
pub fn edition_ix(e: &str) -> usize {
    match e {
        "2015" => 0,
        "2018" => 1,
        "2021" => 2,
        _ => 3,
    }
}
#[derive(Clone, Copy)]
pub struct Glob {
    pub target: Def,
    pub vis: u32,
    pub next: u32,
}
#[derive(Clone, Copy)]
pub struct Field {
    pub name: u32,
    pub ty: Ty,
    pub off: u32,
    pub vis: u32, // module in which it is visible, `LEAK`
}
#[derive(Clone, Copy)]
pub struct Adt {
    pub tail: Ty, // `G::tail_type`, in terms of its own parameters: known with the fields
    pub name: u32,
    pub module: u32,
    pub tok: u32,
    pub ty: Ty,
    pub fields: u32,
    pub nfields: u32,
    pub kind: u8,   // 0 named 1 tuple 2 unit 3 enum, see `is_enum`
    pub thin: u8,   // may travel as a field of it: 1 `repr(transparent)`, 2 like `Option`, 3 `Box`, see `G::inner`
    pub state: u8,  // of the list of fields: 0 not read, 1 being read, 2 there
    pub lang: u8,   // index in `LANGS` + 1
    pub der: u8,    // per `DERIVES`
    pub derive: u8, // bit per builtin trait: derived; from `HAND` on: implemented by hand
    pub repr: u32,  // see `attr::repr`
    pub variants: u32,
    pub nvariants: u32,
    pub gt: u32, // token of `<`, or 0
    pub lt: u32, // the same, if there are lifetimes in the list
    pub np: u32,
    pub f0: u32,
    pub nf: u32, // all fields of all variants
    pub wh: u32, // token of `where`, or 0
    pub b0: u32,
    pub nb: u32,
    pub forever: bool, // `'static` is in the text of its fields, or an alias with lifetimes: known with these
    pub drop: u32,     // its impl of `Drop` + 1, or 0
    pub vis: u32,
}
impl Adt {
    #[inline(always)]
    pub fn is_enum(&self) -> bool {
        self.kind == 3
    }
    #[inline(always)]
    pub fn is(&self, lang: La) -> bool {
        self.lang == lang as u8 + 1
    }
}
/// What `G::note_life` is told about, each with the table that the number is of.
#[derive(Clone, Copy)]
pub enum LifeIn {
    /// `G::impls`
    Impl,
    /// `G::adts`
    Adt,
    /// `G::fns`
    Fn,
    /// `G::consts`
    Const,
}
/// `TestFn::flags`.
pub const IGNORE: u32 = 1;
pub const SHOULD_PANIC: u32 = 2;
pub const BENCH: u32 = 4;
/// The first `n` parameters, as types: the arguments of an item within itself.
pub fn params(n: u32) -> Vec<Ty> {
    (0..n).map(|i| t::PARAM0 + i).collect()
}
pub const SIZED: u8 = 1;
pub const OPEN_TAIL: u8 = 2;
pub const LEN_TAIL: u8 = 3;
pub const DYN_TAIL: u8 = 4;
/// A type of an `extern` block: it has no size, but pointers to it have nothing more.
pub const THIN_TAIL: u8 = 5;
#[derive(Clone, Copy)]
pub struct Variant {
    pub name: u32,
    pub adt: u32,
    pub disc: i64, // see `G::disc`
    pub fields: u32,
    pub nfields: u32,
    pub tok: u32, // after the `=`, or 0
    pub kind: u8,
    // of `disc`: 0 not known, 1 being evaluated, 2 known, 3 known and of 128 bits: `disc` is the type that stands for
    // the number
    pub state: u8,
    pub dflt: bool, // that of `derive(Default)`
    pub open: bool, // `#[non_exhaustive]`
}
#[derive(Clone, Copy)]
pub struct Func {
    pub name: u32,
    pub module: u32,
    pub self_ty: Ty,
    pub sig: u32,
    pub body: u32, // 0 = extern
    pub params: u32,
    pub nparams: u32,
    pub ret: Ty,
    pub import: u32,
    pub igt: u32,
    pub gt: u32, // generics of the impl and of the fn: token of `<`, or 0

    pub tr: u32, // fn of a trait: its id + 1; of a trait impl: IMPLF | impl; else 0
    pub b0: u32,
    pub nb: u16, // bounds: the impl's, then its own
    pub nig: u16,
    pub nib: u16, // of an inherent impl: how many of the bounds are its own
    pub np: u16,  // parameters: of the impl, in total
    pub has_self: bool,
    pub sized: bool, // `where Self: Sized`
    pub cabi: bool,  // `extern "C"`
    pub win: bool,   // `cabi`, but as Windows has it, see `G::win_abi`
    pub vari: bool,  // `...` after its parameters
    pub unsaf: bool,
    pub feat: bool, // safe, but with features: a call needs these, or `unsafe`
    pub asyn: bool,
    pub inner: bool, // there are items in its body
    pub konst: bool,
    pub track: bool,  // `#[track_caller]`
    pub anon: bool,   // the last of its parameters are `impl Trait`
    pub opaques: u32, // the last opaque type in its result, + 1
    pub inl: u8,      // `inline::HINT_` or `NEVER`
    pub intr: u8,     // in `INTRINSICS`, + 1; else 0

    /// The impl it is in, as `G::impl_at` counts, + 1.
    pub imp: u32,
    pub forever: bool, // `'static` is in the text of its signature, or an alias with lifetimes
    pub still: bool,   // no lifetime goes in or out, whatever is given
    pub gives: bool,   // of core: one who calls it may get a value that needs drop, see `names_that_drop`

    pub vis: u32, // of an inherent impl: where it is visible; else 0; `LEAK`
}
/// A macro of this crate: its fn, where its attribute is, 1 `proc_macro`, 2 `proc_macro_attribute`, 3
/// `proc_macro_derive`; its name and helper attributes.
pub struct MacFn {
    pub f: u32,
    pub at: u32,
    pub kind: u32,
    pub name: String,
    pub helpers: Vec<String>,
}
/// A `#[test]` fn; its attribute is at `at`. `flags`: 1 for `#[ignore]`, 2 for `#[should_panic]`, 4 for `#[bench]`.
pub struct TestFn {
    pub f: u32,
    pub at: u32,
    pub name: String,
    pub flags: u32,
    pub why: Vec<u8>,
    pub expected: Vec<u8>,
    pub file: String,
    pub line: usize,
    pub col: usize,
    /// Column behind the name.
    pub end: usize,
}
/// What the compiler knows of core by its `#[lang = ".."]`.
macro_rules! langs {
    ($($n:ident $s:literal)*) => {
        pub const LANGS: &[&str] = &[$($s),*];
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, dead_code)] #[derive(Clone, Copy,
            PartialEq)] #[repr(u8)] pub enum La {
            $($n),*
        }
    }
}
langs! { SYNC "sync" MAYBE_UNINIT "maybe_uninit" UNSAFE_CELL "unsafe_cell"
  CO_CELL "covariant_unsafe_cell" NON_NULL "non_null" PATTERN "pattern_type" NON_ZERO "non_zero"
  NANOS "nanoseconds" PHANTOM "phantom_data" ADD "add" SUB "sub" MUL "mul" DIV "div" REM "rem"
  BITAND "bitand" BITOR "bitor" BITXOR "bitxor" SHL "shl" SHR "shr"
ADD_A "add_assign" SUB_A "sub_assign" MUL_A "mul_assign" DIV_A "div_assign" REM_A "rem_assign"
BITAND_A "bitand_assign" BITOR_A "bitor_assign" BITXOR_A "bitxor_assign" SHL_A "shl_assign" SHR_A "shr_assign"
NEG "neg" NOT "not" INDEX "index" INDEX_MUT "index_mut" DEREF "deref" DEREF_MUT "deref_mut"
EQ "partial_eq" PARTIAL_ORD "partial_ord" ITERATOR "iterator" INTO_ITER "into_iterator"
FULL "RangeFull" RANGE "Range" FROM "RangeFrom" TO "RangeTo" INCL "RangeInclusive"
TO_INCL "RangeToInclusive" ORDERING "Ordering" OPTION "Option" RESULT "Result" CFROM "From" TEQ "eq"
ORD "Ord" HASH "Hash" DEFAULT "Default" DEBUG "Debug" MANUALLY "manually_drop"
ASYNC_ONCE "async_fn_once" TCOPY "copy" TCLONE "clone" TDROP "drop" TFNONCE "fn_once" TFNMUT "fn_mut"
TFN "fn" TSIZED "sized" FNPTR "fn_ptr_trait" UNSIZE "unsize" COERCE "coerce_unsized"
DISPATCH "dispatch_from_dyn" LEGACY "legacy_receiver" TRANSMUTE "transmute_trait"
STRUCTEQ "structural_peq" BOX "owned_box" BOXDROP "box_drop" PIN "pin" CSTR "CStr"
POINTEE "pointee_trait" DISCR "discriminant_kind" TUPLE "tuple_trait" DESTRUCT "destruct"
DYNMETA "dyn_metadata" TRY "Try" PSIZED "pointee_sized" MSIZED "meta_sized" TRYDYN "try_as_dyn"
DISPLAY "Display" LOWER_HEX "LowerHex" UPPER_HEX "UpperHex" OCTAL "Octal" BINARY "Binary"
LOWER_EXP "LowerExp" UPPER_EXP "UpperExp" POINTER "Pointer" ARGUMENTS "format_arguments"
ARGUMENT "format_argument" FORMATTER "Formatter" FMT_ERROR "format_error"
UNPIN "unpin" FUTURE "future_trait" INTO_FUTURE "into_future" POLL "Poll" CONTEXT "Context"
UNWSTART "unwind_start" UNWMAIN "unwind_main" UNWPERS "unwind_personality" UNWSAID "unwind_said"
UNWDROP "unwind_drop" GLOBAL "global_alloc_ty" COROUTINE "coroutine" COSTATE "coroutine_state"
FUSED "fused_iterator" AITER "async_iterator" VALIST "va_list" }
/// Traits that the text of core declares and the compiler knows by number, see `collect::adopt`.
pub const ADOPTED: [(La, u32); 6] = [
    (La::TCOPY, COPY),
    (La::TCLONE, CLONE),
    (La::TDROP, DROP),
    (La::TFNONCE, FNONCE),
    (La::TFNMUT, FNMUT),
    (La::TFN, FN),
];
/// The place of `Default` in there.
pub const DEFAULT: u32 = 5;
/// Derives other than of `Copy` and `Clone`: bits of `Adt::der`.
pub const DERIVES: [(&str, La); 7] = [
    ("PartialEq", La::EQ),
    ("Eq", La::TEQ),
    ("PartialOrd", La::PARTIAL_ORD),
    ("Ord", La::ORD),
    ("Hash", La::HASH),
    ("Default", La::DEFAULT),
    ("Debug", La::DEBUG),
];
pub const IMPLF: u32 = 1 << 31;
/// In `patsym`: the name of a method with an unusual `self`, see `G::odd_self`.
pub const ODD: u8 = 4;
/// In `patsym`: a name of our core that leads to types that need drop.
pub const DROPS: u8 = 128;
/// The same of a method.
/// In `AType::tr`.
pub const OPAQUE: u32 = 1 << 31;
/// `Bound::tr` of `Trait<Item = Type>`: BIND | item, with `args` the tuple (trait reference, type).
pub const BIND: u32 = 1 << 30;
/// Traits known to the compiler, and `Clone::clone`. Whether a type has them follows from its structure.
pub const COPY: u32 = 0;
pub const CLONE: u32 = 1;
pub const FCLONE: u32 = 0;
pub const HAND: u32 = 2;
/// `FnOnce<Args>`, `FnMut<Args>` and `Fn<Args>`, with `FnOnce::Output`; the number of such traits.
pub const FNONCE: u32 = 2;
pub const FNMUT: u32 = 3;
pub const FN: u32 = 4;
pub const DROP: u32 = 5;
pub const NBT: u32 = 6;
pub const OUTPUT: u32 = 0;
/// Calls of values, see `Fx::call_val`: the first argument is the address of the callee (`FCALL`), or this and its
/// metadata (`FCALLM`), or a fn pointer (`FPTR`), and the only type argument its type. Number of fns that are not in
/// the source.
pub const FCALL: u32 = 1;
pub const FCALLM: u32 = 2;
pub const FPTR: u32 = 3;
/// `Drop::drop`. As an instance, for a type instead of arguments: what drops a value of that type.
pub const FDROP: u32 = 4;
/// The same for a value at an address that is not aligned for it, in or as a field of something packed: moves it to one
/// that is.
pub const FMOVED: u32 = 5;
/// What a fn of `FnPtr` without a body does: gives the fn pointer as the type that is its argument, also if that is a
/// struct of one pointer.
pub const FADDR: u32 = 6;
/// Of a value with metadata: its size and its alignment, given the metadata, and what drops it, given its address too.
/// See `Fx::with_meta`.
pub const FSIZE: u32 = 7;
pub const FALIGN: u32 = 8;
pub const FDROPM: u32 = 9;
/// A callable type's code for those who know nothing of it: called with the address of the value and the arguments.
/// `FONCE` drops the value too. See `Fx::shim`.
pub const FSHIM: u32 = 10;
pub const FONCE: u32 = 11;
/// The method of a `Fn` trait for what the compiler knows how to call: arguments are the type, that of the tuple, and
/// `FKIND`. See `Fx::spread`.
pub const FSPREAD: u32 = 12;
/// Stands for `FnOnce`, `FnMut` and `Fn` among type arguments: with the arguments' tuple it goes along with calls of a
/// value whose type only an instance knows.
pub const FKIND: [u32; 3] = [t::U8, t::U16, t::U32];
/// Drops a future made of an async block, given its address. See `Fx::drop_coro`.
pub const FCORO: u32 = 13;
/// Of the future of an `async move` closure, given its address: when it begins, and when it ends. See `Fx::lent_shim`.
pub const FBEGIN: u32 = 14;
pub const FEND: u32 = 15;
/// The first of the routines of the runtime, which are as generic fns that do not use their parameter.
pub const FRT: u32 = 16;
pub const NBF: u32 = FRT + crate::routines::N;
/// In `Instance::f`: a closure. In `Reloc::target`: a generic instance.
pub const CLOF: u32 = 1 << 31;
pub const RINST: u32 = 1 << 29;
/// The number of the closure that `f` in `Instance::f` is, or `None` for a fn.
#[inline(always)]
pub fn closure_in(f: u32) -> Option<u32> {
    if f & CLOF != 0 {
        Some(f & !CLOF)
    } else {
        None
    }
}
/// The number of the instance that this code is, or `None` for a fn.
#[inline(always)]
pub fn instance_in(code: u32) -> Option<u32> {
    if code & RINST != 0 {
        Some(code & (RINST - 1))
    } else {
        None
    }
}
/// Those that the compiler knows. Others with `#[rustc_intrinsic]` are what their bodies say.
/// By number, see `intr`.
pub const INTRINSICS: &[&str] = &[
    "size_of",
    "align_of",
    "needs_drop",
    "",
    "",
    "", // `DROP`
    "size_of_val",
    "align_of_val",
    "",
    "",
    "transmute",
    "add_with_overflow",
    "sub_with_overflow",
    "mul_with_overflow",
    "rotate_left",
    "rotate_right",
    "ctpop",
    "ctlz",
    "cttz",
    "bswap",
    "bitreverse",
    "sqrt",
    "fabs",
    "floor",
    "ceil",
    "trunc",
    "round_ties_even",
    "round",
    "atomic_load",
    "atomic_store",
    "atomic_xchg",
    "atomic_xadd",
    "atomic_and",
    "atomic_or",
    "atomic_xor",
    "atomic_max",
    "atomic_min",
    "atomic_umax",
    "atomic_umin",
    "atomic_cxchg",
    "atomic_cxchgweak",
    "atomic_fence",
    "atomic_singlethreadfence",
    "wrapping_add",
    "wrapping_sub",
    "wrapping_mul",
    "unchecked_add",
    "unchecked_sub",
    "unchecked_mul",
    "offset",
    "arith_offset",
    "read_via_copy",
    "type_name",
    "discriminant_value",
    "overflow_checks",
    "ub_checks",
    "variant_count",
    "hide",
];
pub mod intr {
    pub const SIZE: u8 = 1;
    pub const ALIGN: u8 = 2;
    pub const NEEDS_DROP: u8 = 3;
    pub const DROP: u8 = 6;
    pub const SIZE_VAL: u8 = 7;
    pub const ALIGN_VAL: u8 = 8;
    pub const TRANSMUTE: u8 = 11;
    pub const ADD: u8 = 12;
    pub const SUB: u8 = 13;
    pub const MUL: u8 = 14;
    pub const ROL: u8 = 15;
    pub const ROR: u8 = 16;
    pub const CTPOP: u8 = 17;
    pub const ALOAD: u8 = 29;
    pub const ASTORE: u8 = 30;
    pub const AXCHG: u8 = 31;
    pub const AADD: u8 = 32;
    pub const AAND: u8 = 33;
    pub const AMAX: u8 = 36;
    pub const AUMAX: u8 = 38;
    pub const AUMIN: u8 = 39;
    pub const ACAS: u8 = 40;
    pub const ACASW: u8 = 41;
    pub const FENCE: u8 = 42;
    pub const CFENCE: u8 = 43;
    pub const WADD: u8 = 44;
    pub const WMUL: u8 = 46;
    pub const UADD: u8 = 47;
    pub const UMUL: u8 = 49;
    pub const OFFSET: u8 = 50;
    pub const ELEM: u8 = 51;
    pub const READ: u8 = 52;
    pub const TYPE_NAME: u8 = 53;
    pub const DISCR: u8 = 54;
    pub const OFLOW: u8 = 55;
    pub const UB: u8 = 56;
    pub const VARIANTS: u8 = 57;
    pub const HIDE: u8 = 58; // `Location::caller`; `intrinsics_::locate`, which the linker makes

    pub const CALLER: u8 = 245;
    pub const LOCATE: u8 = 246; // `intrinsics::abort`

    pub const HALT: u8 = 232;
    pub const PANICF: u8 = 253;
    /// `intrinsics_::attempt`, which the linker makes. The number of `NAME`, which no fn has.
    pub const TRY: u8 = 236;
    /// Only for lib/intrins.rs: is a constant being computed (by `SIZEOF`); the number of a variant.
    pub const THIN: u8 = 227; // only in `SIZEOF`: see `G::thin_end`

    pub const CONSTS: u8 = 239;
    pub const NUMBER: u8 = 238; // what the lanes of a vector are

    pub const LANES: u8 = 233; // `write_box_via_move`: `import` is the fn with its body

    pub const TWIN: u8 = 237; // `const_eval_select`

    // `aggregate_raw_ptr` and `ptr_metadata`: of what is known to be two words nothing has to go through memory
    pub const CHOOSE: u8 = 231;

    pub const PAIR: u8 = 228;
    pub const META: u8 = 229; // `intrinsics_::nowhere`: nothing gets there

    pub const NOWHERE: u8 = 230;
    // `NonNull` and `Unique` of the real core, structs of one word: the word passes on, is read behind a reference,
    // moves by so many elements, is compared.
    pub const WORD: u8 = 60;
    pub const WORDAT: u8 = 61;
    pub const WORDADD: u8 = 62;
    pub const WORDEQ: u8 = 63;
    // Not known, but looked at: `ord_lint`, those of `core::intrinsics` that only programs with a feature may name.
    pub const OLOAD: u8 = 240;
    pub const OSTORE: u8 = 241;
    pub const OCAS: u8 = 242;
    pub const OUPDATE: u8 = 243;
    pub const OFENCE: u8 = 244;
    pub const OTHER: u8 = 254;
    pub const PER: u8 = 250;
    pub const FIXED: u8 = 251; // only in `SIZEOF`: the size of a value is `PER` times the length, plus `FIXED`

    // of the tuple of an array and a slice, or structs that end in them: how many elements, else -1
    pub const ULEN: u8 = 247;

    // of the tuple of two objects: where in the vtable of the first that of the second is, or 0
    pub const UPCAST: u8 = 249;

    pub const NAME: u8 = 248; // there too: the length of its name

    pub const ISDYN: u8 = 252; // there too: does it end in an object?

    pub const UNIT: u8 = 255; // only in `SIZEOF`: size of an element of a slice or `str`
}
impl Func {
    /// Made by a `derive`: it has no text, its struct or enum is that of `self_ty`, which one it is says `name`.
    pub fn derived(&self) -> bool {
        self.body != 0 && self.import != 0
    }
    /// The trait that declares this fn.
    #[inline]
    pub fn of_trait(&self) -> Option<u32> {
        if self.tr != 0 && self.tr & IMPLF == 0 {
            Some(self.tr - 1)
        } else {
            None
        }
    }
}
/// A trait's parameter 0 is `Self`. Its fns, consts and types are consecutive in their tables. Bounds: `ns`
/// supertraits, then others.
#[derive(Clone, Copy)]
pub struct Trait {
    pub lang: u8,
    pub name: u32,
    pub module: u32,
    pub gt: u32,
    pub lt: u32,
    pub tok: u32, // after the parameters
    pub np: u32,
    pub f0: u32,
    pub nf: u32,
    pub c0: u32,
    pub nc: u32,
    pub t0: u32,
    pub nt: u32,
    pub b0: u32,
    pub ns: u32,
    pub na: u32, // `ns` and those on associated types in these, `A<X: B>`
    pub nb: u32,
    pub state: u8,   // bounds: 0 unread, 1 being read, 2 known
    pub sized: bool, // `Self: Sized` is written
    pub auto: bool,  // the type decides, without an impl: `auto trait`, and `FnPtr`
    pub uns: bool,   // `unsafe trait`
    pub konst: bool,
    // 1 for `attr::MARK`, 2 for `ALWAYS`, 3: an alias, `trait A = B;`; or with 4 for `OVERLAP`, 8 for `COIND`
    pub spec: u8,
}
impl Trait {
    #[inline(always)]
    pub fn is(&self, lang: La) -> bool {
        self.lang == lang as u8 + 1
    }
    /// `trait A = B;`
    #[inline(always)]
    pub fn is_alias(&self) -> bool {
        self.spec == 3
    }
    /// Impls may specialize on it, and it has no items: `attr::MARK`.
    #[inline(always)]
    pub fn is_mark(&self) -> bool {
        self.spec & 3 == 1
    }
    /// The same, but it may have items, and `Fx::applies_always` looks at each impl of it: `attr::ALWAYS`.
    #[inline(always)]
    pub fn is_always(&self) -> bool {
        self.spec & 3 == 2
    }
    /// `#[marker]`
    #[inline(always)]
    pub fn may_overlap(&self) -> bool {
        self.spec & 4 != 0
    }
    /// A type implements it also if that needs itself: `attr::COIND`.
    #[inline(always)]
    pub fn is_coinductive(&self) -> bool {
        self.spec & 8 != 0
    }
}
/// Associated type of a trait, with the bounds on it.
#[derive(Clone, Copy)]
/// Also an opaque type, the `impl Trait` in the result of a fn: `tr` is OPAQUE | fn, `tok` where it is, `name` the one
/// before it in the same result, + 1, and `hid` the type that the body returns, + 1, once that is checked, or of an
/// item of a trait its default, see `Fx::default_type`. Its arguments are the tuple of all parameters of the fn.
pub struct AType {
    pub name: u32,
    pub tr: u32,
    pub tok: u32, // after the name
    pub b0: u32,
    pub nb: u32,
    pub hid: u32,

    /// `<` of its own parameters, or 0, how many of these are types or constants, and the bounds on them, see gat.rs
    pub gt: u32,
    pub np: u32,
    pub w0: u32,
    pub nw: u32,
    pub rlx: bool,   // `?Sized`
    pub sized: bool, // `where Self: Sized`
    pub al: u32,     // see opaque.rs, `ALIAS`
}
/// `args: tr`. `args` is `Self`, or the tuple `(Self, parameters..)` if the trait has any.
#[derive(Clone, Copy, PartialEq)]
pub struct Bound {
    pub tr: u32,
    pub args: Ty,
}
/// Impl of a trait, over its own parameters. `items`: start in `G::iitems` of its definition of each fn, const and type
/// (+ 1) of the trait, or 0.
#[derive(Default, Clone, Copy)]
pub struct TImpl {
    pub tr: u32,
    pub args: Ty,
    pub np: u32,
    pub b0: u32,
    pub nb: u32,
    pub items: u32,
    pub next: u32,
    pub tok: u32,
    pub neg: bool,  // `impl !Trait`, of an auto trait: others are not listed
    pub part: bool, // `default impl`: implements nothing and is not listed; those that specialize it have its items
    pub konst: bool,
    pub rlx: u64,  // parameters with `?Sized`
    pub dfl: bool, // some items are `default`: behind `items` is one more word for each, 1 if it is
    pub par: u32,  // the impl it specializes most closely, + 1
}
/// A trait item, listed by name.
#[derive(Clone, Copy)]
pub struct TItem {
    pub def: Def,
    pub tr: u32,
    pub next: u32,
    pub n: u32, // how many there are from here on
}
/// Memoised `G::select` for concrete types: impl + 1 and its arguments (a tuple).
/// `Sel::im`: it holds for a `dyn` type because that is what it is.
pub const VIRT: u32 = u32::MAX;
#[derive(Clone, Copy)]
pub struct Sel {
    pub tr: u32,
    pub args: Ty,
    pub im: u32,
    pub iargs: Ty,
}
/// A closure expression. Types are in terms of the parameters of the fn it is in. `caps`: `ncaps` types in `tylist`.
/// `params` is a tuple. `kind`: 1 `FnOnce` only, 2 `FnMut` too, 3 `Fn` too. Complete once that fn has been checked.
#[derive(Clone, Copy)]
pub struct Clo {
    /// In the source: the memory of what macros make is used again for the next body.
    pub tok: u32,
    pub st: u32, // `CORO`: the field with its state, behind the captures
    pub caps: u32,
    pub inner: (u32, u32), // `CORO`: what is there at some `.await`, in `tylist`
    pub at: u32,           // and for each field behind the state the only state that needs it, or `NONE`
    pub real: u32,         // the same with what a captured reference points to: `caps` has `&()` for it
    pub ncaps: u32,
    pub kind: u8,
    pub params: Ty,
    pub ret: Ty,
    pub kept: *const crate::ir::Kept,
    pub konst: bool, // `const || ..`
    pub up: u32,     // the closure around it, or `NONE`
    pub asy: bool,   // the future of an `async` closure
    pub own: u32,    // the fn it is in, `NOWN` in a second body
    pub nth: u32,    // of the closures there
    // of an `async` closure: does its future refer to what it holds? Of the future: that closure + 1, for which there
    // is room behind the fields (`G::room`)
    pub lends: u32,
}
pub const NOWN: u32 = !0;
/// `Clo::kind` of an async block, which is no closure: `caps` has the captures, the state, and what lives across an
/// `.await`. `ret`: the value.
pub const CORO: u8 = 9;
/// Others of the kind: a `gen` block, `async gen`, a `#[coroutine]` closure, for which `Clo::ret` has what it yields
/// and returns, and one that is `static`.
pub const GENR: u8 = 10;
pub const AGEN: u8 = 11;
pub const COR: u8 = 12;
pub const SCOR: u8 = 13;
/// A monomorphic instance of a generic fn; `args` is a tuple type.
#[derive(Clone, Copy)]
pub struct Instance {
    pub f: u32,
    pub args: Ty,
    pub depth: u32,
}
#[derive(Clone, Copy)]
pub struct Konst {
    pub name: u32,
    pub module: u32,
    pub self_ty: Ty,
    pub tok: u32, // at `:`
    pub ty: Ty,
    pub state: u8, // 1: being evaluated, 3: its body is being read, 2: done
    pub kind: u8,  // 0 const, 1 static, 2 static mut
    pub unsaf: bool,
    pub val: i64,
    pub obj: u32,
    pub scalar: bool,
    pub holds: u8, // see `ceval::holds`

    pub igt: u32,
    pub tr: u32,
    pub np: u32,
    pub b0: u32,
    pub nb: u32,  // as in `Func`; with parameters, only instances have a value
    pub vis: u32, // likewise

    pub import: u32, // 0, or it is declared in an `extern` block: as in `Func`, or `attr::EXT`; `val` 1: see `G::weaks`

    /// `#[thread_local]`: `obj` has the value that the copy of each thread begins with.
    pub tls: bool,
}
/// Value of a const with parameters for the arguments `args` (a tuple); `obj` 0 = none yet.
#[derive(Clone, Copy)]
pub struct KInst {
    pub c: u32,
    pub args: Ty,
    pub scalar: bool,
    pub over: bool, // promoted, but an operator overflows: its place panics
    pub holds: u8,
    pub val: i64,
    pub obj: u32,
}
#[derive(Clone, Copy)]
pub struct Alias {
    pub module: u32,
    pub tok: u32,
    pub ty: Ty, // over its parameters
    pub state: u8,
    pub gt: u32, // token of `<`, or 0
    pub lt: u32,
    pub np: u32,
    pub bad: Ty, // what has no size and needs one, which is wrong only where the alias is used; or 0

    /// It names `dyn` types, see `G::aldyns`.
    pub dy: bool,
}
/// One name in the path of a `use`, after step `up` (+ 1; 0: it is the first). Imports in braces share the path before
/// them.
#[derive(Clone, Copy)]
pub struct Step {
    pub up: u32,
    pub sym: u32,
    pub tok: u32,
}
/// `use up::sym as name`.
#[derive(Clone, Copy)]
pub struct Import {
    pub module: u32,
    pub up: u32,
    pub sym: u32,
    pub tok: u32, // of `sym`
    pub name: u32,
    pub vis: u32,
    pub flags: u8,
}
/// `use up::sym::*`; only types and modules count.
pub const GLOB: u8 = 1;
pub const TYPE_ONLY: u8 = 2;
/// It is an `extern crate`.
pub const XCRATE: u8 = 4;
/// `items`: start of its `n` items in `G::assoc`; `id`: of a trait: its place in `G::timpls`.
#[derive(Clone, Copy)]
pub struct Impl {
    pub module: u32,
    pub gt: u32,
    pub lt: u32,
    pub ty_tok: u32,
    pub for_tok: u32, // of a trait: token of `for`, else 0
    pub items: u32,
    pub n: u32,
    pub id: u32,
    pub neg: bool,
    /// `default impl`
    pub part: bool,
    pub uns: bool,
    pub konst: bool,
}

impl Obj {
    /// A constant without a size is nowhere in the program. As with rustc its address is its alignment; statics have
    /// places of their own.
    pub fn nowhere(&self) -> bool {
        self.bytes.is_empty() && self.own == NONE && self.val && !self.var && self.align != 0
    }

    /// The address at `off`.
    pub fn reloc(&self, off: usize) -> Option<&(u32, u32, u32)> {
        self.relocs
            .binary_search_by_key(&off, |r| r.0 as usize)
            .ok()
            .map(|i| &self.relocs[i])
    }

    /// Is one of the `n` bytes from `at` on not set?
    pub fn is_unset(&self, at: u32, n: u32) -> bool {
        !self.unset.is_empty()
            && self
                .unset
                .get(self.unset.partition_point(|r| r.1 <= at))
                .is_some_and(|r| r.0 < at + n)
    }
}
/// Static data object (string, static, promoted constant).
pub struct Obj {
    pub bytes: Vec<u8>,
    pub unset: Vec<(u32, u32)>,       // from, to: which of them are not set, in order
    pub relocs: Vec<(u32, u32, u32)>, // off, target obj, addend; in this order
    pub align: u32,                   // 0: a static that is not evaluated yet, `own`
    pub cst: bool,                    // value of a `const`
    pub var: bool,                    // in a `static`: must be in memory that can be written to
    pub own: u32,                     // the static whose value this is, or NONE
    pub val: bool,                    // the value of a constant, or what one points to: see `link::equal_constants`
}
impl Obj {
    /// The `n` (up to 8) bytes at `o` as a number, if they are one and stay the same.
    pub fn number(&self, o: u32, n: u32) -> Option<u64> {
        if self.var
            || self.unset.iter().any(|r| r.0 < o + n && o < r.1)
            || self.relocs.iter().any(|r| r.0 < o + n && o < r.0 + 8)
        {
            return None;
        }
        let mut b = [0; 8];
        b[..n as usize].copy_from_slice(self.bytes.get(o as usize..(o + n) as usize)?);
        Some(u64::from_le_bytes(b))
    }
}

/// What a name stands for, and the modules in which that is visible. Each namespace is one word (`Names::word`).
#[derive(Clone, Copy)]
#[repr(C, align(8))]
pub struct NameSlot {
    pub key: u64,
    pub ty: Def,
    pub tvis: u32,
    pub val: Def,
    pub vvis: u32,
}

pub struct G {
    pub opt: crate::opt::Opt,
    /// Bodies of up to so many tokens are read first and only get code if a call of them is left; 0: none.
    pub short: u32,
    pub done: [crate::inline::Done; 4],
    pub target: &'static crate::target::Target,
    /// What the target has, or the options say.
    pub features: Vec<String>,
    /// Of the target: size of a pointer, scalar kind of `usize` and thin pointers.
    pub pw: u32,
    pub pk: u8,
    pub src: &'static [u8],
    pub toks: *const u32,

    /// Not that of any other `G` of this process, unlike the address of `toks`: for what a thread keeps from one call
    /// to the next.
    pub id: usize,
    pub syms: Phase<Syms>,
    pub path: String,
    /// Tokens of lifetimes named in bodies.
    pub lifes: Mutex<Vec<u32>>,
    /// What `note_life` was told, per `LifeIn`.
    pub lifeq: Mutex<[Vec<u32>; LifeIn::Const as usize + 1]>,
    /// Names in `pub(in ..)` that are imports: token, module it is looked up in, module that it should be.
    pub vispaths: std::sync::Mutex<Vec<(u32, u32, u32)>>,
    pub files: crate::load::Files,
    pub tys: VArr<Tk>,
    pub lay: VArr<u64>, // `Layout::pack`; computed on demand by any worker: only `publish` and `read`
    pub tylist: VArr<Ty>,
    pub tymap: Ids<16>,
    /// Per type: bit 0 if a generic parameter occurs in it, bit 1: see `canon`. Once bit 2 is set, 3 and 4 say if it is
    /// `Copy`, `Clone`. Bit 5: contains a `Proj`. Bit 6: contains a closure. Bit 7: contains a struct or enum that is
    /// not visible in the whole crate.
    pub gp: VArr<u8>,
    /// Per `App` type with a layout: start of its field offsets in `offs`.
    pub appoff: VArr<u32>,
    pub offs: VArr<u32>,
    /// See object.rs. Shapes the text names, where, and which have been checked: before the signatures are known they
    /// can only be noted.
    pub dynuse: Mutex<(bool, Vec<(u32, u32)>, std::collections::HashSet<u32>)>,
    pub shapes: VArr<u32>,
    pub shapemap: Mutex<HashMap<Vec<u32>, u32>>,
    /// Per type, memoised: the address of the list `dyn_bounds`.
    pub dynb: VArr<u64>,
    pub vtabs: Mutex<HashMap<(Ty, u32, Ty), u32>>,
    /// Per type, once it has a layout, `publish`ed before that: place in `lxs`, + 1, if there is something to say.
    pub lxi: VArr<u32>,
    pub lxs: VArr<LxKept>,
    pub insts: VArr<Instance>,
    /// The code of each instance, by its number.
    pub pbatch: VArr<crate::link::Batch>,
    /// See pre.rs.
    pub old: Phase<crate::pre::Old>,
    pub instmap: Ids<16>,
    pub cands: VArr<Cand>,
    pub traits: VArr<Trait>,
    pub bounds: VArr<Bound>,
    pub timpls: VArr<TImpl>,
    pub iitems: VArr<Def>,
    /// Per symbol: list of the trait items with that name in `titems` (index + 1).
    pub tsym: VArr<u32>,
    pub titems: VArr<TItem>,
    pub crowds: crate::crowd::Crowds,
    /// `-Z layout-seed`: see `link::Gaps`.
    pub layout: Option<u64>,
    pub atys: VArr<AType>,
    /// 0 impls are being read, 1 their headers and bounds are known, 2 associated types too, 3 fields, discriminants
    /// and layouts too.
    pub ready: Phase<u8>,
    /// Have the signatures of all fns been read? Before that a constant reads those that it needs, see `early_sig`.
    pub sigs: Phase<bool>,
    /// Our core, if there is one: its module (or 0) and how many it has; the module of its prelude; what has a `lang`
    /// attribute.
    pub core: Phase<(u32, u32)>,
    pub prel: Phase<u32>,
    /// The preludes of all editions: bodies of other crates are compiled here too.
    /// The preludes of core and of std, by edition; the same if std is a part of core.
    pub prelc: Phase<[u32; 4]>,
    pub prels: Phase<[u32; 4]>,
    /// `core::intrinsics`, which other crates may not use without its feature; else `NONE`.
    pub intrm: Phase<u32>,
    pub lang: Phase<[u32; LANGS.len()]>,
    /// The first fn without text of this crate, see `Func::derived`.
    pub dfn0: Phase<u32>,
    /// See `mention::strict` and `mention::note`.
    pub strict: Phase<bool>,
    pub said: Mutex<Vec<crate::mention::Item>>,
    /// Instances (with `RINST`) that need a constant without a value, and fns that lack a feature, and the error: it is
    /// one if the program needs them.
    pub unsure: Mutex<Vec<(u32, CompileError)>>,

    /// Is there any impl of `Drop`? If not, no table or list about drops is ever touched.
    pub dr: Phase<bool>,
    /// May a value that needs drop occur in the bodies of this crate? Our core has such types; whoever names nothing
    /// through which one gets at them, see `names_that_drop`, does not pay for it.
    pub mayd: Phase<bool>,
    /// While core is made: its types with an impl of `Drop` that does something.
    pub noisy: Mutex<Vec<u32>>,
    /// Is any struct `repr(packed)`?
    pub packed: AtomicBool,
    /// Has this crate an `extern crate alloc`? Only then does it know the name.
    pub alloc: AtomicBool,
    /// Or one under any name? Then the methods in it are there.
    pub allocs: AtomicBool,
    /// And std?
    pub std: AtomicBool,
    pub unseen: Phase<Unseen>,
    /// Is there a union in this crate?
    pub unions: AtomicBool,
    /// Where the `default` items of this crate are: of fns `sig`, of consts `tok`, of types the token behind the name.
    pub dflts: Mutex<Vec<u32>>,
    /// Fns without parameters that have to do with opaque types, see `Fx::opqs`.
    pub lates: Mutex<Vec<u32>>,
    /// The optimiser may look behind opaque types of libraries while bodies are still checked: no code of theirs gets
    /// to one of this crate, see `main::seen`.
    pub seen: std::sync::atomic::AtomicBool,
    /// Auto traits of types in which there are opaque ones, asked for in bodies: token, trait, type, bounds in scope.
    /// See `leaked`. Bounds on the parameters of associated types in impls: impl, item; and which of these may have no
    /// size.
    pub wheres: Mutex<Vec<(u32, u32, Vec<Bound>, u64)>>,
    /// Bounds written with `for<'a>`.
    pub binders: Mutex<Vec<(Bound, u32)>>,
    /// see cond.rs
    pub cmarks: Mutex<Vec<(u32, bool, Bound)>>,
    /// The attributes about lints: name and end.
    pub lintat: Mutex<Vec<(u32, u32)>>,
    /// The names of macros in `#[doc = name!()]`.
    pub docmacs: Mutex<Vec<u32>>,
    /// What `#[stable]` and `#[unstable]` say of features: 1 for an unstable one, 2 for one that implies another; since
    /// when, or that; where.
    pub stabs: Mutex<Vec<(String, u8, Vec<u8>, u32)>>,
    /// The `dyn` types that aliases of this crate name, as (alias, shape): whether their traits allow that is asked
    /// where the alias is used.
    pub aldyns: Mutex<Vec<(u32, u32)>>,
    /// Bounds on types without parameters, see `Fx::closed_bounds`.
    pub flats: Mutex<Vec<(u32, Bound)>>,
    /// With `--test`; then: the attributes `test` (0), `ignore` (1) and `should_panic` (2), and where they are.
    /// `--crate-type proc-macro`
    pub procmac: Phase<bool>,
    pub testing: Phase<bool>,
    /// Attributes of tests, and of macros: see `mac_fns`
    pub tests: Mutex<Vec<(u32, u32)>>,
    pub leaks: std::sync::Mutex<Vec<(u32, u32, Ty, Vec<Bound>)>>,
    /// Is `Copy` or `Clone` implemented other than by both or the latter being derived? If not, `clone` always copies
    /// the bits.
    pub hc: Phase<bool>,
    /// Traits and the aliases that stand for them.
    pub stands: Phase<Vec<(u32, u32)>>,
    /// Per type: `nd` + 1, or 0 if not known yet, in the lowest two bits; above them the same for `has_glue` and
    /// `cells`. One atomic byte; workers that race write the same.
    pub nds: VArr<u8>,
    /// The same for `inner`.
    pub inners: VArr<u32>,
    /// See `G::tail`; 0: not asked yet.
    pub tails: VArr<u8>,
    /// Per type, memoised (`publish`): `drop_target` + 1. The second is for `pre::quiet`.
    pub dtarget: [VArr<u64>; 2],
    /// Do any structs or enums have bounds?
    pub adtb: Phase<bool>,
    /// Does a type outside of bodies apply one that has such, and is of a crate before this one?
    pub wfs: AtomicBool,
    pub kinsts: VArr<KInst>,
    pub kmap: Ids,
    pub klock: Mutex<()>,
    /// The IR of `const fn`s that constants have called.
    /// Endless recursion was found: no more instances.
    pub halt: std::sync::atomic::AtomicBool,
    pub cbodies: Mutex<std::collections::HashMap<(u32, bool), usize>>,
    /// Instances of constants by the numbers that they depend on, see `ceval::depends`.
    pub cnums: Mutex<std::collections::HashMap<(u32, Vec<i64>), u32>>,
    /// Statics that have an object but no value yet, see `ceval::settle`.
    pub declared: Mutex<Vec<u32>>,
    pub kbodies: VArr<*const crate::ir::Kept>,
    pub sels: VArr<Sel>,
    pub selmap: Ids,
    /// IR of generic fns, indexed by fn.
    pub gbodies: VArr<*const crate::ir::Kept>,
    /// The second bodies of generic fns, see `Fx::wide`, made by whoever needs one first.
    /// The closures of second bodies: (fn, number there).
    pub wclos: Mutex<HashMap<(u32, u32), u32>>,
    pub wbodies: Mutex<HashMap<u32, std::sync::Arc<std::sync::OnceLock<usize>>>>,
    pub arena: VArr<u64>,
    pub clos: VArr<Clo>,
    /// Objects that stand for the code of a fn: (object, `Reloc::target`).
    pub fnobjs: Mutex<(Vec<(u32, u32)>, HashMap<u32, u32, Bh>)>, // object and target; the way back
    /// Objects that stand for the slot where the loader puts the address of a static from an `extern` block, and that
    /// static.
    pub cells: Mutex<Vec<(u32, u32)>>,
    /// Declared intrinsics without a body, see `collect::intrinsics`, and whether there were some.
    pub bare: Mutex<Vec<u32>>,
    pub owned: AtomicBool,
    /// Fns with a name for the linker, see `attr::symbol`.
    pub exports: Mutex<Vec<(u32, u32)>>,
    /// The static that is the `#[global_allocator]`, or 0, known when code is generated.

    /// Errors that rustc only looks for if there are no others.
    pub lasts: Mutex<Vec<CompileError>>,

    /// Is a struct or enum of this crate too big to have values?
    pub bigs: AtomicBool,
    pub galloc: std::sync::atomic::AtomicU32,
    /// Does this crate write `extern "custom"`?
    pub customs: AtomicBool,
    /// The parameter lists of fns with `#[rustc_force_inline]`.
    pub forced: Mutex<Vec<u32>>,
    /// `#[define_opaque(..)]`: where what is in the brackets begins.
    pub definers: Mutex<Vec<u32>>,
    /// Is there an `impl Trait` in an alias or an associated type of an impl?
    pub aliased: std::sync::atomic::AtomicBool,
    /// The bodies that define opaque types, with the thread that reads each now, and which one a thread waits for.
    pub reading: Mutex<(
        std::collections::HashMap<u32, Option<std::thread::ThreadId>>,
        std::collections::HashMap<std::thread::ThreadId, u32>,
    )>,
    /// Which consts and statics define which opaque types.
    pub kdefs: Mutex<Vec<(u32, u32)>>,
    /// Fns with an alias that they name in `#[define_opaque(..)]`, by its name.
    pub uses: Mutex<Vec<(u32, u32)>>,
    /// The impls of other crates for opaque types of aliases.
    pub oimpls: Mutex<Vec<u32>>,
    /// `#[rustc_dump_layout(..)]`: the attribute, the item.
    pub dumps: Mutex<Vec<(u32, u32)>>,
    /// Where the bodies of naked fns begin.
    pub nakeds: Mutex<Vec<u32>>,
    /// Associated types outside of bodies with arguments without parameters: item, arguments, where.
    pub gats: Mutex<Vec<(u32, Ty, u32)>>,
    /// `#[linkage = "extern_weak"]` of std: where it is. The value of such a static is the address of what has its
    /// name, or null.
    pub weaks: Mutex<Vec<u32>>,
    /// Attributes that `attrform::later` looks at, from the name to the end.
    pub marks: Mutex<Vec<(u32, u32)>>,
    /// Types with a value of an opaque type in them that a fn defines: laid out after the bodies.
    pub later: Mutex<Vec<Ty>>,
    /// Libraries that `#[link]` names, see `link::LIB`, and where.
    pub libs: Mutex<Vec<(u32, String, u64)>>,
    /// Are there static libraries, which may call fns of ours?
    pub has_static: Phase<bool>,
    /// see lint.rs
    pub lint: Phase<crate::lint::Lints>,
    /// May names of crates be in the root besides those of the library: was this one given others, or stands on some?
    pub others: Phase<bool>,
    /// The modules up to here are of crates that say of their items what is unstable: the library, or all other crates.
    pub staged: Phase<u32>,
    /// Statics with fns that are called before `main`, and which come first, see `Fx::before_main`; those in other
    /// sections, and the bounds of these.
    pub firsts: Mutex<Vec<(u32, u32)>>,
    /// See `ctor_fn`.
    pub ctors: Mutex<HashMap<Def, u32>>,
    pub modules: VArr<Module>,
    pub globs: VArr<Glob>,
    pub fields: VArr<Field>,
    pub adts: VArr<Adt>,
    pub variants: VArr<Variant>,
    pub fns: VArr<Func>,
    pub consts: VArr<Konst>,
    pub aliases: VArr<Alias>,
    pub imports: VArr<Import>,
    pub steps: VArr<Step>,
    pub impls: VArr<Impl>,
    /// Those of the crates below, whose `items` are not there any more.
    pub lib_impls: VArr<Impl>,
    /// Items of impls: name and definition, of a type the token of its value; and where it is visible.
    pub assoc: VArr<(u32, Def, u32)>,
    pub names: Phase<Names>,
    /// Per symbol: 1 = names a const/unit struct/unit variant (or any import) somewhere, so patterns must look it up; 2
    /// = an inherent impl of core on a type that is not a struct or enum has it.
    pub patsym: VArr<u8>,
    /// Types written after `self:` that are not `Self` or a reference to it: token, type, `Self`.
    pub odds: Mutex<Vec<(u32, Ty, Ty)>>,
    /// Items of impls for a type with an associated type in it, which is not known yet.
    pub selfj: Mutex<Vec<Def>>,
    pub objs: VArr<*const Obj>,
    pub objlock: Mutex<()>,
    pub strs: Mutex<HashMap<(u32, bool), u32, Bh>>,
    pub main: Phase<u32>,
    /// Room for the fn that calls `main` if that has a result, or `NONE`.
    pub start: Phase<u32>,
    pub nstr0: Phase<u32>, // range of objects created by const/static evaluation
    pub nstr1: Phase<u32>,
    /// Number of symbols in the source.
    pub nsym: Phase<usize>,
    /// Macros: tokens from position `X0` on are expansions, each with a `side` word. See `mac`.
    pub side: Phase<*mut u32>,
    /// With `lines`: for each token from `X0` on that a macro wrote, where that was written; else 0.
    pub sources: Phase<*mut u32>,
    /// See `G::of_core`.
    pub told: std::sync::OnceLock<Box<crate::lines::Known>>,
    /// With `lines`: where the bodies of fns begin that are in no image, in order, and whose they are.
    pub bodies: std::sync::OnceLock<Vec<(u32, u32)>>,
    /// With `lines`: of the images.
    pub ready_lines: std::sync::OnceLock<Vec<crate::lines::Ready>>,
    pub mac: Box<Shared>,
    pub cfg: crate::cfg::Cfg,
    /// The root module of the crate being compiled. Those with lower numbers belong to crates it depends on.
    pub root: Phase<u32>,
    /// What was there before this crate.
    pub base: Phase<crate::image::Base>,
    /// See `Fx::lax`.
    pub lax: std::sync::OnceLock<bool>,
    /// From here on a reference to a fn is one to its code: it is of this crate, and not declared in an `extern` block
    /// for another one of the program.
    pub direct: Phase<u32>,
    /// `Opts::loud`, and the objects with the paths of files for it. May a panic be caught? Then `ask_unwind` notes the
    /// instances of what the linker needs for that: `La::UNWSTART` and those behind it.
    pub unwind: bool,
    /// Could it be, on this target?
    pub unwinds: bool,
    /// `Opts::aborts`.
    pub aborts: bool,
    /// By `unwind::part`: these instances, or `NONE`.
    pub unwind_fns: [AtomicU32; 4],
    /// The program has a table with the names of its fns, see `symbols.rs`.
    pub symbols: bool,
    /// And one with its lines, see `lines.rs`.
    pub lines: bool,
    pub loud: bool,
    /// Only the metadata is asked for: what rustc finds while it makes code is not told.
    pub codeless: bool,
    /// Is the library made with the optimisations of `-O`?
    pub libopt: bool,
    /// `-C borrowck`, see `fx::borrowck`
    pub bck: u8,
    /// `-C borrowck=nll`
    pub nll: bool,
    /// `-C debug-assertions`, for `ub_checks()` and `ubchk.rs`.
    pub ub: bool,
    /// The routines of the runtime are made, which may have no objects.
    pub rt: bool,
    /// The instance of `routines::REPORT`, if any code may need it.
    pub report: AtomicU32,
    pub paths: Mutex<HashMap<u64, u32>>,
    /// See `places::record`.
    pub recs: Mutex<HashMap<(u32, u32, u32), u32>>,
    /// All crates, the one being compiled last.
    pub crates: Phase<Vec<crate::image::Crate>>,
    /// Do crates before this one declare fns in `extern` blocks?
    pub has_externs: Phase<bool>,
    /// Edition 2015, in which `use a::b` and `::a::b` start at the root: is this crate of it, and is any crate?
    pub e15: Phase<(bool, bool)>,
    /// If the crate is read from an image and not from files: their text.
    pub given: Option<std::collections::HashMap<String, &'static [u8]>>,
}
unsafe impl Sync for G {}
unsafe impl Send for G {}

#[derive(Default, Clone, Copy)]
pub struct Bh;
pub struct Hh(u64);
impl std::hash::BuildHasher for Bh {
    type Hasher = Hh;
    fn build_hasher(&self) -> Hh {
        Hh(0x243f_6a88_85a3_08d3)
    }
}
impl std::hash::Hasher for Hh {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for c in b {
            self.write_u64(*c as u64)
        }
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64)
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(v as u64)
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = mix(self.0 ^ v, 0x9E37_79B9_7F4A_7C15)
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64)
    }
    fn write_isize(&mut self, v: isize) {
        self.write_u64(v as u64)
    }
}

/// Hash set of ids whose keys are stored elsewhere. Lookups take no lock: slots are published once and a table that has
/// been outgrown stays readable, so at worst a reader misses a new entry and looks again under the lock. `P` > 1 (a
/// power of two) splits it by hash, for sets that many threads add to; `new` may then run in several threads at once.
/// Below may lie the tables of images, which nothing changes.
pub struct Ids<const P: usize = 1> {
    old: Phase<Vec<[*const AtomicU64; P]>>,
    tab: [AtomicPtr<AtomicU64>; P],
    n: [Alone<Spin<usize>>; P],
} // word 0 of a table: mask; then hash (upper half) | id + 1
impl<const P: usize> Default for Ids<P> {
    fn default() -> Self {
        Ids {
            old: Phase::new(vec![]),
            tab: Self::fresh(),
            n: std::array::from_fn(|_| Default::default()),
        }
    }
}
impl<const P: usize> Ids<P> {
    fn fresh() -> [AtomicPtr<AtomicU64>; P] {
        let (c, p) = ((1 << 12) / P, reserve(((1 << 12) + P) * 8) as *mut AtomicU64);
        std::array::from_fn(|i| AtomicPtr::new(Self::table(unsafe { p.add(i * (c + 1)) }, c)))
    }
    fn table(p: *mut AtomicU64, cap: usize) -> *mut AtomicU64 {
        unsafe {
            (*p).store(cap as u64 - 1, Relaxed);
        }
        p
    }
    #[inline]
    fn part(h: u64) -> usize {
        if P == 1 {
            0
        } else {
            (h >> (64 - P.trailing_zeros())) as usize
        }
    }
    #[inline]
    pub fn find(&self, h: u64, eq: impl Fn(u32) -> bool) -> Option<u32> {
        let t = self.tab[Self::part(h)].load(Acquire);
        Self::seek(t, h, &eq).or_else(|| self.old.iter().find_map(|t| Self::seek(t[Self::part(h)], h, &eq)))
    }
    #[inline(always)]
    fn seek(t: *const AtomicU64, h: u64, eq: &impl Fn(u32) -> bool) -> Option<u32> {
        unsafe {
            let m = (*t).load(Relaxed) as usize;
            let mut i = (h >> 32) as usize;
            loop {
                let e = (*t.add(1 + (i & m))).load(Acquire);
                if e == 0 {
                    return None;
                }
                if e >> 32 == h >> 32 && eq(e as u32 - 1) {
                    return Some(e as u32 - 1);
                }
                i += 1;
            }
        }
    }
    /// The id of the key with hash `h`; `new` creates it, one caller at a time in each part.
    #[inline]
    pub fn get(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 {
        if let Some(i) = self.find(h, &eq) {
            i
        } else {
            self.add(h, eq, new)
        }
    }
    /// What is new in part `i`, and what is in the tables `more`, as one table, for an image.
    pub fn dump(&self, i: usize, more: impl Iterator<Item = *const u64>) -> Vec<u64> {
        let mut l: Vec<u64> = vec![];
        for t in std::iter::once(self.tab[i].load(Relaxed) as *const u64).chain(more) {
            unsafe {
                l.extend((0..=*t as usize).map(|i| *t.add(1 + i)).filter(|e| *e != 0));
            }
        }
        let m = (l.len() * 2 + 2).next_power_of_two() - 1;
        let mut v = vec![0; m + 2];
        v[0] = m as u64;
        for e in l {
            let mut i = (e >> 32) as usize;
            while v[1 + (i & m)] != 0 {
                i += 1;
            }
            v[1 + (i & m)] = e;
        }
        v
    }
    pub fn below(&self, i: usize) -> impl Iterator<Item = *const u64> + '_ {
        self.old.iter().map(move |t| t[i] as *const u64)
    }
    pub fn stand_on(&self, l: impl Iterator<Item = [*const u64; P]>) {
        *self.old.get_mut() = l.map(|t| t.map(|t| t as *const AtomicU64)).collect();
    }
    #[inline(never)]
    fn add(&self, h: u64, eq: impl Fn(u32) -> bool, new: impl FnOnce() -> u32) -> u32 {
        let tab = &self.tab[Self::part(h)];
        let mut n = self.n[Self::part(h)].0.lock();
        if let Some(i) = self.find(h, eq) {
            return i;
        }
        let id = new();
        let put = |t: *mut AtomicU64, e: u64| unsafe {
            let m = (*t).load(Relaxed) as usize;
            let mut i = (e >> 32) as usize;
            while (*t.add(1 + (i & m))).load(Relaxed) != 0 {
                i += 1;
            }
            (*t.add(1 + (i & m))).store(e, Release);
        };
        let mut t = tab.load(Relaxed);
        *n += 1;
        unsafe {
            let m = (*t).load(Relaxed) as usize;
            if *n * 2 > m {
                let u = Self::table(reserve((m + 1) * 32 + 8) as *mut AtomicU64, (m + 1) * 4);
                for i in 0..=m {
                    let e = (*t.add(1 + i)).load(Relaxed);
                    if e != 0 {
                        put(u, e);
                    }
                }
                tab.store(u, Release);
                t = u;
            }
        }
        put(t, h >> 32 << 32 | (id + 1) as u64);
        id
    }
}

/// Open-addressed (owner, symbol) -> definitions table. Owners are modules or, with `TYOWN`, types. Several threads may
/// enter names at once, which are to be read when they are done; `reserve` has made room before, so the table never
/// grows meanwhile. Below it may lie the tables of images, the last one first, which nothing changes. They are asked
/// about names in modules, types and traits that their images know.
pub struct Names {
    slots: *mut NameSlot,
    mask: usize,
    n: usize,
    old: Vec<OldNames>,
}
/// Table, mask, and the numbers of modules, traits and types.
pub type OldNames = (*const NameSlot, usize, [u32; 3]);
/// With a token `{` as names of owner 0: the module of this block.
pub const BLOCK: u32 = 1 << 31;
pub const TYOWN: u32 = 1 << 31;
/// Owner of a trait's items and, under `HEAD | G::head`, of its impls (index + 1).
pub const TROWN: u32 = 1 << 30;
pub const HEAD: u32 = 1 << 28;
/// `SCOPE | trait` is defined in the modules where the trait is in scope.
pub const SCOPE: u32 = 1 << 29;
/// `EXT | name` in the root of a crate: what the crate calls another one. `$crate` has a symbol of its own for each
/// crate, defined in module 0.
pub const EXT: u32 = 1 << 30;
/// What a crate with `#![no_std]` does not see: the name `std`, and the inherent methods in crates with these roots.
#[derive(Clone, Copy)]
pub struct Unseen {
    pub name: bool,
    pub alloc: u32,
    pub std: u32,
}
/// `G::head` of a type parameter: impls for every type.
pub const ANY: u32 = 1 << 25 | 8;
impl Names {
    pub fn new() -> Self {
        let c = 1024;
        Names {
            slots: reserve(c * std::mem::size_of::<NameSlot>()) as *mut NameSlot,
            mask: c - 1,
            n: 0,
            old: vec![],
        }
    }
    pub fn stand_on(&mut self, l: Vec<OldNames>) {
        self.old = l;
    }
    /// The entries that are new here.
    pub fn new_ones(&self) -> impl Iterator<Item = &NameSlot> {
        (0..=self.mask).map(|i| unsafe { &*self.slots.add(i) }).filter(|e| e.key != 0)
    }
    /// All entries; one that comes later replaces an earlier one with the same key.
    pub fn each(&self, f: impl FnMut(&NameSlot)) {
        self.each_above(0, f);
    }
    /// The same, but without tables that have only what is in modules before `root`.
    pub fn each_above(&self, root: u32, mut f: impl FnMut(&NameSlot)) {
        for o in self.old.iter().rev().filter(|o| o.2[0] > root) {
            for i in 0..=o.1 {
                let e = unsafe { &*o.0.add(i) };
                if e.key != 0 {
                    f(e);
                }
            }
        }
        self.new_ones().for_each(f);
    }
    #[cold]
    fn older(&self, owner: u32, sym: u32) -> Option<&NameSlot> {
        let key = (owner as u64) << 32 | (sym as u64 + 1);
        let home = Self::home(key, sym);
        for (t, mask, bound) in &self.old {
            if owner & 0xfff_ffff >= bound[(owner >> 30) as usize] {
                break;
            }
            let mut i = home;
            loop {
                let e = unsafe { &*t.add(i & mask) };
                if e.key == key {
                    return Some(e);
                }
                if e.key == 0 {
                    break;
                }
                i += 1;
            }
        }
        None
    }
    /// Makes room for `more` names. A new table is at most half full: bodies look up names all the time, and at 70%
    /// that takes four probes more. Returns its memory if it is new.
    pub fn reserve(&mut self, more: usize) -> (*mut u8, usize) {
        self.n += more;
        let old = (self.slots, self.mask);
        if self.n * 3 <= (self.mask + 1) * 2 {
            return (std::ptr::null_mut(), 0);
        }
        let c = (self.n * 2).next_power_of_two();
        (self.slots, self.mask) = (reserve(c * std::mem::size_of::<NameSlot>()) as *mut NameSlot, c - 1);
        for i in 0..=old.1 {
            let e = unsafe { *old.0.add(i) };
            if e.key != 0 {
                unsafe {
                    *self.slots.add(self.find((e.key >> 32) as u32, e.key as u32 - 1)) = e;
                }
            }
        }
        (self.slots as *mut u8, c * std::mem::size_of::<NameSlot>())
    }
    #[inline]
    pub fn home(key: u64, sym: u32) -> usize {
        (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 24) as usize ^ sym as usize
    }
    #[inline]
    fn key(&self, i: usize) -> &AtomicU64 {
        unsafe { AtomicU64::from_ptr(&raw mut (*self.slots.add(i)).key) }
    }
    #[inline]
    fn find(&self, owner: u32, sym: u32) -> usize {
        let key = (owner as u64) << 32 | (sym as u64 + 1);
        let mut i = Self::home(key, sym);
        loop {
            let e = self.key(i & self.mask).load(Relaxed);
            if e == key || e == 0 {
                return i & self.mask;
            }
            i += 1;
        }
    }
    /// What is not there has an entry of its own, not the free slot where the search ended: another thread may just be
    /// entering another name there.
    #[inline]
    pub fn get(&self, owner: u32, sym: u32) -> &NameSlot {
        static NONE: NameSlot = NameSlot { key: 0, ty: 0, tvis: 0, val: 0, vvis: 0 };
        let i = self.find(owner, sym);
        if self.key(i).load(Relaxed) == (owner as u64) << 32 | (sym as u64 + 1) {
            return unsafe { &*self.slots.add(i) };
        }
        if self.old.is_empty() {
            &NONE
        } else {
            self.older(owner, sym).unwrap_or(&NONE)
        }
    }
    /// The entry of a name, to change it. Adds the name if it is new.
    #[inline]
    pub fn at(&self, owner: u32, sym: u32) -> Entry<'_> {
        let key = (owner as u64) << 32 | (sym as u64 + 1);
        loop {
            let i = self.find(owner, sym);
            if self.key(i).load(Relaxed) == key || self.key(i).compare_exchange(0, key, Relaxed, Relaxed).is_ok() {
                return Entry(unsafe { &*(self.slots.add(i) as *const [AtomicU64; 3]) });
            }
        }
    }
    pub fn set(&self, owner: u32, sym: u32, ns: usize, x: Def) {
        self.at(owner, sym).0[1 + ns].store(x as u64, Relaxed);
    }
}
/// A `NameSlot` that several threads may write: key, then what the name stands for as type (`ns` 0) and value (1).
/// These are a definition, and above it its visibility or, for `IMPORT`, how many imports may still define the name.
#[derive(Clone, Copy)]
pub struct Entry<'a>(&'a [AtomicU64; 3]);
impl Entry<'_> {
    #[inline]
    pub fn get(self, ns: usize) -> Def {
        self.0[1 + ns].load(Relaxed) as Def
    }
    /// Replaces the word `w` by `f(w)`, or leaves it: false.
    #[inline]
    fn update(self, ns: usize, f: impl Fn(u64) -> Option<u64>) -> bool {
        let e = &self.0[1 + ns];
        let mut w = e.load(Relaxed);
        loop {
            let Some(new) = f(w) else { return false };
            match e.compare_exchange(w, new, Relaxed, Relaxed) {
                Ok(_) => return true,
                Err(x) => w = x,
            }
        }
    }
    /// Enters a definition; false if there is one already.
    #[inline]
    pub fn define(self, ns: usize, x: Def, vis: u32) -> bool {
        self.update(ns, |w| {
            if w == 0 || dk(w as u32) == d::IMPORT {
                Some(x as u64 | (vis as u64) << 32)
            } else {
                None
            }
        })
    }
    /// Enters `x`, or makes it visible within `vis` too if it is there.
    pub fn widen(self, g: &G, ns: usize, x: Def, vis: u32) {
        self.update(ns, |w| {
            if w == 0 || g.is_visible(vis, (w >> 32) as u32) {
                Some(x as u64 | (vis as u64) << 32)
            } else {
                None
            }
        });
    }
    /// Another definition for the same name.
    pub fn mean(self, ns: usize, x: Def) {
        self.update(ns, |w| Some(w >> 32 << 32 | x as u64));
    }
    /// Notes that an import may define the name.
    #[inline]
    pub fn hold(self, ns: usize) {
        self.update(ns, |w| {
            if w == 0 || dk(w as u32) == d::IMPORT {
                Some((w | mkdef(d::IMPORT, 0) as u64) + (1 << 32))
            } else {
                None
            }
        });
    }
    /// One of them does not.
    #[inline]
    pub fn release(self, ns: usize) {
        self.update(ns, |w| {
            if dk(w as u32) != d::IMPORT {
                None
            } else if w >> 32 == 1 {
                Some(0)
            } else {
                Some(w - (1 << 32))
            }
        });
    }
}

/// `at`: file and offset, if there is no token at the place.
pub struct CompileError {
    pub tok: u32,
    pub msg: String,
    pub at: Option<(&'static crate::load::File, usize)>,
}
#[cold]
pub fn fail(tok: u32, msg: impl Into<String>) -> ! {
    std::panic::resume_unwind(Box::new(CompileError { tok, msg: msg.into(), at: None }))
}

/// `f()`; what it says of token `from`, or the one before it, is said of `to()`.
pub fn moved<R>(from: u32, to: impl FnOnce() -> u32, f: impl FnOnce() -> R) -> R {
    guard(f).unwrap_or_else(|mut e| {
        if e.tok == from || e.tok + 1 == from {
            e.tok = to();
        }
        std::panic::resume_unwind(Box::new(e))
    })
}
/// Is this the error of a type without a layout, because of its size?
#[cold]
pub fn too_big(msg: &str) -> bool {
    msg.starts_with("values of t") && msg.contains("too big for the target")
        || msg.starts_with("unsupported: `") && msg.ends_with("a type of 2 GiB or more")
}
/// Runs `f`; an error comes back as one.
pub fn guard<R>(f: impl FnOnce() -> R) -> Result<R, CompileError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| match e.downcast::<CompileError>() {
        Ok(c) => *c,
        Err(e) => {
            let m = e
                .downcast_ref::<String>()
                .cloned()
                .or(e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            CompileError { tok: 0, msg: format!("internal compiler error: {m}"), at: None }
        }
    })
}

thread_local! {
    /// Does this thread generate code, so that it may know what opaque types are?
    static SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
thread_local! {
    /// `G::auto` took something for granted that `G::leaked` must look at. What `auto` said yes to provided that this
    /// holds too: only `Fx` knows how the closures of the body it reads are called.
    pub static LEFT: std::cell::RefCell<Vec<(u32, Ty)>> = const { std::cell::RefCell::new(vec![]) };
    pub static GRANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub fn shown() -> bool {
    SHOWN.get()
}
pub fn show(on: bool) -> bool {
    SHOWN.replace(on)
}
/// `f()`, for which opaque types are what is behind them if `on`.
pub fn showing<R>(on: bool, f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            show(self.0);
        }
    }
    let _back = Back(show(on || shown()));
    f()
}
use crate::fx::wide::is_wide;
impl G {
    #[inline]
    pub fn tok(&self, i: u32) -> u32 {
        unsafe { *self.toks.add(i as usize) }
    }
    #[inline]
    pub fn toks_at(&self, a: u32, b: u32) -> &[u32] {
        unsafe { std::slice::from_raw_parts(self.toks.add(a as usize), (b - a) as usize) }
    }
    pub fn name(&self, sym: u32) -> &str {
        if sym < s::NPRE {
            return PRE[sym as usize];
        }
        let l = self.lit(sym);
        let mut e = l.iter().position(|c| !c.is_ascii_alphanumeric() && *c != b'_').unwrap();
        if l[e] > 127 {
            e = crate::unicode::more(l);
            return std::str::from_utf8(&l[..e]).unwrap();
        }
        // Letters, digits and `_`.
        unsafe { std::str::from_utf8_unchecked(&l[..e]) }
    }

    // ---- types
    pub fn intern(&self, k: Tk) -> Ty {
        self.tymap.get(
            Bh.hash_one(k),
            |t| self.tys[t as usize] == k,
            || {
                let gp = match k {
                    Tk::Array(e, n) => (self.gp(e & BASE) | if n >= LEN { self.gp(n & BASE) } else { 0 }) & 225,
                    Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.gp(e & BASE) & 225,
                    // What `impl Trait` in the result of a fn is, is known late, as what a closure is.
                    Tk::FnDef(f, e) => self.gp(e & BASE) & 225 | ((self.fns[f as usize].opaques != 0) as u8) << 6,
                    Tk::Proj(i, e) => self.gp(e & BASE) & 193 | if self.opaque(i) { 33 } else { 32 },
                    Tk::Closure(_, e) => self.gp(e & BASE) & 161 | 64,
                    _ => 0,
                };
                self.new_ty(k, gp)
            },
        )
    }
    /// `[e; n]`, `n` a type that stands for the length.
    pub fn array(&self, e: Ty, n: Ty) -> Ty {
        self.intern(Tk::Array(e, self.len_of(n)))
    }
    pub fn len_of(&self, n: Ty) -> u32 {
        match self.tys[n as usize] {
            Tk::Val(_, lo, hi) if hi == 0 && lo < LEN => lo,
            _ => LEN | n,
        }
    }
    /// The type that stands for a length. One of 2^31 or more is always that: what needs a layout then fails, as the
    /// type is too large.
    pub fn len_ty(&self, n: u32) -> Ty {
        if n < LEN {
            self.val(t::USIZE, n as i64)
        } else {
            n & !LEN
        }
    }
    /// `i128` and `u128`: two types for the halves.
    pub fn val128(&self, ty: Ty, v: u128) -> Ty {
        let (a, b) = (self.val(t::U64, v as i64), self.val(t::U64, (v >> 64) as i64));
        self.intern(Tk::Val(ty, a, b))
    }
    /// The number that `Tk::Val` of another type than these stands for.
    pub fn num(&self, t: Ty) -> i64 {
        let Tk::Val(_, lo, hi) = self.tys[t as usize] else {
            fail(0, "a constant argument without a value")
        };
        lo as i64 | (hi as i64) << 32
    }
    pub fn val(&self, ty: Ty, v: i64) -> Ty {
        self.intern(Tk::Val(ty, v as u32, (v >> 32) as u32))
    }
    /// A length in the IR, whose types are in `lt`.
    #[inline]
    /// How many elements of `z` bytes: none if they take no memory and are too many to count.
    pub fn flen(&self, lt: &[Ty], n: u32, z: u32) -> u32 {
        if n < LEN {
            n
        } else {
            let n = self.len_of(res(self, lt, n & !LEN));
            if n >= LEN {
                if z == 0 {
                    return 0;
                }
                fail(0, "unsupported: an array of 2^31 or more elements in memory");
            }
            n
        }
    }
    /// The length `n` of an array whose elements take no memory, or are few enough to be looked at.
    pub fn count(&self, n: u32) -> u64 {
        if n < LEN {
            n as u64
        } else {
            self.num(n & !LEN) as u64
        }
    }
    /// Several threads may be here: elements of `tys`, `lay` and `gp` are claimed first and published by `tymap`.
    fn new_ty(&self, k: Tk, gp: u8) -> Ty {
        let t = self.tys.extend(&[k]);
        if t >= LOCAL - 1 {
            fail(0, "too many types");
        }
        self.set_ty(t, k, gp);
        t
    }
    /// The type of struct or enum `a`, whose number is `t`.
    pub fn new_adt(&self, t: Ty, a: u32, is_enum: bool, vis: u32) {
        let k = if is_enum { Tk::Enum(a) } else { Tk::Struct(a) };
        self.tys.set(t as usize, k);
        self.set_ty(t, k, (!self.open(vis) as u8) << 7);
    }
    fn set_ty(&self, t: Ty, k: Tk, gp: u8) {
        self.lay.publish(
            t as usize,
            match k {
                Tk::FnPtr(_, _) => Layout { size: self.pw, lg: self.pk & 3, kind: self.pk }.pack(),
                _ => UNSET.pack(),
            },
        );
        self.set_gp(t, gp);
    }
    /// Patterns must look `sym` up from now on. Racing workers write the same.
    #[inline]
    pub fn mark(&self, sym: u32, bit: u8) {
        unsafe {
            AtomicU8::from_ptr(self.patsym.spot(sym as usize)).fetch_or(bit, Relaxed);
        }
    }
    pub fn unmark(&self, sym: u32, bit: u8) {
        unsafe {
            AtomicU8::from_ptr(self.patsym.spot(sym as usize)).fetch_and(!bit, Relaxed);
        }
    }
    #[inline]
    pub fn gp(&self, t: Ty) -> u8 {
        unsafe { AtomicU8::from_ptr(self.gp.spot(t as usize)).load(Relaxed) }
    }
    fn set_gp(&self, t: Ty, b: u8) {
        unsafe { AtomicU8::from_ptr(self.gp.spot(t as usize)).store(b, Relaxed) }
    }
    /// Does a generic parameter occur in this (global) type?
    #[inline]
    pub fn hasp(&self, t: Ty) -> bool {
        self.gp(t & BASE) & 1 != 0
    }
    /// Neither a parameter nor a closure occurs in it: the layout can be computed while bodies are checked.
    #[inline]
    pub fn plain(&self, t: Ty) -> bool {
        self.gp(t & BASE) & 65 == 0
    }
    /// Forgets what the walk of tokens `l` has put into lists: they are lexed again and will be elsewhere. Only that
    /// walk (`Collect` without `x`) sees a wrong cut. All else it finds is in its `Chunk`s, which are thrown away:
    /// names, exports, `#[path]`, the files of `mod x;`. Those are read, and `files.late`, `files.dirs`, `vispaths`,
    /// `bare`, `exports` are filled, once the cuts are right; `lifes`, `lifeq`, `lates`, `noisy`, `dynuse` come from
    /// later passes. Flags (`unions`, `packed`, `syms.macs`) may be set for nothing: they only make us look. A file of
    /// `mod x;` goes the same way, one out of a macro or of `include!` is never cut.
    #[cold]
    pub fn unnote(&self, l: std::ops::Range<u32>) {
        self.dflts.lock().unwrap().retain(|q| !l.contains(q));
        self.tests.lock().unwrap().retain(|x| !l.contains(&x.0));
        self.libs.lock().unwrap().retain(|x| !l.contains(&x.0));
        self.mac.needs.lock().unwrap().retain(|x| !l.contains(&x.0));
        self.definers.lock().unwrap().retain(|q| !l.contains(q));
        self.weaks.lock().unwrap().retain(|q| !l.contains(q));
        self.marks.lock().unwrap().retain(|x| !l.contains(&x.0));
    }
    /// Does an associated type occur in this (global) type?
    #[inline]
    pub fn hasj(&self, t: Ty) -> bool {
        self.gp(t & BASE) & 32 != 0
    }
    /// May `subst` change this (global) type?
    #[inline]
    pub fn hasv(&self, t: Ty) -> bool {
        self.gp(t & BASE) & 33 != 0
    }
    /// Is this (global, pointer-free) type a tuple of, or a generic type applied to exactly the parameters `0..n`, as
    /// `Self` is in most impls? Substituting its arguments then changes nothing.
    #[inline]
    pub fn canon(&self, t: Ty) -> bool {
        debug_assert!(t & !BASE == 0);
        self.gp(t) & 2 != 0
    }
    pub fn intern_tuple(&self, l: &[Ty]) -> Ty {
        self.intern_list(NONE, l)
    }
    pub fn intern_app(&self, adt: u32, l: &[Ty]) -> Ty {
        self.intern_list(adt, l)
    }
    /// Tuple (`adt == NONE`) or applied generic type.
    fn intern_list(&self, adt: u32, l: &[Ty]) -> Ty {
        let mut h = mix(adt as u64 ^ 0x243f_6a88_85a3_08d3, 0x9E37_79B9_7F4A_7C15);
        for x in l {
            h = mix(h ^ *x as u64 ^ 0x5bd1, 0x9E37_79B9_7F4A_7C15);
        }
        self.tymap.get(
            h,
            |t| match self.tys[t as usize] {
                Tk::Tuple(a, n) if adt == NONE => same(self.tylist.slice(a as usize, n as usize), l),
                Tk::App(d, a, n) if d == adt => same(self.tylist.slice(a as usize, n as usize), l),
                _ => false,
            },
            || {
                let a = self.tylist.extend(l);
                let canon = !l.is_empty() && l.iter().enumerate().all(|(i, t)| *t == t::PARAM0 + i as u32);
                let gp = l.iter().fold(0, |a, t| a | self.gp(t & BASE) & 225)
                    | (canon as u8) << 1
                    | if adt != NONE {
                        self.gp(self.adts[adt as usize].ty) & 192
                    } else {
                        0
                    };
                self.new_ty(
                    if adt == NONE {
                        Tk::Tuple(a, l.len() as u32)
                    } else {
                        Tk::App(adt, a, l.len() as u32)
                    },
                    gp,
                )
            },
        )
    }
    /// Re-applies pointer levels to a base type.
    pub fn remod(&self, mut b: Ty, ms: u32) -> Ty {
        if ms & 7 != 0 {
            b = self.ptr_to(b, ms & 7);
        }
        if ms >> 3 != 0 {
            b = self.ptr_to(b, ms >> 3);
        }
        b
    }
    /// Has `t` only types of the crates this one uses in it? The impls of their traits for it are theirs too, and there
    /// from the start.
    #[cold]
    fn of_base(&self, t: Ty) -> bool {
        let list = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize).iter().all(|t| self.of_base(*t));
        match self.tys[(t & BASE) as usize] {
            Tk::Prim => true,
            Tk::Struct(a) | Tk::Enum(a) => a < self.base.adts,
            Tk::App(a, s, n) => a < self.base.adts && list(s, n),
            Tk::Tuple(s, n) => list(s, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.of_base(e),
            _ => false,
        }
    }
    /// Is that a type of a trait like `Pointee`, which does not wait for impls?
    #[cold]
    fn metadata(&self, it: u32) -> bool {
        self.innate(self.atys[it as usize].tr).is_some()
    }
    /// Replaces generic parameters by `args`, and associated types that are then known.
    pub fn subst(&self, t: Ty, args: &[Ty]) -> Ty {
        if !self.hasv(t) {
            return t;
        }
        let r = match self.tys[(t & BASE) as usize] {
            Tk::Param(i) => args[i as usize],
            Tk::Array(e, n) => {
                let e = self.subst(e, args);
                if n < LEN {
                    self.intern(Tk::Array(e, n))
                } else {
                    self.array(e, self.subst(n & !LEN, args))
                }
            }
            Tk::Slice(e) => self.intern(Tk::Slice(self.subst(e, args))),
            Tk::Ptr(e) => self.intern(Tk::Ptr(self.subst(e, args))),
            Tk::FnDef(f, e) => self.intern(Tk::FnDef(f, self.subst(e, args))),
            Tk::FnPtr(o, m) => {
                let e = self.subst(o, args);
                self.intern(Tk::FnPtr(e, if m == 0 { 0 } else { self.mark_with(m, o, e, NONE) }))
            }
            Tk::Dyn(d, o, m) => {
                let e = self.subst(o, args);
                self.intern(Tk::Dyn(d, e, if m == 0 { 0 } else { self.mark_with(m, o, e, d) }))
            }
            Tk::Closure(c, e) => self.intern(Tk::Closure(c, self.subst(e, args))),
            Tk::Tuple(a, n) => self.intern_tuple(&Few::new(a, n, |i| self.subst(self.tylist[i as usize], args))),
            Tk::App(d, a, n) => self.intern_app(d, &Few::new(a, n, |i| self.subst(self.tylist[i as usize], args))),
            Tk::Proj(it, a) => {
                let a = self.subst(a, args);
                if self.opaque(it) {
                    if shown() {
                        self.reveal(it, a)
                    } else {
                        self.intern(Tk::Proj(it, a))
                    }
                } else if self.hasp(a)
                    || *self.ready == 1 && self.hasj(a)
                    || *self.ready == 0 && !self.metadata(it) && !(it < self.base.atys && self.of_base(a))
                {
                    self.intern(Tk::Proj(it, a))
                } else {
                    self.proj(it, a)
                }
            }
            _ => t & BASE,
        };
        self.remod(r, mods(t))
    }
    /// `t` with `to` for `from`.
    #[cold]
    pub fn swap(&self, t: Ty, from: Ty, to: Ty) -> Ty {
        let on = |t: Ty| self.swap(t, from, to);
        if t & BASE == from {
            return self.remod(to, mods(t));
        }
        let r = match self.tys[(t & BASE) as usize] {
            Tk::Array(e, n) => self.intern(Tk::Array(on(e), n)),
            Tk::Slice(e) => self.intern(Tk::Slice(on(e))),
            Tk::Ptr(e) => self.intern(Tk::Ptr(on(e))),
            Tk::FnDef(f, e) => self.intern(Tk::FnDef(f, on(e))),
            Tk::FnPtr(e, m) => self.intern(Tk::FnPtr(on(e), m)),
            Tk::Dyn(d, e, m) => self.intern(Tk::Dyn(d, on(e), m)),
            Tk::Proj(it, a) => self.intern(Tk::Proj(it, on(a))),
            Tk::Tuple(a, n) => self.intern_tuple(&Few::new(a, n, |i| on(self.tylist[i as usize]))),
            Tk::App(d, a, n) => self.intern_app(d, &Few::new(a, n, |i| on(self.tylist[i as usize]))),
            _ => return t,
        };
        self.remod(r, mods(t))
    }
    /// The instance of generic fn `f` for the tuple type `args`.
    pub fn instance(&self, f: u32, args: Ty, depth: u32) -> u32 {
        let i = self.instmap.get(
            mix((f as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15),
            |i| {
                let x = &self.insts[i as usize];
                (x.f, x.args) == (f, args)
            },
            || self.push_inst(f, args, depth),
        );
        let i = if i < self.base.insts && self.insts[i as usize].depth & (crate::pre::LAX | crate::pre::STRICT) != 0
            || self.twins()
        {
            self.twin(i)
        } else {
            i
        };
        let i = if !self.old.odd.is_empty() && crate::pre::quiet() {
            self.odd_one(i, depth)
        } else {
            i
        };
        if i < self.base.insts && self.unfit(i) {
            self.again(i, depth)
        } else {
            i
        }
    }
    /// Its number, if there is one.
    pub fn peek(&self, f: u32, args: Ty) -> Option<u32> {
        self.instmap
            .find(mix((f as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15), |i| {
                let x = &self.insts[i as usize];
                (x.f, x.args) == (f, args)
            })
    }
    pub fn push_inst(&self, f: u32, args: Ty, depth: u32) -> u32 {
        if depth > 128 && depth > self.limits_all() {
            self.halt.store(true, Relaxed);
            fail(self.ftok(f), "reached the recursion limit while instantiating a generic function");
        }
        let x = self.insts.alloc(1);
        // `depth` is left alone until the end: another worker may be waiting for it.
        let i = unsafe {
            (&raw mut (*x).f).write(f);
            (&raw mut (*x).args).write(args);
            x.offset_from(self.insts.raw())
        };
        self.inst_depth(i as usize).store(depth + 1, Release);
        let n = i as usize - self.base.insts as usize;
        if n >= 1 << 14 && n.is_power_of_two() {
            self.exploding(n);
        }
        i as u32
    }
    /// Endless recursion that branches fills the memory long before it is deep. It is there if one fn makes up much of
    /// the instances and its arguments are in each other, level after level.
    #[cold]
    #[inline(never)]
    fn exploding(&self, n: usize) {
        if self.mac.limit.load(Relaxed) > 128 {
            return;
        }
        let at = self.base.insts as usize;
        let all = || {
            (at..at + n)
                .filter(|i| self.inst_depth(*i).load(Acquire) != 0)
                .map(|i| &self.insts[i])
                .filter(|x| x.f >= NBF)
        };
        let mut by: HashMap<u32, usize, Bh> = Default::default();
        for x in all() {
            *by.entry(x.f).or_default() += 1;
        }
        fn levels(g: &G, t: Ty, on: &HashSet<Ty>, memo: &mut HashMap<Ty, u32>) -> u32 {
            let t = t & BASE;
            if t < t::NPRIM || t & LOCAL != 0 {
                return 0;
            }
            if let Some(n) = memo.get(&t) {
                return *n;
            }
            let below = match g.tys[t as usize] {
                Tk::Tuple(a, n) | Tk::App(_, a, n) => {
                    (a..a + n).map(|i| levels(g, g.tylist[i as usize], on, memo)).max().unwrap_or(0)
                }
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::Closure(_, e) | Tk::FnDef(_, e) | Tk::FnPtr(e, _) => {
                    levels(g, e, on, memo)
                }
                _ => 0,
            };
            let r = below + on.contains(&t) as u32;
            memo.insert(t, r);
            r
        }
        let mut by: Vec<_> = by.into_iter().filter(|x| x.1 >= n / 16).map(|x| x.0).collect();
        by.sort_unstable();
        for f in by {
            let l: Vec<Ty> = all().filter(|x| x.f == f).map(|x| x.args).collect();
            let on: HashSet<Ty> = l
                .iter()
                .flat_map(|a| self.tuple_of(*a).iter().map(|t| t & BASE))
                .filter(|t| *t >= t::NPRIM)
                .collect();
            let mut memo = HashMap::new();
            if l.iter().any(|a| levels(self, *a, &on, &mut memo) >= 8) {
                self.halt.store(true, Relaxed);
                fail(self.ftok(f), "reached the recursion limit while instantiating a generic function");
            }
        }
    }
    /// The depth of instance `i`, + 1: 0 until all of the instance is there. Only the list `insts` itself tells of it
    /// before.
    fn inst_depth(&self, i: usize) -> &AtomicU32 {
        unsafe { AtomicU32::from_ptr(&raw mut (*self.insts.spot(i)).depth) }
    }
    /// Instance `i < insts.len()`, which another thread may just be adding.
    pub fn inst_at(&self, i: usize) -> Instance {
        let d = loop {
            match self.inst_depth(i).load(Acquire) {
                0 => std::hint::spin_loop(),
                d => break d - 1,
            }
        };
        Instance { depth: d, ..self.insts[i] }
    }
    /// Where fn or closure `f` of an instance is defined.
    pub fn ftok(&self, f: u32) -> u32 {
        if f & CLOF != 0 {
            self.clos[(f & !CLOF) as usize].tok
        } else {
            self.fns[f as usize].sig
        }
    }
    pub fn tuple_of(&self, t: Ty) -> &[Ty] {
        match self.tys[t as usize] {
            Tk::Tuple(a, n) => self.tylist.slice(a as usize, n as usize),
            _ if t == t::UNIT => &[],
            _ => unreachable!(),
        }
    }
    /// See `Fx::plist`.
    fn plist(&self, l: &[Ty]) -> Ty {
        if l.is_empty() {
            t::UNIT
        } else {
            self.intern_tuple(l)
        }
    }
    /// Of a fn pointer: parameters, result, and is it `extern "C"`?
    pub fn ptr_sig(&self, l: Ty) -> (&[Ty], Ty, u8) {
        let l = self.tuple_of(l);
        let (n, m) = marks(l);
        (&l[..n], l[n], m)
    }
    /// For a call of a pointer to a C fn with signature `l`: what `cabi::callee` says. `rest`: the types of what is
    /// behind its parameters.
    pub fn ptr_csig(&self, l: Ty, rest: &[Ty]) -> Option<crate::cabi::CFn> {
        let (p, r, m) = self.ptr_sig(l);
        (m & 1 != 0)
            .then(|| ([p, rest].concat(), r, if m & 4 != 0 { p.len() as u32 } else { NONE }, self.win_abi(m as usize)))
    }
    /// Is there a `:` in the parameter at `q`?
    pub fn colon(&self, mut q: u32, end: u32) -> bool {
        while q < end {
            let t = self.tok(q);
            match t & 63 {
                k::COLON => return true,
                k::COMMA => return false,
                k::LP | k::LB | k::LC | k::NTO => q += t >> 6,
                k::LT => {
                    q = self.skip_angles(q);
                    continue;
                }
                _ => {}
            }
            q += 1;
        }
        false
    }
    /// Skips the name of an ABI. Is it C's? Else it is that of all fns.
    pub fn abi(&self, p: u32) -> (u32, bool) {
        let t = self.tok(p);
        // `$abi:literal`, `$abi:expr`.
        if t & 63 == k::NTO && self.tok(p + 1) & 63 == k::STR && t >> 6 == 2 {
            return (p + 3, self.abi(p + 1).1);
        }
        if t & 63 != k::STR {
            return (p, true);
        }
        let s = str_bytes(self.lit(t >> 6), 0);
        let (s, un) = match s.strip_suffix(b"-unwind") {
            Some(s) => (s, true),
            _ => (&s[..], false),
        };
        let x64 = self.target.arch == crate::target::Arch::X64;
        match s {
            b"C" | b"system" | b"cdecl" => {}
            b"efiapi" if !un && self.target.arch != crate::target::Arch::Wasm32 => {}
            b"sysv64" | b"win64" if x64 => {}
            b"custom" if !un && self.target.arch != crate::target::Arch::Wasm32 => self.customs.store(true, Relaxed),
            b"Rust" if !un => return (p + 1, false),
            // The arguments behind `self` are one tuple, passed like any other.
            b"rust-call" if !un => {
                self.needs(p, crate::mac::UNBOXED);
                return (p + 1, false);
            }
            // Of fns with a `link_name` that begins with `llvm.`, see `attr::llvm`.
            b"llvm-intrinsic" if !un => self.needs(p, crate::mac::LLVMI),
            b"unadjusted" if !un => self.needs(p, crate::mac::UNADJ),
            _ => self.no_abi(p),
        }
        (p + 1, true)
    }
    /// There is none for this target with the name at `p`.
    #[cold]
    fn no_abi(&self, p: u32) -> ! {
        let s = str_bytes(self.lit(self.tok(p) >> 6), 0);
        let s = String::from_utf8_lossy(&s);
        let x64 = self.target.arch == crate::target::Arch::X64;
        let feature = match &s[..] {
            "rust-cold" => "rust_cold_cc",
            "rust-preserve-none" => "rust_preserve_none_cc",
            "tail" => "rust_tail_cc",
            "vectorcall" | "vectorcall-unwind" if x64 => "abi_vectorcall",
            "x86-interrupt" if x64 => "abi_x86_interrupt",
            _ => "",
        };
        if feature != "" {
            fail(
                p,
                format!(
                    "{}the extern \"{s}\" ABI is experimental and subject to change",
                    if self.writes(feature) { "unsupported: " } else { "" }
                ),
            );
        }
        if FOREIGN.contains(&&s[..]) {
            fail(p, format!("\"{s}\" is not a supported ABI for the current target"));
        }
        fail(p, format!("invalid ABI: found `{s}`"))
    }
    /// Is the ABI with these marks, see `ABIS`, the calling convention of Windows on x86-64?
    pub fn win_abi(&self, m: usize) -> bool {
        m & !7 != 0
            && self.target.arch == crate::target::Arch::X64
            && matches!(ABIS[m >> 3], "efiapi" | "win64" | "win64-unwind")
    }
    /// `extern "custom"`: only assembly knows how to call it. Of the marks of a pointer.
    pub fn custom(m: usize) -> bool {
        m >> 3 == ABIS.len() - 1
    }
    /// For a call of `f`. Only one without parameters may be of this kind.
    pub fn no_custom(&self, f: &Func, p: u32) {
        if f.nparams == 0 && f.unsaf && f.ret == t::UNIT && Self::custom(self.fn_marks(f)) {
            fail(p, NOCALL);
        }
    }
    /// The same for the one at `p`, behind `extern`.
    #[inline]
    pub fn is_win(&self, p: u32) -> bool {
        self.target.arch == crate::target::Arch::X64
            && matches!(self.tok(p) & 63, k::STR | k::NTO)
            && self.win_abi(self.abi_no(p))
    }
    /// Is it an `extern "C-unwind"`?
    #[cold]
    pub fn lets_out(&self, mut q: u32) -> bool {
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        q != 0 && {
            let t = self.tok(q - 1);
            t & 63 == k::STR && str_bytes(self.lit(t >> 6), 0).ends_with(b"-unwind")
        }
    }
    /// 8 times the number in `ABIS` of the one at `p`, behind `extern`.
    #[cold]
    pub fn abi_no(&self, mut p: u32) -> usize {
        if self.tok(p) & 63 == k::NTO {
            p += 1;
        }
        if self.tok(p) & 63 != k::STR {
            return 0;
        }
        let s = str_bytes(self.lit(self.tok(p) >> 6), 0);
        8 * ABIS.iter().position(|x| x.as_bytes() == &s[..]).unwrap_or(0)
    }
    /// What `marks` has for a pointer to `f`.
    pub fn fn_marks(&self, f: &Func) -> usize {
        f.cabi as usize + 2 * f.unsaf as usize + 4 * f.vari as usize + if f.cabi { self.fn_abi(f) } else { 0 }
    }
    #[cold]
    fn fn_abi(&self, f: &Func) -> usize {
        let mut q = f.sig;
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        if q == 0 {
            return 0;
        }
        let mut p = q - 1;
        if self.tok(p) & 63 == k::NTC {
            p -= 1;
        }
        if self.tok(p) == kw(s::EXTERN) || f.body != 0 && self.tok(p) & 63 != k::STR {
            return 0;
        }
        // In a block: that has it.
        if self.tok(p) & 63 != k::STR {
            let mut n = 0;
            loop {
                match self.tok(p) & 63 {
                    k::RC => n += 1,
                    k::LC if n == 0 => break,
                    k::LC => n -= 1,
                    _ => {}
                }
                if p == 0 {
                    return 0;
                }
                p -= 1;
            }
            p -= 1;
            if self.tok(p) & 63 == k::NTC {
                p -= 1;
            }
        }
        self.abi_no(p)
    }
    /// Is the fn whose name or parameters are at `q` an `extern "rust-call"`?
    #[cold]
    #[inline(never)]
    pub fn rust_call(&self, mut q: u32) -> bool {
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        q != 0 && {
            let t = self.tok(q - 1);
            t & 63 == k::STR && str_bytes(self.lit(t >> 6), 0) == b"rust-call"[..]
        }
    }
    /// `#[rustc_legacy_const_generics(..)]` of the fn with signature `q`: which arguments of a call are its constants.
    #[cold]
    #[inline(never)]
    pub fn legacy(&self, mut q: u32) -> Option<Vec<usize>> {
        while !matches!(self.tok(q) & 63, k::RC | k::SEMI) && q > 0 {
            if self.tok(q) & 63 == k::IDENT && self.name(self.tok(q) >> 6) == "rustc_legacy_const_generics" {
                let mut l = vec![];
                for q in q + 2..q + 1 + (self.tok(q + 1) >> 6) {
                    if self.tok(q) != k::COMMA {
                        l.push((self.tok(q) >> 6) as usize);
                    }
                }
                return Some(l);
            }
            q -= 1;
        }
        None
    }
    /// Is `t`, or what it refers to, a fn or a pointer to one by the convention of C, which has the `Fn` traits all the
    /// same?
    pub fn is_c(&self, t: Ty) -> bool {
        match self.tys[t as usize] {
            Tk::FnPtr(l, _) => self.ptr_sig(l).2 & 1 != 0,
            Tk::FnDef(f, _) => self.fns[f as usize].cabi,
            _ => false,
        }
    }
    /// How a value of concrete type `t` can be called through the `Fn` traits, which safe fns without `...` have: (kind
    /// as in `Clo`, parameters, result).
    pub fn callable(&self, t: Ty) -> Option<(u8, Ty, Ty)> {
        if mods(t) != 0 {
            let (k, i) = self.deref(t);
            let (c, p, r) = self.callable(i)?;
            return match k {
                REF if c == 3 => Some((3, p, r)),
                MUTREF if c >= 2 => Some((2, p, r)),
                _ => None,
            };
        }
        match self.tys[t as usize] {
            Tk::FnPtr(l, _) => {
                let (p, r, m) = self.ptr_sig(l);
                if m & 6 != 0 || self.no_size(r) {
                    return None;
                }
                Some((3, self.plist(p), r))
            }
            Tk::FnDef(f, a) => {
                let f = &self.fns[f as usize];
                if f.unsaf || f.vari {
                    return None;
                }
                let a = self.tuple_of(a);
                let l: Vec<Ty> = self
                    .tylist
                    .slice(f.params as usize, f.nparams as usize)
                    .iter()
                    .map(|t| self.subst(*t, a))
                    .collect();
                Some((3, self.plist(&l), self.subst(f.ret, a)))
            }
            Tk::Closure(c, _) if self.clos[c as usize].kind >= CORO => None,
            Tk::Closure(c, a) => {
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                Some((c.kind, self.subst(c.params, a), self.subst(c.ret, a)))
            }
            Tk::Dyn(..) => self.dyn_call(t),
            Tk::App(..) if self.is_box(t) => self.callable(self.boxed(t)),
            _ => None,
        }
    }
    /// Does a call of a value of type `t` also drop it?
    pub fn consumed(&self, t: Ty) -> bool {
        self.eaten(t) || self.lends(t)
    }
    /// Is that so because it can only be called once?
    pub fn eaten(&self, t: Ty) -> bool {
        mods(t) == 0
            && match self.tys[t as usize] {
                Tk::Closure(c, _) => self.clos[c as usize].kind == 1,
                Tk::App(..) if self.is_box(t) => self.callable(t).is_none_or(|x| x.0 == 1),
                Tk::App(..) | Tk::Struct(_) | Tk::Enum(_) => true,
                _ => false,
            }
    }
    /// Or because its future takes it along?
    pub fn lends(&self, t: Ty) -> bool {
        mods(t) == 0
            && match self.tys[t as usize] {
                Tk::Closure(c, _) => self.clos[c as usize].lends != 0,
                Tk::App(..) => self.is_box(t) && self.lends(self.boxed(t)),
                _ => false,
            }
    }
    /// The closure that future `t` may have to keep, and where: behind the address where it was when it was called.
    pub fn room(&self, t: Ty) -> Option<(Ty, u32)> {
        let (c, Tk::Closure(_, a)) = (self.coro(t)?.0, self.tys[t as usize]) else {
            unreachable!()
        };
        let c = self.clos[c as usize].lends;
        if c == 0 {
            return None;
        }
        let t = self.intern(Tk::Closure(c - 1, a));
        Some((t, up(self.pw as u64, self.layout(t).lg) as u32))
    }
    /// The code of a fn item or closure type without captures: `Reloc::target`.
    pub fn code_of(&self, t: Ty, depth: u32) -> u32 {
        match self.tys[t as usize] {
            Tk::FnDef(f, _) if self.fns[f as usize].np == 0 => self.plain_fn(f),
            Tk::FnDef(f, a) if self.fns[f as usize].of_trait().is_some() => match self.resolve(f, a, depth) {
                Ok(f) => self.plain_fn(f),
                Err(i) => RINST | i,
            },
            Tk::FnDef(f, a) => RINST | self.instance(f, a, depth),
            Tk::Closure(c, a) => RINST | self.instance(CLOF | c, a, depth),
            _ => unreachable!(),
        }
    }
    /// The object that stands for the code `target`.
    pub fn fn_obj(&self, target: u32) -> u32 {
        let target = self.as_named(target);
        if self.base.objs > 1 {
            if let Some(o) = self.made([crate::pre::CODE, target, 0, 0]) {
                return o;
            }
        }
        let mut l = self.fnobjs.lock().unwrap();
        let (l, m) = &mut *l;
        // Those from an image are not in the map yet.
        if m.len() != l.len() {
            m.extend(l.iter().map(|x| (x.1, x.0)));
        }
        if let Some(x) = m.get(&target) {
            return *x;
        }
        let o = self.new_obj(Obj {
            unset: vec![],
            bytes: vec![],
            relocs: vec![],
            align: self.pw,
            cst: false,
            own: NONE,
            var: false,
            val: false,
        });
        l.push((o, target));
        m.insert(target, o);
        o
    }
    // ---- drop
    /// Does dropping a value of type `t` do anything? 0 no, 1 that depends on parameters, 2 yes. Closures in it must be
    /// finished.
    #[inline]
    pub fn nd(&self, t: Ty) -> u8 {
        if mods(t) != 0 || t < t::NPRIM {
            return 0;
        }
        match unsafe { AtomicU8::from_ptr(self.nds.spot(t as usize)).load(Relaxed) } & 3 {
            0 => self.find_nd(t),
            x => x - 1,
        }
    }
    #[inline]
    pub fn needs_drop(&self, t: Ty) -> bool {
        self.nd(t) == 2
    }
    /// The same while bodies are read: what a closure in `t` returns or holds may be an `impl Trait`, which counts as
    /// if it did something, as in rustc.
    pub fn drops_now(&self, t: Ty) -> bool {
        match self.nd(t) {
            0 => false,
            1 => !self.hasp(t),
            _ => true,
        }
    }
    #[inline(never)]
    fn find_nd(&self, t: Ty) -> u8 {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        if DEPTH.get() > 200 {
            if let Tk::Closure(..) = self.tys[t as usize] {
                endless_closure(self, &[t]);
            }
            fail(
                self.adt(t).map_or(0, |a| crate::attr::head_of(self, a.tok - 1)),
                format!("recursive type `{}` has infinite size", self.tyname(t)),
            );
        }
        let level = Nest::on(&DEPTH);
        let r = if !*self.dr {
            0
        } else {
            match self.tys[t as usize] {
                Tk::Param(_) | Tk::Proj(..) => 1,
                Tk::Dyn(..) => 2,
                Tk::Array(e, n) => {
                    if n == 0 {
                        0
                    } else {
                        self.nd(e)
                    }
                }
                Tk::Slice(e) => self.nd(e),
                Tk::App(a, ..) if a == self.lang[La::MANUALLY as usize] => 0,
                Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].drop != 0 => 2,
                Tk::App(a, ..) if a == self.lang[La::MAYBE_UNINIT as usize] => 0,
                _ => self.drop_fields(t).iter().map(|x| self.nd(x.2)).max().unwrap_or(0),
            }
        };
        drop(level);
        // A closure may hold an opaque type, which is known only later.
        if r != 1 || self.hasp(t) {
            unsafe {
                AtomicU8::from_ptr(self.nds.spot(t as usize)).fetch_or(r + 1, Relaxed);
            }
        }
        r
    }
    /// Does it depend on an associated type if dropping a value of the generic type `t` does anything, as that of
    /// `Peekable<I>` with an `I::Item`? What the arguments need does not tell then.
    #[cold]
    pub fn nd_items(&self, t: Ty, seen: &mut Vec<Ty>) -> bool {
        if self.nd(t) != 1 || seen.contains(&t) {
            return false;
        }
        seen.push(t);
        match self.tys[t as usize] {
            Tk::Proj(..) => true,
            Tk::Param(_) => false,
            Tk::Array(e, _) | Tk::Slice(e) => self.nd_items(e, seen),
            _ => self.drop_fields(t).iter().any(|x| self.nd_items(x.2, seen)),
        }
    }
    /// `f()`, which says something about type `t`, kept in the two bits of `nds` from `at` on; not while impls are
    /// read, nor what a closure or a parameter may change.
    fn once(&self, t: Ty, at: u8, f: impl FnOnce() -> bool) -> bool {
        let x = unsafe { AtomicU8::from_ptr(self.nds.spot(t as usize)) };
        match x.load(Relaxed) >> at & 3 {
            0 => {}
            n => return n == 2,
        }
        let r = f();
        if *self.ready >= 3 && !self.hasp(t) && !self.hasc(t) {
            x.fetch_or((1 + r as u8) << at, Relaxed);
        }
        r
    }
    /// The extern type that `t` ends in, if nobody can tell where its last field is: it ends in an extern type and is
    /// not the first.
    #[cold]
    pub fn thin_end(&self, t: Ty) -> Option<Ty> {
        if mods(t) != 0 || t < t::NPRIM || self.tail(t) != THIN_TAIL {
            return None;
        }
        let (i, mut e) = self.all_fields(t).last().map(|x| (x.1, x.2))?;
        if self.field_off(t, i) == 0 {
            return None;
        }
        while let Some(x) = self.all_fields(e).last() {
            e = x.2;
        }
        Some(e)
    }
    /// The value of `op::SIZEOF`: `what` it asks about `t`, as in `intr`.
    pub fn about(&self, what: u32, t: Ty) -> i64 {
        match what as u8 {
            intr::ALIGN | intr::UNIT => {
                let e = if mods(t) != 0 {
                    t
                } else if t == t::STR {
                    t::U8
                } else if let Tk::Slice(e) = self.tys[t as usize] {
                    e
                } else {
                    t
                };
                let y = self.layout(e);
                if what == intr::ALIGN as u32 {
                    y.align() as i64
                } else {
                    y.size as i64
                }
            }
            intr::PER => {
                if self.no_size(t) {
                    self.about(intr::UNIT as u32, self.end_of(t))
                } else {
                    0
                }
            }
            intr::FIXED => {
                if t == t::STR || matches!(self.tys[(t & BASE) as usize], Tk::Slice(_)) && mods(t) == 0 {
                    0
                } else {
                    self.layout(t).size as i64
                }
            }
            intr::ULEN => {
                let l = self.tuple_of(t);
                if let (Tk::Array(_, n), true) = {
                    let (t, u) = self.unsized_end(l[0], l[1]);
                    (if mods(t) == 0 { self.tys[t as usize] } else { Tk::Prim }, !self.is_dyn(u))
                } {
                    n as i64
                } else {
                    -1
                }
            }
            intr::UPCAST => {
                let l = self.tuple_of(t);
                self.up_slot(l[0], l[1]) as i64 * self.pw as i64
            }
            intr::NAME => self.name_obj(t).1 as i64,
            intr::CONSTS => 0,
            intr::VARIANTS => self.adt(t).map_or(0, |a| if a.is_enum() { a.nvariants as i64 } else { 0 }),
            intr::OFLOW => 0,
            intr::UB => (self.ub != crate::pre::quiet()) as i64,
            intr::LANES => self.lanes(t),
            intr::THIN => self.thin_end(t).is_some() as i64,
            intr::ISDYN => (mods(t) == 0 && self.tail(t) == DYN_TAIL) as i64,
            intr::NEEDS_DROP => (if *self.dr { self.needs_drop(t) } else { self.has_glue(t) }) as i64,
            _ => {
                if mods(t) == 0 && matches!(self.tys[t as usize], Tk::Array(..)) {
                    self.big_size(t) as i64
                } else {
                    self.layout(t).size as i64
                }
            }
        }
    }
    /// The element of a vector, a type with `repr(simd)`, and how many it has.
    #[cold]
    pub fn vector(&self, t: Ty) -> Option<(Ty, u32)> {
        let a = self
            .adt(t)
            .filter(|a| a.repr & attr::SIMD != 0 && !a.is_enum() && a.nfields != 0)?;
        let l = if let Tk::App(_, s, n) = self.tys[t as usize] {
            self.tylist.slice(s as usize, n as usize)
        } else {
            &[]
        };
        let f = self.subst(self.fields[a.f0 as usize].ty, l);
        if let Tk::Array(e, n) = self.tys[(f & BASE) as usize] {
            Some((e, self.count(n) as u32))
        } else {
            None
        }
    }
    /// What `lanes_of` in lib/simd.rs says of `t`.
    #[cold]
    fn lanes(&self, t: Ty) -> i64 {
        let (e, n) = self.vector(t).unwrap_or((t, 1));
        let k = self.layout(e).kind;
        let to = if mods(e) != 0 {
            self.layout(self.deref(e).1).size
        } else {
            0
        };
        (if e == t::F16 {
            9
        } else {
            (k & 7) | if k & FL != 0 { 8 } else { 0 }
        }) as i64
            | (n as i64) << 8
            | (to as i64) << 32
    }
    /// The size of array `t`, which may be too big for `Layout`: then only its size may be asked for.
    #[cold]
    pub fn big_size(&self, t: Ty) -> u64 {
        match self.tys[(t & BASE) as usize] {
            Tk::Array(e, n) if mods(t) == 0 => {
                let z = self.big_size(e).saturating_mul(self.count(n));
                if z >= (if self.pw == 8 { 1 << 61 } else { 1 << 31 }) {
                    fail(0, format!("values of the type `{}` are too big for the target architecture", self.tyname(t)));
                }
                z
            }
            _ => self.layout(t).size as u64,
        }
    }
    /// `t` is bigger than `Layout` can tell: for rustc, too, if it has 2^61 bytes. What is in it tells that of itself
    /// first.
    #[cold]
    fn too_big(&self, t: Ty) -> ! {
        fn size(g: &G, t: Ty, known: &mut HashMap<Ty, u64>) -> u64 {
            if let Some(n) = known.get(&t) {
                return *n;
            }
            let n = match g.tys[(t & BASE) as usize] {
                _ if mods(t) != 0 => 8,
                Tk::Array(e, n) => size(g, e, known).saturating_mul(g.count(n)),
                Tk::App(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::Tuple(..) | Tk::Closure(..) => g
                    .parts(t, |_| true)
                    .chunk_by(|a, b| a.0 == b.0)
                    .map(|l| l.iter().fold(0, |n: u64, f| n.saturating_add(size(g, f.2, known))))
                    .max()
                    .unwrap_or(0),
                _ => g.layout(t).size as u64,
            };
            if n >= (if g.pw == 8 { 1 << 61 } else { 1 << 31 }) {
                fail(0, format!("values of the type `{}` are too big for the target architecture", g.tyname(t)));
            }
            known.insert(t, n);
            n
        }
        size(self, t, &mut HashMap::default());
        fail(0, format!("unsupported: `{}`, a type of 2 GiB or more", self.tyname(t)))
    }
    #[cold]
    pub fn unlike(&self, a: Ty, b: Ty) -> String {
        format!(
            "cannot transmute between types of different sizes, or dependently-sized types: `{}` and `{}`",
            self.tyname(a),
            self.tyname(b)
        )
    }
    /// `needs_drop` in a program where no drop does anything, see `drop_impl`.
    #[cold]
    pub fn has_glue(&self, t: Ty) -> bool {
        mods(t) == 0
            && t >= t::NPRIM
            && match self.tys[t as usize] {
                Tk::Array(e, n) => n != 0 && self.has_glue(e),
                Tk::App(a, ..)
                    if a == self.lang[La::MANUALLY as usize] || a == self.lang[La::MAYBE_UNINIT as usize] =>
                {
                    false
                }
                _ => {
                    self.adt(t).is_some_and(|a| a.drop != 0)
                        || self.once(t, 2, || !self.parts(t, |t| self.has_glue(t)).is_empty())
                }
            }
    }
    /// How the inherent method `f` takes `self`: 0 by value, else the kind of reference.
    #[inline]
    pub fn by(&self, f: &Func) -> u32 {
        let t = self.tylist[f.params as usize];
        if mods(t) == 0 || t == f.self_ty {
            0
        } else {
            self.deref(t).0
        }
    }
    /// Is the type of `self` other than `Self`, `&Self` and `&mut Self`?
    pub fn odd_self(&self, f: &Func) -> bool {
        let t = self.tylist[f.params as usize];
        t != f.self_ty
            && (mods(t) == 0 || {
                let (k, i) = self.deref(t);
                k > MUTREF || i != f.self_ty
            })
    }
    /// The type under which the inherent items of `t`, which only core has if it is not nominal, are entered.
    pub fn owner(&self, t: Ty) -> Ty {
        if mods(t) != 0 {
            return if self.deref(t).0 == CPTR {
                t::PARAM0
            } else {
                t::PARAM0 + 1
            };
        }
        match self.tys[t as usize] {
            Tk::App(a, ..) => self.adts[a as usize].ty,
            Tk::Dyn(d, _, _) => self.dyn_owner(d),
            Tk::Slice(_) => t::NEVER,
            Tk::Array(..) => t::UNIT,
            _ => t,
        }
    }
    /// May a value of `t` change behind `&`: is an `UnsafeCell` in it, or a type parameter?
    #[cold]
    pub fn cells(&self, t: Ty) -> bool {
        if mods(t) != 0 || t < t::NPRIM {
            return false;
        }
        match self.tys[t as usize] {
            Tk::Param(_) | Tk::Proj(..) => true,
            Tk::Array(e, n) => n != 0 && self.cells(e),
            Tk::App(a, ..) if a == self.lang[La::UNSAFE_CELL as usize] => true,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) | Tk::Tuple(..) | Tk::Closure(..) => {
                self.once(t, 4, || !self.parts(t, |t| self.cells(t)).is_empty())
            }
            _ => false,
        }
    }
    /// The fields of `t` that may need drop, in the order they are dropped: (variant or NONE, field as in `FIELD`,
    /// type).
    pub fn drop_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> {
        if self.is_union(t) {
            return vec![];
        }
        self.parts(t, |t| self.nd(t) != 0)
    }
    /// The same for a value of which the parts that are `kid`s are taken care of one by one: of an array these and the
    /// runs between them, last first.
    pub fn open_fields(&self, t: Ty, kid: impl Fn(u32) -> bool) -> Vec<(u32, u32, Ty)> {
        let Tk::Array(e, n) = self.tys[t as usize] else {
            return self.drop_fields(t);
        };
        let (mut l, mut a) = (vec![], 0);
        for i in 0..=n {
            if i == n || kid(i) {
                if i > a {
                    l.push((NONE, a, self.intern(Tk::Array(e, i - a))));
                }
                if i < n {
                    l.push((NONE, i, e));
                }
                a = i + 1;
            }
        }
        l.reverse();
        l
    }
    pub fn parts(&self, t: Ty, which: impl Fn(Ty) -> bool) -> Vec<(u32, u32, Ty)> {
        let (a, args): (u32, &[Ty]) = match self.tys[t as usize] {
            Tk::Tuple(a, n) => {
                return self
                    .tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .enumerate()
                    .filter(|x| which(*x.1))
                    .map(|(i, t)| (NONE, i as u32, *t))
                    .collect()
            }
            Tk::Closure(c, a) => {
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                return self
                    .tylist
                    .slice(c.caps as usize, c.ncaps as usize)
                    .iter()
                    .map(|t| self.subst(*t, a))
                    .chain(if c.lends != 0 && c.kind >= CORO {
                        self.room(t).map(|r| r.0)
                    } else {
                        None
                    })
                    .enumerate()
                    .filter(|x| which(x.1))
                    .map(|(i, t)| (NONE, i as u32, t))
                    .collect();
            }
            Tk::Struct(a) | Tk::Enum(a) => (a, &[]),
            Tk::App(a, s, n) => (a, self.tylist.slice(s as usize, n as usize)),
            _ => return vec![],
        };
        crate::ceval::fields(self, a);
        let ad = &self.adts[a as usize];
        let mut l = vec![];
        let mut add = |v: u32, f: u32, n: u32| {
            for i in f..f + n {
                let t = self.subst(self.fields[i as usize].ty, args);
                if which(t) {
                    l.push((v, i, t));
                }
            }
        };
        if !ad.is_enum() {
            add(NONE, ad.fields, ad.nfields);
        } else {
            for v in ad.variants..ad.variants + ad.nvariants {
                let x = &self.variants[v as usize];
                add(v, x.fields, x.nfields);
            }
        }
        l
    }
    /// What is in a union is never dropped or looked at.
    pub fn is_union(&self, t: Ty) -> bool {
        self.adt(t).is_some_and(|a| a.repr & attr::UNION != 0)
    }
    pub fn all_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> {
        self.parts(t, |_| true)
    }
    /// Does `clone` just copy the bits of concrete type `t`?
    pub fn flat(&self, t: Ty) -> bool {
        if mods(t) != 0 || t < t::NPRIM {
            return true;
        }
        match self.tys[t as usize] {
            Tk::Array(e, n) => n == 0 || self.flat(e),
            Tk::Struct(a) | Tk::Enum(a) if self.adts[a as usize].derive & 3 == 3 => true, // as rustc's `derive` does it
            Tk::App(..) if self.by_hand(CLONE, t) => false,
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].derive >> CLONE & 1 == 0 => {
                self.adts[a as usize].derive >> (HAND + CLONE) & 1 == 0
            }
            _ => self.clone_fields(t).is_empty(),
        }
    }
    /// The fields whose `clone` does more, as in `drop_fields`.
    pub fn clone_fields(&self, t: Ty) -> Vec<(u32, u32, Ty)> {
        if self.is_union(t) {
            return vec![];
        }
        self.parts(t, |t| !self.flat(t))
    }
    /// Is this the crate `std` of the real library, whose image is made and has all that is below it?
    pub fn all_of_std(&self) -> bool {
        self.old.making && self.crates.len() > 1 && self.crates.last().is_some_and(|c| c.name == "std")
    }
    /// Is all that this crate stands on library?
    pub fn only_std(&self) -> bool {
        self.crates[..self.crates.len() - 1].iter().all(|c| self.in_lib(c.root))
    }
    /// Does name `s` of the library, which occurs here, lead to what needs drop? Not without that of a module which has
    /// it, and of a root, see `names_that_drop`; another crate may have done that part.
    pub fn leads(&self, s: u32) -> bool {
        let l = &self.old.leads;
        let l = &l[l.partition_point(|x| x.0 < s)..l.partition_point(|x| x.0 <= s)];
        l.is_empty()
            || !self.only_std()
            || (self.syms.occurs("std") || self.syms.occurs("core") || self.allocs.load(Relaxed))
                && l.iter().any(|x| self.syms.occurs(self.name(x.1)))
    }
    /// Is there a type with bounds in the (global) type `t`?
    pub fn asks(&self, t: Ty) -> bool {
        let t = if t == NONE { return false } else { t & BASE };
        let any = |s: u32, n: u32| self.tylist.slice(s as usize, n as usize).iter().any(|t| self.asks(*t));
        match self.tys[t as usize] {
            Tk::App(d, s, n) => self.adts[d as usize].nb != 0 || any(s, n),
            Tk::Tuple(s, n) => any(s, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.asks(e),
            Tk::Proj(..) => true,
            _ => false,
        }
    }
    /// The nominal type definition behind `t`, if any.
    pub fn adt(&self, t: Ty) -> Option<&Adt> {
        if mods(t) != 0 {
            return None;
        }
        match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(&self.adts[a as usize]),
            _ => None,
        }
    }
    /// The code of the `drop` that type `t` itself implements: `Reloc::target`.
    pub fn own_drop(&self, a: &Adt, t: Ty, depth: u32) -> u32 {
        let f = di(self.iitems[self.timpls[a.drop as usize - 1].items as usize]) as u32;
        if self.fns[f as usize].np == 0 {
            return self.plain_fn(f);
        }
        let Some(s) = self.select(DROP, t, 0) else {
            fail(a.tok, "`Drop` is not implemented for all types of this kind")
        };
        RINST | self.instance(f, s.iargs, depth)
    }
    #[inline]
    /// The fn of trait `t` that has the `impl Trait` for which `x` stands; a type may also be called `r#impl`.
    pub fn fn_around(&self, t: &Trait, x: &AType) -> Option<u32> {
        (t.f0..t.f0 + t.nf)
            .filter(|f| self.fns[*f as usize].sig <= x.tok)
            .max_by_key(|f| self.fns[*f as usize].sig)
    }
    /// What associated type `it` of a trait is (+ 1) in an impl with the arguments `args` and `np` parameters that does
    /// not say it, or 0.
    pub fn default_type(&self, it: u32, args: Ty, np: u32) -> u32 {
        let x = &self.atys[it as usize];
        if x.hid == 0 || x.name == s::IMPL {
            return 0;
        }
        let mut l = self.trargs(x.tr, &args).to_vec();
        l.extend((0..x.np).map(|i| t::PARAM0 + np + i));
        self.subst(x.hid - 1, &l) + 1
    }
    /// Where impl `im` gives the associated type `it` of its trait.
    #[cold]
    pub fn given_at(&self, im: &TImpl, it: u32) -> u32 {
        let (x, t) = (&self.atys[it as usize], &self.traits[im.tr as usize]);
        if x.name == s::IMPL {
            let f = self.fn_around(t, x).map_or(0, |f| self.iitems[(im.items + f - t.f0) as usize]);
            return if f != 0 { self.fns[di(f)].sig } else { im.tok };
        }
        let mut q = im.tok;
        while self.tok(q) & 63 != k::LC {
            q += 1;
        }
        let end = q + (self.tok(q) >> 6);
        while q < end && (self.tok(q) != kw(s::TYPE) || self.tok(q + 1) != tok(k::IDENT, x.name)) {
            q += 1;
        }
        if q == end {
            return im.tok;
        }
        q += 2;
        while q < end && self.tok(q) != k::EQ && self.tok(q) != k::SEMI {
            q += 1;
        }
        q + 1
    }
    /// Where in a box of type `t` the pointer is.
    pub fn box_ptr(&self, t: Ty) -> i32 {
        self.field_off(t, self.adts[self.lang[La::BOX as usize] as usize].fields) as i32
    }
    /// Is struct `a` `#[fundamental]`, that is `Box<T>` or `Pin<T>`? It is as local as `T`.
    pub fn funda(&self, a: u32) -> bool {
        a != 0
            && (a == self.lang[La::BOX as usize]
                || a == self.lang[La::PIN as usize]
                || !self.adts[a as usize].is_enum() && self.adts[a as usize].repr & crate::attr::LIKEREF != 0)
    }
    pub fn is_box(&self, t: Ty) -> bool {
        mods(t) == 0
            && self.lang[La::BOX as usize] != 0
            && matches!(self.tys[t as usize], Tk::App(a, ..) if a == self.lang[La::BOX as usize])
    }
    /// What is in a box of type `t`.
    pub fn boxed(&self, t: Ty) -> Ty {
        let Tk::App(_, s, _) = self.tys[t as usize] else {
            unreachable!()
        };
        self.tylist[s as usize]
    }
    /// The allocator of a box of type `t`, if it must be dropped once the memory is freed: where it is and its type.
    pub fn box_alloc(&self, t: Ty) -> Option<(i32, Ty)> {
        self.drop_fields(t).first().map(|&(_, i, a)| (self.field_off(t, i) as i32, a))
    }
    /// What to call to drop a box with what is in it. Its `drop` only frees the memory.
    pub fn box_drop(&self, t: Ty, depth: u32) -> u32 {
        let s = self.select(self.lang[La::BOXDROP as usize], t, 0).unwrap();
        RINST | self.instance(di(self.iitems[self.timpls[s.im as usize - 1].items as usize]) as u32, s.iargs, depth)
    }
    /// What to call, and with what offset into the value, to drop a value of type `t`, which needs it: the one `drop`
    /// that is concerned if there is only one, else the drop glue of the type.
    pub fn drop_target(&self, t: Ty, depth: u32) -> (u32, u32) {
        let known = &self.dtarget[crate::pre::quiet() as usize];
        let w = known.read(t);
        if w != 0 {
            return ((w >> 32) as u32, w as u32 - 1);
        }
        if self.no_size(t) {
            fail(0, format!("unsupported: dropping a value of type `{}` in place", self.tyname(t)));
        }
        let (mut u, mut off) = (t, 0);
        let r = loop {
            if self.is_box(u) {
                break self.box_drop(u, depth);
            }
            if self.coro(u).is_some() {
                break RINST | self.instance(FCORO, self.intern_tuple(&[u]), depth);
            }
            if let Tk::Array(e, n) = self.tys[u as usize] {
                if n == 1 {
                    u = e;
                    continue;
                }
                break NONE;
            }
            let l = self.drop_fields(u);
            if let Some(a) = self.adt(u).filter(|a| a.drop != 0) {
                break if l.is_empty() { self.own_drop(a, u, depth) } else { NONE };
            }
            if l.len() != 1 || l[0].0 != NONE || self.layout(l[0].2).lg > self.packed_to(u) {
                break NONE;
            }
            off += self.field_off(u, l[0].1) as u32;
            u = l[0].2;
        };
        let r = if r == NONE {
            RINST | self.instance(FDROP, u, depth)
        } else {
            r
        };
        known.publish(t as usize, (r as u64) << 32 | (off + 1) as u64);
        (r, off)
    }
    /// The most that fields of `t` are aligned to.
    pub fn packed(&self, t: Ty) -> u32 {
        1 << self.packed_to(t).min(31)
    }
    /// Its logarithm, or `u8::MAX`.
    #[inline]
    pub fn packed_to(&self, t: Ty) -> u8 {
        self.adt(t).map_or(u8::MAX, |a| self.field_align(u8::MAX, a.repr))
    }
    /// `drop_target` for a value of which it is only known that it is aligned to `1 << al`.
    #[inline]
    pub fn drop_at(&self, t: Ty, al: u8, depth: u32) -> (u32, u32) {
        if self.layout(t).lg <= al {
            self.drop_target(t, depth)
        } else {
            (RINST | self.instance(FMOVED, t, depth), 0)
        }
    }
    /// Does a closure occur in this (global) type?
    #[inline]
    pub fn hasc(&self, t: Ty) -> bool {
        self.gp(t & BASE) & 64 != 0
    }
    // ---- traits
    /// Associated type `it` of concrete trait reference `args`, if there is an impl.
    pub fn try_proj(&self, it: u32, args: Ty) -> Option<Ty> {
        let p = self.intern(Tk::Proj(it, args));
        let r = self.appoff.read(p); // memoised here, + 1
        if r != 0 {
            return Some(self.known(r - 1));
        }
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let (tr, whole) = (self.atys[it as usize].tr, args);
        let args = self.own_split(it, args).0;
        if DEPTH.get() > self.deep() {
            self.too_deep(tr, args);
        }
        if it == OUTPUT {
            let (f, a) = self.pair(args);
            if let Some((_, q, r)) = self.callable(f) {
                if q != a {
                    return None;
                }
                self.appoff.publish(p as usize, r + 1);
                return Some(self.known(r));
            }
        }
        if self.virt(tr, args) {
            let r = self.dyn_bounds(self.trargs(tr, &args)[0]).iter().find_map(|b| {
                if b.tr == BIND | it {
                    let (a, t) = self.pair(b.args);
                    (a == args).then_some(t)
                } else {
                    None
                }
            })?;
            self.appoff.publish(p as usize, r + 1);
            return Some(self.known(r));
        }
        if let Some(l) = self.innate(tr) {
            let r = self.innate_type(l, args);
            self.appoff.publish(p as usize, r + 1);
            return Some(self.known(r));
        }
        let level = Nest::on(&DEPTH);
        if let Some((c, a)) = self.flows(tr, args) {
            let x = &self.clos[c as usize];
            let r = self.subst(self.flow_ty(x.kind, x.ret, tr, it), self.tuple_of(a));
            drop(level);
            self.appoff.publish(p as usize, r + 1);
            return Some(self.known(r));
        }
        let s = self.select(tr, args, 0);
        drop(level);
        let s = s?;
        let (v, iargs) = self.slot(&s, self.iitem(mkdef(d::ATYPE, it), tr));
        // An impl whose types are yet to be read: it stays as it is until then.
        if v == 0 && *self.ready == 1 {
            return Some(p);
        }
        if v == 0 {
            self.no_type(it, &self.timpls[s.im as usize - 1])
        }
        let level = Nest::on(&DEPTH);
        let Tk::Tuple(a, n) = self.tys[iargs as usize] else {
            unreachable!()
        };
        let l = self.tylist.slice(a as usize, n as usize);
        let r = if whole == args {
            self.subst(v - 1, l)
        } else {
            self.subst(v - 1, &[l, self.tuple_of(self.own_split(it, whole).1)].concat())
        };
        drop(level);
        // Nor is it noted if a part of it stays as it is.
        if *self.ready != 1 || !self.hasj(r) {
            self.appoff.publish(p as usize, r + 1);
        }
        Some(self.known(r))
    }
    /// `im` does not say what `it` is: it is missing, or was asked for too early.
    #[cold]
    pub fn no_type(&self, it: u32, im: &TImpl) -> ! {
        let (x, t) = (&self.atys[it as usize], &self.traits[im.tr as usize]);
        let hidden = x.name == crate::lex::s::IMPL;
        let mut q = im.tok;
        while !matches!(self.tok(q) & 63, k::LC | k::EOF) {
            q += 1;
        }
        let says = (q..q + (self.tok(q) >> 6))
            .any(|i| self.tok(i) == kw(crate::lex::s::TYPE) && self.tok(i + 1) == tok(k::IDENT, x.name));
        // The `impl` in the result of a fn: that is missing.
        let gone = (0..t.nf)
            .find(|k| hidden && self.iitems[(im.items + k) as usize] == 0 && self.fns[(t.f0 + k) as usize].body == 0)
            .map(|k| self.fns[(t.f0 + k) as usize].name);
        let gone = if hidden {
            gone
        } else {
            (im.par == 0 && !says).then_some(x.name)
        };
        fail(
            im.tok,
            match gone {
                Some(n) => format!("not all trait items implemented, missing: `{}`", self.name(n)),
                None => "unsupported: a constant used in an associated type depends on that type".into(),
            },
        )
    }
    // ---- opaque types
    #[inline]
    /// The opaque type that the body of a trait's fn defines, for the associated type `it` that an `impl` in its result
    /// stands for.
    pub fn defined(&self, it: u32) -> u32 {
        let x = &self.atys[it as usize];
        if x.name == crate::lex::s::IMPL && x.tr & OPAQUE == 0 && x.hid != 0 {
            x.hid - 1
        } else {
            it
        }
    }
    pub fn opaque(&self, it: u32) -> bool {
        self.atys[it as usize].tr & OPAQUE != 0
    }
    /// `t`, with opaque types replaced by what they are if this thread may know. All that is memoised while bodies were
    /// checked may have some.
    #[inline]
    fn known(&self, t: Ty) -> Ty {
        // The parameters of the fn that is read stay.
        const OWN: [Ty; t::NPARAM as usize] = {
            let mut l = [0; t::NPARAM as usize];
            let mut i = 0;
            while i < l.len() {
                l[i] = t::PARAM0 + i as u32;
                i += 1;
            }
            l
        };
        if self.hasp(t) && shown() {
            self.subst(t, &OWN)
        } else {
            t
        }
    }
    /// The type behind an opaque type with known arguments.
    #[cold]
    fn reveal(&self, it: u32, a: Ty) -> Ty {
        thread_local!(static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
        let p = self.intern(Tk::Proj(it, a));
        let r = self.appoff.read(p);
        if r != 0 {
            return r - 1;
        }
        let x = &self.atys[it as usize];
        if DEPTH.get() > 100 {
            fail(x.tok, "cannot resolve opaque type");
        }
        let f = x.tr & !OPAQUE;
        // That of another crate is found when it is needed; `reveal` runs only after all bodies of this one were
        // checked.
        if f < self.base.fns {
            crate::instances::ask_body(self, f);
        }
        if x.hid == 0 {
            crate::instances::ask_own(self, it);
        }
        if self.atys[it as usize].hid == 0 {
            fail(x.tok, "cannot resolve opaque type");
        }
        let level = Nest::on(&DEPTH);
        let r = self.subst(self.atys[it as usize].hid - 1, self.tuple_of(a));
        drop(level);
        self.appoff.publish(p as usize, r + 1);
        r
    }
    /// log2 of the alignment of type `t`, if that is the same whatever its parameters are.
    #[cold]
    pub fn needs_lg(&self, t: Ty, depth: u32) -> Option<u32> {
        if t & LOCAL != 0 || depth > 30 {
            return None;
        }
        if mods(t) != 0 {
            return Some(self.pw.ilog2());
        }
        if !self.hasp(t) {
            return Some(self.layout(t).lg as u32);
        }
        match self.tys[t as usize] {
            Tk::Array(e, _) => self.needs_lg(e, depth + 1),
            Tk::Tuple(a, n) => {
                (a..a + n).try_fold(0, |l, i| Some(l.max(self.needs_lg(self.tylist[i as usize], depth + 1)?)))
            }
            Tk::App(a, ..) if a == self.lang[La::PHANTOM as usize] => Some(0),
            Tk::App(a, ..)
                if self.adts[a as usize].repr & crate::attr::UNION == 0 && !self.adts[a as usize].is_enum() =>
            {
                let r = self.adts[a as usize].repr;
                if r & (crate::attr::ALIGNED | crate::attr::PACKED) != 0 {
                    return None;
                }
                self.all_fields(t)
                    .iter()
                    .try_fold(0, |l, x| Some(l.max(self.needs_lg(x.2, depth + 1)?)))
            }
            _ => None,
        }
    }
    /// Is a value of an opaque type of this crate in one of type `t`?
    #[cold]
    pub fn has_opaque(&self, t: Ty, depth: u32) -> bool {
        if t == NONE || t == t::UNIT || mods(t) != 0 || depth > 60 {
            return false;
        }
        let list = |a: u32, n: u32| (a..a + n).any(|i| self.has_opaque(self.tylist[i as usize], depth + 1));
        match self.tys[t as usize] {
            Tk::Proj(it, _) => self.opaque(it) && it >= self.base.atys,
            Tk::Tuple(a, n) => list(a, n),
            Tk::Array(e, _) => self.has_opaque(e, depth + 1),
            Tk::App(a, ..) if a == self.lang[La::PHANTOM as usize] => false,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                self.all_fields(t).iter().any(|x| self.has_opaque(x.2, depth + 1))
            }
            _ => false,
        }
    }
    /// The layouts of these types are not known while bodies are read, as they are made of `impl Trait` of aliases.
    #[cold]
    pub fn unlaid(&self, l: &[Ty]) {
        for &t in l {
            self.set_gp(t, self.gp(t) | 64);
        }
        // And of all that was made of them.
        for t in self.base.tys..self.tys.len() as u32 {
            let list = |a: u32, n: u32| {
                self.tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .fold(0, |x, t| x | self.gp(*t & BASE))
            };
            let x = match self.tys[t as usize] {
                Tk::Array(e, _)
                | Tk::Slice(e)
                | Tk::Ptr(e)
                | Tk::FnPtr(e, _)
                | Tk::Dyn(_, e, _)
                | Tk::FnDef(_, e)
                | Tk::Proj(_, e) => self.gp(e & BASE),
                Tk::Tuple(a, n) => list(a, n),
                Tk::App(d, a, n) => list(a, n) | self.gp(self.adts[d as usize].ty & BASE),
                _ => 0,
            };
            if x & 64 != 0 {
                self.set_gp(t, self.gp(t) | 64);
            }
        }
    }
    /// Fails if an opaque type of this crate is made of itself.
    #[cold]
    pub fn endless(&self) {
        /// The same for what a value of type `t` consists of.
        fn inside(g: &G, t: Ty, depth: u32, on: &mut Vec<u32>, done: &mut Vec<bool>) {
            if t == NONE || t == t::UNIT || mods(t) != 0 || depth > 60 {
                return;
            }
            match g.tys[t as usize] {
                Tk::Tuple(a, n) => {
                    for i in a..a + n {
                        inside(g, g.tylist[i as usize], depth + 1, on, done);
                    }
                }
                Tk::Closure(c, _) => {
                    let c = &g.clos[c as usize];
                    for i in c.caps..c.caps + c.ncaps {
                        inside(g, g.tylist[i as usize], depth + 1, on, done);
                    }
                }
                Tk::Array(e, _) => inside(g, e, depth + 1, on, done),
                Tk::App(a, ..) if a == g.lang[La::PHANTOM as usize] => {}
                Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                    for x in g.all_fields(t) {
                        inside(g, x.2, depth + 1, on, done);
                    }
                }
                Tk::Proj(it, _) if g.opaque(it) => walk(g, t, on, done),
                _ => {}
            }
        }
        fn walk(g: &G, t: Ty, on: &mut Vec<u32>, done: &mut Vec<bool>) {
            let list = |a: u32, n: u32, on: &mut Vec<u32>, done: &mut Vec<bool>| {
                for i in a..a + n {
                    walk(g, g.tylist[i as usize], on, done);
                }
            };
            if t == NONE {
                return;
            }
            match g.tys[(t & BASE) as usize] {
                Tk::Tuple(a, n) | Tk::App(_, a, n) => list(a, n, on, done),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Dyn(_, e, _) => {
                    walk(g, e, on, done)
                }
                // A future may hold itself behind a pointer.
                Tk::Closure(c, _) if g.clos[c as usize].kind >= CORO => inside(g, t, 0, on, done),
                Tk::Closure(c, _) => {
                    let c = &g.clos[c as usize];
                    list(c.caps, c.ncaps, on, done);
                }
                Tk::Proj(it, a) => {
                    walk(g, a, on, done);
                    let x = &g.atys[it as usize];
                    if x.tr & OPAQUE == 0 || it < g.base.atys || done[(it - g.base.atys) as usize] {
                        return;
                    }
                    if on.contains(&it) {
                        fail(
                            x.tok,
                            if x.hid != 0 && g.coro(x.hid - 1).is_some() {
                                "recursion in an async fn requires boxing"
                            } else {
                                "cannot resolve opaque type"
                            },
                        );
                    }
                    on.push(it);
                    if x.hid != 0 {
                        walk(g, x.hid - 1, on, done);
                    }
                    on.pop();
                    done[(it - g.base.atys) as usize] = true;
                }
                _ => {}
            }
        }
        let mut done = vec![false; self.atys.len() - self.base.atys as usize];
        for it in self.base.atys..self.atys.len() as u32 {
            if self.opaque(it) {
                walk(self, self.intern(Tk::Proj(it, self.intern_tuple(&[]))), &mut vec![], &mut done);
            }
        }
    }
    /// Do the supertraits of `tr`, or theirs, name associated types?
    pub fn supers_name(&self, tr: u32, depth: u32) -> bool {
        if depth > 8 || tr & BIND != 0 {
            return false;
        }
        let t = &self.traits[tr as usize];
        self.bounds
            .slice(t.b0 as usize, t.ns as usize)
            .iter()
            .any(|b| self.hasj(b.args) || self.supers_name(b.tr, depth + 1))
    }
    pub fn proj(&self, it: u32, args: Ty) -> Ty {
        self.try_proj(it, args).unwrap_or_else(|| self.no_proj(it, args))
    }
    #[cold]
    #[inline(never)]
    fn no_proj(&self, it: u32, args: Ty) -> Ty {
        // The bounds of an `impl Trait` that a closure returns are not known here: it stays as it is until the thread
        // may know the type itself.
        if !shown() && self.hasc(args) {
            return self.intern(Tk::Proj(it, args));
        }
        // Nor can anything be said of an associated type whose impl is yet to be read, see `try_proj`.
        if *self.ready == 1 && self.hasj(args) {
            return self.intern(Tk::Proj(it, args));
        }
        fail(
            0,
            format!(
                "the trait bound `{}` is not satisfied",
                self.brname(self.atys[it as usize].tr, self.own_split(it, args).0)
            ),
        )
    }
    /// The arguments of the trait in those of associated type `it`, and its own if it has any (else `()`), see gat.rs.
    #[inline]
    pub fn own_split(&self, it: u32, a: Ty) -> (Ty, Ty) {
        if self.atys[it as usize].np == 0 {
            (a, t::UNIT)
        } else {
            self.pair(a)
        }
    }
    /// Position of a trait's fn, const or type among the items of an impl.
    pub fn iitem(&self, x: Def, tr: u32) -> u32 {
        let t = &self.traits[tr as usize];
        di(x) as u32
            - match dk(x) {
                d::FN => t.f0,
                d::CONST => t.c0.wrapping_sub(t.nf),
                _ => t.t0.wrapping_sub(t.nf + t.nc),
            }
    }
    /// The two parts of the arguments of a `BIND`.
    pub fn pair(&self, t: Ty) -> (Ty, Ty) {
        let Tk::Tuple(a, _) = self.tys[t as usize] else {
            unreachable!()
        };
        (self.tylist[a as usize], self.tylist[a as usize + 1])
    }
    /// The type a bound is about.
    pub fn bself(&self, b: &Bound) -> Ty {
        if b.tr & BIND != 0 {
            let it = b.tr & !BIND;
            let a = self.own_split(it, self.pair(b.args).0).0;
            self.trargs(self.atys[it as usize].tr, &a)[0]
        } else {
            self.trargs(b.tr, &b.args)[0]
        }
    }
    /// The next `where` before a body or `;`, or 0.
    pub fn find_where(&self, mut q: u32) -> u32 {
        loop {
            let t = self.tok(q);
            if t == kw(s::WHERE) {
                return q;
            }
            match t & 63 {
                // a constant as an argument
                k::LC if matches!(self.tok(q - 1), k::COMMA | k::LT | k::EQ) => q += t >> 6,
                k::LC | k::SEMI | k::EOF => return 0,
                k::LP | k::LB => q += t >> 6,
                _ => {}
            }
            q += 1;
        }
    }
    /// Is it an associated or opaque type, itself?
    pub fn is_proj(&self, t: Ty) -> bool {
        (t as usize) < self.tys.len() && matches!(self.tys[t as usize], Tk::Proj(..))
    }
    /// The outermost constructor of a type.
    pub fn head(&self, t: Ty) -> u32 {
        if mods(t) != 0 {
            return 1 << 25 | 2 + self.deref(t).0;
        }
        match self.tys[t as usize] {
            Tk::Param(_) => ANY,
            Tk::App(a, ..) => self.adts[a as usize].ty,
            Tk::Tuple(_, n) => 1 << 24 | n,
            Tk::Array(..) => 1 << 25,
            Tk::Slice(_) => 1 << 25 | 1,
            Tk::FnPtr(_, _) => 1 << 25 | 9,
            Tk::FnDef(..) | Tk::Closure(..) => 1 << 25 | 10,
            Tk::Dyn(..) => 1 << 25 | 11,
            _ => t,
        }
    }
    /// The arguments of trait reference `args`, `Self` first.
    pub fn trargs(&self, tr: u32, args: &Ty) -> &[Ty] {
        if self.traits[tr as usize].np == 1 {
            return unsafe { std::slice::from_raw_parts(args, 1) };
        }
        let Tk::Tuple(a, n) = self.tys[*args as usize] else {
            unreachable!()
        };
        self.tylist.slice(a as usize, n as usize)
    }
    /// Does parameter `i` occur in `t`?
    pub fn occurs(&self, t: Ty, i: u32) -> bool {
        self.hasp(t)
            && match self.tys[(t & BASE) as usize] {
                Tk::Param(j) => i == j,
                Tk::Array(e, n) => self.occurs(e, i) || n >= LEN && self.occurs(n & !LEN, i),
                Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.occurs(e, i),
                Tk::Proj(..) => false,
                Tk::Tuple(a, n) | Tk::App(_, a, n) => {
                    self.tylist.slice(a as usize, n as usize).iter().any(|e| self.occurs(*e, i))
                }
                _ => false,
            }
    }
    /// Does a parameter for which `f` holds occur in `t`, also in associated types?
    pub fn mentions(&self, t: Ty, f: &dyn Fn(u32) -> bool) -> bool {
        self.hasp(t)
            && match self.tys[(t & BASE) as usize] {
                Tk::Param(j) => f(j),
                Tk::Array(e, n) => self.mentions(e, f) || n >= LEN && self.mentions(n & !LEN, f),
                Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) | Tk::Proj(_, e) => self.mentions(e, f),
                Tk::Tuple(a, n) | Tk::App(_, a, n) => {
                    self.tylist.slice(a as usize, n as usize).iter().any(|e| self.mentions(*e, f))
                }
                _ => false,
            }
    }
    /// Does associated type `it`, of any type, occur in `t`?
    pub fn names_type(&self, t: Ty, it: u32) -> bool {
        self.hasj(t)
            && match self.tys[(t & BASE) as usize] {
                Tk::Proj(i, e) => i == it || self.names_type(e, it),
                Tk::Array(e, n) => self.names_type(e, it) || n >= LEN && self.names_type(n & !LEN, it),
                Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.names_type(e, it),
                Tk::FnDef(_, e) | Tk::Closure(_, e) => self.names_type(e, it),
                Tk::Tuple(a, l) | Tk::App(_, a, l) => self
                    .tylist
                    .slice(a as usize, l as usize)
                    .iter()
                    .any(|e| self.names_type(*e, it)),
                _ => true,
            }
    }
    /// Is there an associated type of an associated type in `t`, and so on, more than `n` times?
    pub fn projects(&self, t: Ty, n: u32) -> bool {
        self.hasj(t)
            && match self.tys[(t & BASE) as usize] {
                Tk::Proj(_, e) => n == 0 || self.projects(e, n - 1),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.projects(e, n),
                Tk::Tuple(a, l) | Tk::App(_, a, l) => {
                    self.tylist.slice(a as usize, l as usize).iter().any(|e| self.projects(*e, n))
                }
                _ => false,
            }
    }
    /// Is every parameter of an impl settled by its header `args`, or by what its bounds say about those that are?
    pub fn settled(&self, args: Ty, np: u32, l: &[Bound]) -> bool {
        let mut k: Vec<bool> = (0..np).map(|i| self.occurs(args, i)).collect();
        loop {
            let old = k.clone();
            for b in l {
                if b.tr & BIND != 0 {
                    let (a, t) = self.pair(b.args);
                    if !self.mentions(a, &|i| !k[i as usize]) {
                        for i in 0..np {
                            k[i as usize] |= self.occurs(t, i);
                        }
                    }
                }
            }
            if k == old {
                return !k.contains(&false);
            }
        }
    }
    /// Does closure `c` occur in `t`?
    pub fn has_closure(&self, t: Ty, c: u32) -> bool {
        if t & LOCAL != 0 || !self.hasc(t) {
            return false;
        }
        let list = |a: u32, n: u32| {
            self.tylist
                .slice(a as usize, n as usize)
                .iter()
                .any(|t| self.has_closure(*t, c))
        };
        match self.tys[(t & BASE) as usize] {
            Tk::Closure(x, _) => x == c,
            Tk::App(_, a, n) | Tk::Tuple(a, n) => list(a, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.has_closure(e, c),
            _ => false,
        }
    }
    /// Does a closure occur in `t` whose fn is still being read?
    pub fn unread(&self, t: Ty) -> bool {
        if t & LOCAL != 0 || !self.hasc(t) {
            return false;
        }
        let list = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize).iter().any(|t| self.unread(*t));
        match self.tys[(t & BASE) as usize] {
            Tk::Closure(c, a) => self.clos[c as usize].kind == 0 || self.unread(a),
            Tk::App(_, a, n) | Tk::Tuple(a, n) => list(a, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) | Tk::Proj(_, e) => {
                self.unread(e)
            }
            _ => false,
        }
    }
    /// Binds the parameters that only bounds settle, see `settled`; false if a bound does not hold. `env`: bounds in
    /// scope.
    #[cold]
    fn bind_rest(&self, l: &[Bound], b: &mut [Ty], rlx: u64, env: &[Bound], depth: u32) -> bool {
        while b.contains(&NONE) {
            let n = b.iter().filter(|x| **x == NONE).count();
            for x in l {
                if x.tr & BIND != 0 {
                    let (a, t) = self.pair(x.args);
                    if !self.mentions(a, &|i| b[i as usize] == NONE) {
                        let Some(r) = self.output_of(x.tr & !BIND, self.led_in(self.subst(a, b), env, depth), env)
                        else {
                            return false;
                        };
                        let r = if self.hasj(r) && depth < 32 {
                            self.led(r, env, depth)
                        } else {
                            r
                        };
                        if !self.matr(t, r, b, rlx) {
                            return false;
                        }
                    }
                }
            }
            if n == b.iter().filter(|x| **x == NONE).count() {
                return false;
            }
        }
        true
    }
    /// How `f`, a type with parameters, can be called with the arguments `l`, and what it returns. What a closure is
    /// must be known by now.
    #[cold]
    fn called_with(&self, f: Ty, l: Ty) -> Option<(u8, Ty)> {
        if f & LOCAL != 0 || self.unread(f) {
            return None;
        }
        self.callable(f).filter(|x| x.1 == l).map(|x| (x.0, x.2))
    }
    /// The associated type `it` of `a` if that is a closure or a future, which have no impl.
    #[cold]
    fn body_gives(&self, it: u32, a: Ty) -> Option<Ty> {
        if it == OUTPUT {
            let (f, l) = self.pair(a);
            return self.called_with(f, l).map(|x| x.1);
        }
        if a & LOCAL != 0 || !self.hasc(a) || self.unread(a) || self.flows(self.atys[it as usize].tr, a).is_none() {
            return None;
        }
        self.try_proj(it, a)
    }
    /// The associated type `it` of `a`: what `env` tells or an impl. Of a type with parameters it may stay as it is.
    fn output_of(&self, it: u32, a: Ty, env: &[Bound]) -> Option<Ty> {
        let told = env
            .iter()
            .filter(|e| e.tr == BIND | it)
            .map(|e| self.pair(e.args))
            .find(|e| e.0 == a);
        if let Some((_, t)) = told {
            return Some(t);
        }
        if a & LOCAL != 0 {
            return None;
        }
        if self.hasp(a) {
            if let Some(t) = self.body_gives(it, a) {
                return Some(t);
            }
        }
        if self.hasp(a) {
            return Some(self.told(self.intern(Tk::Proj(it, a)), env));
        }
        self.try_proj(it, a)
    }
    /// The associated type `it` of `a` if that is an `impl Iterator<Item = u8>`, which says so.
    #[cold]
    fn opaque_says(&self, it: u32, a: Ty) -> Option<Ty> {
        let me = self.trargs(self.atys[it as usize].tr, &a)[0];
        let Tk::Proj(o, own) = self.tys[(me & BASE) as usize] else {
            return None;
        };
        if mods(me) != 0 || !self.opaque(o) {
            return None;
        }
        let (x, own) = (&self.atys[o as usize], self.tuple_of(own));
        // The bounds are about the opaque type, not about what it is.
        let old = show(false);
        let r = self
            .bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr == BIND | it)
            .map(|b| self.pair(self.subst(b.args, own)))
            .find(|b| b.0 == a)
            .map(|b| b.1);
        show(old);
        r
    }
    /// `t` with the associated types in it replaced of which `of` tells what they are.
    fn with_items(&self, mut t: Ty, of: &dyn Fn(u32, Ty) -> Option<Ty>) -> Ty {
        for _ in 0..8 {
            let Some((from, to)) = self.item_in(t, of) else { break };
            t = self.swap(t, from, to);
        }
        t
    }
    /// One of those, and what it is.
    fn item_in(&self, t: Ty, of: &dyn Fn(u32, Ty) -> Option<Ty>) -> Option<(Ty, Ty)> {
        let t = t & BASE;
        if t & LOCAL != 0 || !self.hasj(t) {
            return None;
        }
        match self.tys[t as usize] {
            Tk::Proj(it, a) => of(it, a).filter(|x| *x != t).map(|x| (t, x)).or_else(|| self.item_in(a, of)),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnDef(_, e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => {
                self.item_in(e, of)
            }
            Tk::Tuple(a, n) | Tk::App(_, a, n) => self
                .tylist
                .slice(a as usize, n as usize)
                .iter()
                .find_map(|x| self.item_in(*x, of)),
            _ => None,
        }
    }
    /// `t` with the associated types replaced that the bounds of others tell: with `trait Filter { type Future: Try<Ok
    /// = Self::Extract>; .. }` `<T::Future as Try>::Ok` is `T::Extract`.
    fn told_by_items(&self, t: Ty) -> Ty {
        self.with_items(t, &|it, a| self.item_gives(it, a))
    }
    /// `t` with those replaced that `env` and the impls that fit tell, as in the bound `G: FnOnce(F::Output) -> U`.
    #[cold]
    fn led_in(&self, t: Ty, env: &[Bound], depth: u32) -> Ty {
        if !self.hasj(t) || depth > 16 {
            return t;
        }
        self.with_items(self.told(t, env), &|it, a| self.type_by_impl(it, a, env, depth + 1).map(|t| self.told(t, env)))
    }
    /// The associated type `it` of `a` if that is one of a trait whose bounds there say it.
    fn item_gives(&self, it: u32, a: Ty) -> Option<Ty> {
        if self.opaque(it) {
            return None;
        }
        let me = self.trargs(self.atys[it as usize].tr, &a)[0];
        let (0, Tk::Proj(of, whole)) = (mods(me), self.tys[(me & BASE) as usize]) else {
            return None;
        };
        if self.opaque(of) {
            return None;
        }
        let x = &self.atys[of as usize];
        let (args, own) = self.own_split(of, whole);
        let mut l = self.trargs(x.tr, &args).to_vec();
        if own != t::UNIT {
            l.extend(self.tuple_of(own));
        }
        self.bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr == BIND | it)
            .map(|b| self.pair(self.subst(b.args, &l)))
            .find(|b| b.0 == a)
            .map(|b| b.1)
    }
    /// The associated type `it` of `a`, which has parameters in it, if the only impl that fits gives it.
    #[cold]
    pub fn type_by_impl(&self, it: u32, a: Ty, env: &[Bound], depth: u32) -> Option<Ty> {
        // An opaque type is no associated one.
        if self.opaque(it) {
            return None;
        }
        let tr = self.atys[it as usize].tr;
        if a & LOCAL != 0 {
            return None;
        }
        let (a, own) = self.own_split(it, a);
        if own == t::UNIT {
            if let Some(t) = self.body_gives(it, a) {
                return Some(t);
            }
        }
        if own == t::UNIT {
            if let Some(t) = self.opaque_says(it, a).or_else(|| self.item_gives(it, a)) {
                return Some(t);
            }
        }
        // `<M::Data as Yokeable>::Output`
        let mut within = a;
        for _ in 0..16 {
            let Tk::Proj(i, x) = self.tys[(within & BASE) as usize] else {
                break;
            };
            if mods(within) != 0 {
                break;
            }
            within = if !self.opaque(i) {
                let Some(t) = self.type_by_impl(i, x, env, depth + 1) else {
                    break;
                };
                t
            } else if shown() {
                self.reveal(i, x)
            } else {
                break;
            };
        }
        if within != a && own == t::UNIT {
            if let Some(t) = self.body_gives(it, within) {
                return Some(t);
            }
        }
        let a = within;
        let mut r = Sel { tr, args: a, im: 0, iargs: 0 };
        for h in [self.head(self.trargs(tr, &a)[0]), ANY] {
            let mut l = self.impls_for(tr, h, || Some(self.second(tr, a)));
            while let Some((c, im)) = l.next(self) {
                let mut b = vec![NONE; im.np as usize];
                if c == r.im || !self.matr(im.args, a, &mut b, im.rlx) {
                    continue;
                }
                let l = self.bounds.slice(im.b0 as usize, im.nb as usize);
                if im.par != 0 {
                    return None;
                }
                // Of impls only one holds for a type.
                if !self.bind_rest(l, &mut b, im.rlx, env, depth)
                    || !l.iter().all(|x| self.follows(x.tr, self.subst(x.args, &b), env, depth))
                {
                    continue;
                }
                if r.im != 0 {
                    return None;
                }
                (r.im, r.iargs) = (c, self.intern_tuple(&b));
            }
        }
        if r.im == 0 {
            return None;
        }
        let k = self.iitem(mkdef(d::ATYPE, it), tr);
        let (v, iargs) = self.slot(&r, k);
        (v != 0 && !self.is_default(&self.timpls[r.im as usize - 1], k)).then(|| {
            self.subst(v - 1, &[self.tuple_of(iargs), if own == t::UNIT { &[] } else { self.tuple_of(own) }].concat())
        })
    }
    /// Is concrete type `t` an instance of `p`? Binds the parameters of `p` in `b`.
    fn mat(&self, p: Ty, t: Ty, b: &mut [Ty]) -> bool {
        self.matr(p, t, b, 0)
    }
    /// The same where the parameters in `rlx` may be a type without a size.
    pub fn matr(&self, p: Ty, t: Ty, b: &mut [Ty], rlx: u64) -> bool {
        if !self.hasv(p) {
            return p == t;
        }
        if mods(p) != 0 {
            if mods(t) == 0 {
                return false;
            }
            let ((kp, ip), (kt, it)) = (self.deref(p), self.deref(t));
            return kp == kt && self.matr(ip, it, b, rlx);
        }
        if let Tk::Param(i) = self.tys[p as usize] {
            let x = &mut b[i as usize];
            if *x == NONE {
                *x = t;
            }
            return *x == t && !(mods(t) == 0 && (i > 63 || rlx >> i & 1 == 0) && self.lacking(t));
        }
        if let Tk::Proj(..) = self.tys[p as usize] {
            return true;
        } // compared when all parameters are bound
        if mods(t) != 0 {
            return false;
        }
        let mut list = |a: u32, c: u32, n: u32| {
            (0..n).all(|i| self.matr(self.tylist[(a + i) as usize], self.tylist[(c + i) as usize], b, rlx))
        };
        match (self.tys[p as usize], self.tys[t as usize]) {
            (Tk::Array(e, n), Tk::Array(f, m)) => {
                (n == m && n < LEN || n >= LEN && self.matr(n & !LEN, self.len_ty(m), b, rlx))
                    && self.matr(e, f, b, rlx)
            }
            (Tk::Slice(e), Tk::Slice(f)) => self.matr(e, f, b, rlx),
            (Tk::FnPtr(e, x), Tk::FnPtr(f, y)) => x == y && self.matr(e, f, b, rlx),
            (Tk::Dyn(x, e, m), Tk::Dyn(y, f, n)) => x == y && m == n && self.matr(e, f, b, rlx),
            (Tk::App(d, a, n), Tk::App(e, c, _)) => d == e && list(a, c, n),
            (Tk::Tuple(a, n), Tk::Tuple(c, m)) => n == m && list(a, c, n),
            _ => false,
        }
    }
    /// Does concrete type `t` have builtin trait `tr`?
    pub fn builtin(&self, tr: u32, t: Ty) -> bool {
        if mods(t) != 0 {
            return self.deref(t).0 != MUTREF;
        }
        let b = self.gp(t);
        if b & 4 != 0 {
            return b >> (3 + tr) & 1 != 0;
        }
        let list = |a: u32, n: u32| {
            let (mut c, mut l) = (true, true);
            for x in self.tylist.slice(a as usize, n as usize) {
                c &= self.builtin(COPY, *x);
                l &= self.builtin(CLONE, *x);
            }
            c as u8 | (l as u8) << 1
        };
        let r = match self.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if self.adts[a as usize].derive >> HAND != 0 => {
                (COPY..=CLONE).map(|i| (self.holds(i, t, 0) as u8) << i).sum()
            }
            Tk::Struct(a) | Tk::Enum(a) => self.adts[a as usize].derive,
            // Of something packed, copies of the fields are cloned.
            Tk::App(d, a, n) => {
                let l = list(a, n);
                let x = &self.adts[d as usize];
                x.derive & if x.repr & attr::PACKED != 0 { (l & 1) * 3 } else { l }
            }
            Tk::Tuple(a, n) => list(a, n),
            Tk::Closure(..) if self.coro(t).is_some() => 0,
            Tk::Closure(c, a) => {
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                let l: Vec<Ty> = self
                    .tylist
                    .slice(c.caps as usize, c.ncaps as usize)
                    .iter()
                    .map(|t| self.subst(*t, a))
                    .collect();
                if l.iter().any(|t| self.hasp(*t)) {
                    return false;
                }
                self.builtin(COPY, self.intern_tuple(&l)) as u8
                    | (self.builtin(CLONE, self.intern_tuple(&l)) as u8) << 1
            }
            Tk::FnDef(..) | Tk::FnPtr(_, _) | Tk::Val(..) => 3,
            Tk::Proj(..) => (COPY..=CLONE).map(|i| (self.by_opaque(i, t) as u8) << i).sum(),
            Tk::Array(e, _) => self.builtin(COPY, e) as u8 | (self.builtin(CLONE, e) as u8) << 1,
            _ => {
                if t == t::STR || t >= t::NPRIM {
                    0
                } else {
                    3
                }
            }
        };
        self.set_gp(t, b | 4 | r << 3); // racing workers write the same
        r >> tr & 1 != 0
    }
    /// Does an impl say if `t` has `Copy` or `Clone`?
    pub fn by_hand(&self, tr: u32, t: Ty) -> bool {
        self.adt(t)
            .is_some_and(|a| a.derive >> (HAND + tr) & 1 != 0 && (a.derive >> tr & 1 == 0 || self.odd_arg(t)))
    }
    /// Has `t` an argument without a size? `derive` says nothing of such a type, so an impl may.
    #[cold]
    pub fn odd_arg(&self, t: Ty) -> bool {
        let Tk::App(_, a, n) = self.tys[t as usize] else {
            return false;
        };
        self.tylist
            .slice(a as usize, n as usize)
            .iter()
            .any(|x| *x == t::STR || mods(*x) == 0 && matches!(self.tys[*x as usize], Tk::Slice(_) | Tk::Dyn(..)))
    }
    /// Does concrete type `t`, a struct or enum, have `tr` by `derive`?
    fn derived(&self, tr: u32, t: Ty) -> bool {
        self.adt(t).unwrap().derive >> tr & 1 != 0
            && if let Tk::App(_, a, n) = self.tys[t as usize] {
                self.tylist.slice(a as usize, n as usize).iter().all(|x| self.builtin(tr, *x))
            } else {
                true
            }
    }
    /// `t` with the associated types replaced that `env` tells: `S::Stack: List<Item = u8>`.
    #[cold]
    fn told(&self, mut t: Ty, env: &[Bound]) -> Ty {
        for _ in 0..8 {
            let old = t;
            for b in env
                .iter()
                .filter(|b| b.tr & BIND != 0 && b.tr < crate::fx::OPQ && b.args & LOCAL == 0)
            {
                let l = self.tuple_of(b.args);
                t = self.swap(t, self.intern(Tk::Proj(b.tr & !BIND, l[0])), l[1]);
            }
            if t == old || !self.hasj(t) {
                break;
            }
        }
        t
    }
    /// Do the bounds of associated type `it` of `whole` in its trait, or what these are bounds on in turn, say `args:
    /// tr`?
    #[cold]
    fn item_says(&self, it: u32, whole: Ty, tr: u32, args: Ty) -> bool {
        let x = &self.atys[it as usize];
        // An `impl Trait` is in no trait: its arguments are the parameters of the fn, and its bounds are about itself,
        // not about what it is.
        let opaque = self.opaque(it);
        let l = if opaque {
            if whole == t::UNIT {
                vec![]
            } else {
                self.tuple_of(whole).to_vec()
            }
        } else {
            let (a, own) = self.own_split(it, whole);
            let mut l = self.trargs(x.tr, &a).to_vec();
            if own != t::UNIT {
                l.extend(self.tuple_of(own));
            }
            l
        };
        let old = if opaque { show(false) } else { shown() };
        let mut said = self
            .bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .filter(|b| b.tr & BIND == 0)
            .map(|b| Bound { tr: b.tr, args: self.subst(b.args, &l) })
            .collect();
        self.supers(&mut said);
        show(old);
        said.contains(&Bound { tr, args })
    }
    /// Does `args: tr` follow from `env`, also with parameters in the types? Says no when that takes inference.
    pub fn follows(&self, tr: u32, args: Ty, env: &[Bound], depth: u32) -> bool {
        let args = if self.hasj(args) { self.told(args, env) } else { args };
        if env.iter().any(|b| (b.tr, b.args) == (tr, args)) {
            return true;
        }
        // Of a closure that is still being read `env` tells.
        if !self.hasp(args) && !(tr <= CLONE && self.unread(args)) {
            return self.holds(tr, args, depth);
        }
        if tr & BIND != 0 {
            let ((a, t), it) = (self.pair(args), tr & !BIND);
            // Both sides may name others: `B: Future<Output = A::Output>`.
            if self.hasj(args) {
                let l = self.led_in(args, env, depth);
                if l != args {
                    return self.follows(tr, l, env, depth + 1);
                }
            }
            return t & LOCAL == 0
                && (self
                    .output_of(it, a, env)
                    .is_some_and(|x| x == t || self.leads_to(x, t, env, depth))
                    || self
                        .type_by_impl(it, a, env, depth + 1)
                        .is_some_and(|x| x == t || self.led_in(x, env, depth) == t));
        }
        if (FNONCE..=FN).contains(&tr) {
            let (f, l) = self.pair(self.led_in(args, env, depth));
            return self.called_with(f, l).is_some_and(|x| x.0 as u32 > tr - FNONCE);
        }
        if self.hasc(args) && !self.unread(args) && self.flows(tr, args).is_some() {
            return true;
        }
        if depth > 32 || tr > CLONE && tr <= FN {
            return false;
        }
        if self.is_auto(tr) {
            let n = LEFT.with_borrow(|l| l.len());
            return self.auto(tr, args, env, &|_| None, &mut vec![]) == 2 && n == LEFT.with_borrow(|l| l.len());
        }
        if let (0, Tk::Proj(it, whole)) = (mods(args), self.tys[(args & BASE) as usize]) {
            if self.item_says(it, whole, tr, args) {
                return true;
            }
            if let Some(t) = self.type_by_impl(it, whole, env, depth + 1) {
                return self.follows(tr, t, env, depth + 1);
            }
        }
        if tr <= CLONE && !self.by_hand(tr, args) {
            let all = |a: u32, n: u32| {
                self.tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .all(|x| self.follows(tr, *x, env, depth + 1))
            };
            if mods(args) != 0 {
                return self.deref(args).0 != MUTREF;
            }
            return match self.tys[args as usize] {
                Tk::App(d, a, n) => self.adts[d as usize].derive >> tr & 1 != 0 && all(a, n),
                Tk::Tuple(a, n) => all(a, n),
                Tk::Array(e, _) => self.follows(tr, e, env, depth + 1),
                Tk::FnDef(..) | Tk::FnPtr(_, _) => true,
                // As what it captures; a coroutine never.
                Tk::Closure(c, a) if self.coro(args).is_none() && !self.unread(args) => {
                    let c = &self.clos[c as usize];
                    let a = self.tuple_of(a);
                    self.tylist
                        .slice(c.caps as usize, c.ncaps as usize)
                        .iter()
                        .all(|x| self.follows(tr, self.subst(*x, a), env, depth + 1))
                }
                _ => false,
            };
        }
        // An impl fits what an associated type in it is, as in `F: FnOnce1<Fut::Output>`.
        if self.hasj(args) {
            let l = self.led_in(args, env, depth);
            if l != args {
                return self.follows(tr, l, env, depth + 1);
            }
        }
        [self.head(self.trargs(tr, &args)[0]), ANY].into_iter().any(|h| {
            let mut l = self.impls_for(tr, h, || Some(self.second(tr, args)));
            while let Some((_, im)) = l.next(self) {
                let mut b = vec![NONE; im.np as usize];
                let l = self.bounds.slice(im.b0 as usize, im.nb as usize);
                if self.matr(im.args, args, &mut b, im.rlx)
                    && (!b.contains(&NONE) || self.bind_rest(l, &mut b, im.rlx, env, depth))
                    && l.iter().all(|x| self.follows(x.tr, self.subst(x.args, &b), env, depth + 1))
                {
                    return true;
                }
            }
            false
        })
    }
    /// What associated type `t`, which has parameters in it, is by `env` and the impls that fit.
    #[cold]
    fn led(&self, mut t: Ty, env: &[Bound], depth: u32) -> Ty {
        for depth in depth..32 {
            t = self.told(t, env);
            let (0, Tk::Proj(it, a)) = (mods(t), self.tys[(t & BASE) as usize]) else {
                break;
            };
            let Some(y) = self.type_by_impl(it, a, env, depth + 1) else {
                break;
            };
            t = y;
        }
        t
    }
    /// Is associated type `x`, which has parameters in it, `t` by `env` and the impls that fit?
    #[cold]
    fn leads_to(&self, mut x: Ty, t: Ty, env: &[Bound], depth: u32) -> bool {
        for depth in depth..32 {
            let (0, Tk::Proj(it, a)) = (mods(x), self.tys[(x & BASE) as usize]) else {
                return false;
            };
            let Some(y) = self.type_by_impl(it, a, env, depth + 1) else {
                return false;
            };
            x = if y == t { y } else { self.told(y, env) };
            if x == t {
                return true;
            }
        }
        false
    }
    #[inline]
    pub fn is_auto(&self, tr: u32) -> bool {
        tr >= NBT && tr & BIND == 0 && self.traits[tr as usize].auto
    }
    /// Is this trait one of those that all types implement, or all tuples, without anyone saying so? With what `La`
    /// that is.
    pub fn innate(&self, tr: u32) -> Option<La> {
        let l = self.traits[tr as usize].lang;
        [La::POINTEE, La::DISCR, La::TUPLE, La::DESTRUCT, La::TRYDYN]
            .into_iter()
            .find(|x| *x as u8 + 1 == l)
    }
    /// The associated type of such a trait for type `t` without parameters: of `Pointee` the metadata, of
    /// `DiscriminantKind` the type of the discriminant.
    #[cold]
    pub fn innate_type(&self, la: La, t: Ty) -> Ty {
        if la == La::DISCR {
            return self.adt(t).filter(|a| a.is_enum()).map_or(t::U8, |a| {
                if a.repr >> attr::INT == 0 {
                    t::ISIZE
                } else {
                    a.repr >> attr::INT
                }
            });
        }
        if !self.no_size(t) {
            return t::UNIT;
        }
        let t = self.end_of(t);
        if !self.is_dyn(t) {
            return t::USIZE;
        }
        let m = self.lang[La::DYNMETA as usize];
        if m == 0 {
            fail(0, "unsupported: the metadata of a trait object: core has no `DynMetadata`");
        }
        self.intern_app(m, &[t])
    }
    /// Is this `FnPtr`, which exactly the fn pointers implement?
    pub fn fn_ptr_trait(&self, tr: u32) -> bool {
        self.traits[tr as usize].is(La::FNPTR)
    }
    /// Does auto trait `tr` hold for `t`, given `env`? 0 no, 1 not known yet, 2 yes. An impl for the type constructor
    /// decides; without one, it is what all that a value holds has. `caps`: captures of a closure in the body being
    /// read. `seen`: goals around this one, or found to hold. One that comes up again holds.
    pub fn auto(
        &self,
        tr: u32,
        t: Ty,
        env: &[Bound],
        caps: &dyn Fn(Ty) -> Option<Vec<Ty>>,
        seen: &mut Vec<(u32, Ty)>,
    ) -> u8 {
        // Of a `dyn` type that gives no associated type.
        if self.traits[tr as usize].is(La::TRYDYN) {
            return if t & LOCAL != 0 {
                1
            } else if env.iter().any(|b| (b.tr, b.args) == (tr, t))
                || self.is_dyn(t) && matches!(self.tys[t as usize], Tk::Dyn(d, _, _) if self.shape(d).1.is_empty())
            {
                2
            } else {
                0
            };
        }
        if let Some(l) = self.innate(tr) {
            return if l != La::TUPLE
                || t & LOCAL == 0 && mods(t) == 0 && (t == t::UNIT || matches!(self.tys[t as usize], Tk::Tuple(..)))
                || env.iter().any(|b| (b.tr, b.args) == (tr, t))
            {
                2
            } else {
                0
            };
        }
        if t & LOCAL != 0 {
            return 1;
        }
        if seen.contains(&(tr, t)) || env.iter().any(|b| (b.tr, b.args) == (tr, t)) {
            return 2;
        }
        // `Sized`, which only bounds on other types than parameters say.
        if tr == self.lang[La::TSIZED as usize] {
            return !(self.lacking(t) || self.open_proj(t)) as u8 * 2;
        }
        let n = seen.len();
        let up = Above::new(self, tr, t, n == 0);
        seen.push((tr, t));
        let r = self.auto1(tr, t, env, caps, seen);
        drop(up);
        // What was taken to hold on the way to a no may not.
        if r == 0 {
            seen.truncate(n);
        }
        r
    }
    fn auto1(
        &self,
        tr: u32,
        t: Ty,
        env: &[Bound],
        caps: &dyn Fn(Ty) -> Option<Vec<Ty>>,
        seen: &mut Vec<(u32, Ty)>,
    ) -> u8 {
        if self.fn_ptr_trait(tr) {
            return matches!(self.tys[(t & BASE) as usize], Tk::FnPtr(_, _) if mods(t) == 0) as u8 * 2;
        }
        let h = self.head(t);
        for h in [h, ANY] {
            let mut c = self.names.get(TROWN | tr, HEAD | h).val;
            let any = c != 0 && h != ANY;
            let mut r = 0;
            while c != 0 {
                let im = self.timpls[c as usize - 1];
                let mut b = vec![NONE; im.np as usize];
                let l = self.bounds.slice(im.b0 as usize, im.nb as usize);
                if !self.matr(im.args, t, &mut b, im.rlx) {
                    c = im.next;
                    continue;
                }
                // How a closure is called is not known here before its fn has been read: nobody may ask, as the answer
                // would be kept. `Fx` does it, see `LEFT`.
                if !im.neg
                    && l.iter().any(|x| matches!(x.tr & !BIND, FNONCE..=FN) || x.tr == BIND | OUTPUT)
                    && b.iter().any(|t| *t != NONE && self.unread(*t))
                {
                    LEFT.with_borrow_mut(|l| {
                        if !l.contains(&(tr, t)) {
                            l.push((tr, t));
                        }
                    });
                    r = 2;
                } else if !b.contains(&NONE) || self.bind_rest(l, &mut b, im.rlx, env, 0) {
                    let x = if im.neg {
                        0
                    } else {
                        l.iter()
                            .map(|x| {
                                let a = self.subst(x.args, &b);
                                if self.is_auto(x.tr) {
                                    self.auto(x.tr, a, env, caps, seen)
                                } else if a & LOCAL != 0 {
                                    1
                                } else {
                                    self.follows(x.tr, a, env, 0) as u8 * 2
                                }
                            })
                            .min()
                            .unwrap_or(2)
                    };
                    // One that says no is not outdone by another.
                    if im.neg {
                        return 0;
                    }
                    r = r.max(x);
                }
                c = im.next;
            }
            // For fn pointers core has one of `Unpin`, for `fn(*const T)`, and one for `*const T` with a pattern.
            if any
                && !(mods(t) == 0
                    && match self.tys[t as usize] {
                        Tk::FnPtr(_, _) => true,
                        Tk::App(a, ..) => a == self.lang[La::PATTERN as usize],
                        _ => false,
                    })
                || r != 0
            {
                return r;
            }
        }
        let mut all = |l: &[Ty]| {
            let mut r = 2;
            for x in l {
                r = r.min(self.auto(tr, *x, env, caps, seen));
                if r == 0 {
                    break;
                }
            }
            r
        };
        if mods(t) != 0 {
            return all(&[self.deref(t).1]);
        }
        match self.tys[t as usize] {
            Tk::Prim if t == t::STR => all(&[self.intern(Tk::Slice(t::U8))]),
            Tk::Prim | Tk::Val(..) | Tk::FnDef(..) | Tk::FnPtr(_, _) => 2,
            // An opaque type has those of the type it is, which is known after all bodies.
            Tk::Proj(it, a) if self.opaque(it) => {
                if shown() {
                    self.auto(tr, self.reveal(it, a), env, caps, seen)
                } else {
                    GRANTED.set(true);
                    2
                }
            }
            // What its trait says of it, or else what it is by an impl.
            Tk::Proj(it, whole) => {
                if self.item_says(it, whole, tr, t) {
                    return 2;
                }
                // What bounds say that it is, or a type in it: `S: Service<R, Future = F>` with `F: Send`.
                let said = self.told_by_items(self.led_in(t, env, 0));
                if said != t {
                    return self.auto(tr, said, env, caps, seen);
                }
                if let Some(t) = self.type_by_impl(it, whole, env, 1) {
                    return self.auto(tr, t, env, caps, seen);
                }
                // What a closure of the body being read returns may tell it: see `LEFT`.
                if self.unread(whole) {
                    LEFT.with_borrow_mut(|l| {
                        if !l.contains(&(tr, t)) {
                            l.push((tr, t));
                        }
                    });
                    return 2;
                }
                // Of one that names an opaque type, once it is known what that is.
                let own: Vec<Ty> = (0..t::params()).map(|i| t::PARAM0 + i).collect();
                let real = if shown() { self.subst(t, &own) } else { t };
                if real != t {
                    self.auto(tr, real, env, caps, seen)
                } else {
                    0
                }
            }
            Tk::Ptr(_) | Tk::Param(_) => 0,
            Tk::Array(e, _) | Tk::Slice(e) => all(&[e]),
            Tk::Dyn(..) => self.dyn_bounds(t).contains(&Bound { tr, args: t }) as u8 * 2,
            Tk::Tuple(a, n) => all(self.tylist.slice(a as usize, n as usize)),
            Tk::App(d, a, n) if d == self.lang[La::PHANTOM as usize] => all(self.tylist.slice(a as usize, n as usize)),
            Tk::Closure(c, _) if tr == self.lang[La::UNPIN as usize] && self.clos[c as usize].kind >= CORO => {
                matches!(self.clos[c as usize].kind, GENR | COR) as u8 * 2
            }
            // The captures are a tuple in rustc: one step more.
            Tk::Closure(c, a) => {
                let _up = Above::new(self, tr, NONE, false);
                match caps(t) {
                    Some(l) => all(&l),
                    None => {
                        let c = &self.clos[c as usize];
                        let a = self.tuple_of(a);
                        let l = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize);
                        all(&l(c.real, if c.kind >= CORO { c.st } else { c.ncaps })
                            .iter()
                            .chain(l(c.inner.0, c.inner.1))
                            .map(|t| self.subst(*t, a))
                            .collect::<Vec<_>>())
                    }
                }
            }
            Tk::Struct(a) if self.adts[a as usize].repr & crate::attr::FOREIGN != 0 => 0,
            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => match caps(t) {
                Some(l) => all(&l),
                None => all(&self.all_fields(t).iter().map(|x| x.2).collect::<Vec<_>>()),
            },
        }
    }
    /// The error where `t: tr` does not hold.
    #[cold]
    pub fn unmet(&self, tr: u32, t: Ty) -> String {
        let mut l = if t & LOCAL != 0 {
            t::UNIT
        } else {
            self.trargs(tr, &t)[0]
        };
        if let (0, Tk::Proj(it, a)) = (mods(l), self.tys[(l & BASE) as usize]) {
            if self.opaque(it) && shown() && !self.hasp(a) && self.atys[it as usize].hid != 0 {
                l = self.reveal(it, a);
            }
        }
        let co = self.coro(l).map(|c| {
            if self.clos[c.0 as usize].kind == CORO {
                "future"
            } else {
                "coroutine"
            }
        });
        match (self.name(self.traits[tr as usize].name), co) {
            ("Send", Some(n)) => format!("{n} cannot be sent between threads safely"),
            ("Sync", Some(n)) => format!("{n} cannot be shared between threads safely"),
            _ => format!("the trait bound `{}` is not satisfied", self.brname(tr, t)),
        }
    }
    /// The questions in `leaks`, once opaque types are known.
    #[cold]
    pub fn leaked(&self) {
        let mut l = std::mem::take(&mut *self.leaks.lock().unwrap());
        l.sort_by_key(|x| (x.0, x.1));
        for (tk, tr, t, env) in l {
            if self.auto(tr, t, &env, &|_| None, &mut vec![]) != 2 {
                fail(tk, self.unmet(tr, t));
            }
        }
    }
    /// The same for a type without parameters, remembered.
    fn auto_held(&self, tr: u32, t: Ty) -> bool {
        let h = mix((tr as u64) << 32 | t as u64, 0x9E37_79B9_7F4A_7C15);
        let eq = |i: u32| {
            let x = &self.sels[i as usize];
            (x.tr, x.args) == (tr, t)
        };
        let i = self.selmap.find(h, eq).unwrap_or_else(|| {
            let was = GRANTED.replace(false);
            let im = (self.auto(tr, t, &[], &|_| None, &mut vec![]) == 2) as u32;
            if im != 0 && GRANTED.get() {
                self.leaks.lock().unwrap().push((0, tr, t, vec![]));
            }
            GRANTED.set(was);
            self.selmap.add(h, eq, || self.sels.push(Sel { tr, args: t, im, iargs: 0 }))
        });
        self.sels[i as usize].im != 0
    }
    /// Is `args: tr` true for concrete types?
    pub fn holds(&self, tr: u32, args: Ty, depth: u32) -> bool {
        if self.is_auto(tr) {
            self.auto_held(tr, args)
        } else if tr & BIND != 0 {
            let (a, t) = self.pair(args);
            self.try_proj(tr & !BIND, a) == Some(t)
        } else if tr <= CLONE && !self.by_hand(tr, args) {
            if self.adt(args).is_some_and(|a| a.derive >> HAND != 0) {
                self.derived(tr, args)
            } else {
                self.builtin(tr, args)
            }
        } else if tr > CLONE && tr <= FN {
            let (f, a) = self.pair(args);
            match self.callable(f) {
                Some((k, p, _)) => k as u32 > tr - FNONCE && p == a,
                None => self.sel(tr, args, depth).im != 0 || self.by_opaque(tr, args),
            }
        } else {
            self.sel(tr, args, depth).im != 0 || self.by_opaque(tr, args)
        }
    }
    /// Do the bounds of the opaque type that `args` is about say `args: tr`?
    #[cold]
    #[inline(never)]
    fn by_opaque(&self, tr: u32, args: Ty) -> bool {
        let l = self.trargs(tr, &args)[0];
        let Tk::Proj(it, a) = self.tys[(l & BASE) as usize] else {
            return false;
        };
        if mods(l) != 0 || !self.opaque(it) {
            return false;
        }
        let (x, a) = (&self.atys[it as usize], self.tuple_of(a));
        let mut l: Vec<Bound> = self
            .bounds
            .slice(x.b0 as usize, x.nb as usize)
            .iter()
            .map(|b| Bound { tr: b.tr, args: self.subst(b.args, a) })
            .collect();
        let mut i = 0;
        while i < l.len() {
            let b = l[i];
            i += 1;
            if (b.tr, b.args) == (tr, args) {
                return true;
            }
            if b.tr & BIND != 0 {
                continue;
            }
            let t = &self.traits[b.tr as usize];
            for s in self.bounds.slice(t.b0 as usize, t.na as usize) {
                let s = Bound { tr: s.tr, args: self.subst(s.args, self.trargs(b.tr, &b.args)) };
                if !l.contains(&s) {
                    l.push(s);
                }
            }
        }
        false
    }
    /// The impl that proves `args: tr` for concrete types, if any.
    pub fn select(&self, tr: u32, args: Ty, depth: u32) -> Option<Sel> {
        let s = self.sel(tr, args, depth);
        if s.im != 0 && s.im != VIRT {
            Some(Sel { iargs: self.known(s.iargs), ..s })
        } else {
            None
        }
    }
    #[inline]
    fn sel(&self, tr: u32, args: Ty, depth: u32) -> Sel {
        let h = mix((tr as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15);
        let eq = |i: u32| {
            let x = &self.sels[i as usize];
            (x.tr, x.args) == (tr, args)
        };
        if let Some(i) = self.selmap.find(h, eq) {
            return self.sels[i as usize];
        }
        let (s, last) = Goals::with(self, tr, args, || self.find_impl(tr, args, depth));
        // Nor is it the last word that there is no impl for a closure, see `no_proj`.
        if last && (s.im != 0 || shown() || !self.hasc(args)) {
            self.selmap.add(h, eq, || self.sels.push(s));
        }
        s
    }
    /// Some impls have become known: asks again for which there was none, of what was asked from number `from` on. Only
    /// one thread runs.
    #[cold]
    pub fn select_again(&self, from: usize) {
        loop {
            let mut new = false;
            for i in from..self.sels.len() {
                let x = self.sels[i];
                if x.im != 0 {
                    continue;
                }
                let (s, _) = Goals::with(self, x.tr, x.args, || self.find_impl(x.tr, x.args, 0));
                if s.im != 0 {
                    *self.sels.at(i) = s;
                    new = true;
                }
            }
            if !new {
                return;
            }
        }
    }
    /// The arguments with which impl `im` is one for `args`.
    #[inline]
    pub fn fit(&self, im: &TImpl, args: Ty, depth: u32) -> Option<Vec<Ty>> {
        let mut b = vec![NONE; im.np as usize];
        // An associated type, also one in the header, is there only if the other bounds hold.
        let holds = |b: &[Ty], assoc: bool| {
            self.bounds
                .slice(im.b0 as usize, im.nb as usize)
                .iter()
                .filter(|x| self.hasj(x.args) == assoc)
                .all(|x| self.holds(x.tr, self.subst(x.args, b), depth + 1))
        };
        (self.matr(im.args, args, &mut b, im.rlx)
            && (!b.contains(&NONE)
                || self.bind_rest(self.bounds.slice(im.b0 as usize, im.nb as usize), &mut b, im.rlx, &[], depth))
            && (!self.hasj(im.args)
                || holds(&b, false)
                    && (!self.projects(im.args, 1) || holds(&b, true))
                    && self.subst(im.args, &b) == args)
            && holds(&b, false)
            && holds(&b, true))
        .then_some(b)
    }
    /// Does impl `c` specialize impl `p` (numbers + 1)?
    #[cold]
    pub fn descends(&self, mut c: u32, p: u32) -> bool {
        // A constant in a type may ask before `inherit` has looked at the impls.
        let fits = |a: u32, b: u32| {
            let (a, b) = (&self.timpls[a as usize - 1], &self.timpls[b as usize - 1]);
            self.matr(b.args, a.args, &mut vec![NONE; b.np as usize], b.rlx)
        };
        if self.feat(crate::mac::SPECIAL)
            && self.timpls[c as usize - 1].par | self.timpls[p as usize - 1].par == 0
            && fits(c, p)
            && !fits(p, c)
        {
            return true;
        }
        loop {
            c = self.timpls[c as usize - 1].par;
            if c == p || c == 0 {
                return c == p;
            }
        }
    }
    /// The definition of item `k` of the trait that the impl selected by `s` has or inherits, 0 if none, and the
    /// arguments of the impl that it is in.
    #[inline]
    fn slot(&self, s: &Sel, k: u32) -> (Def, Ty) {
        let im = &self.timpls[s.im as usize - 1];
        let v = self.iitems[(im.items + k) as usize];
        if v != 0 || im.par == 0 {
            return (v, s.iargs);
        }
        self.inherited(im, s, k)
    }
    #[cold]
    #[inline(never)]
    fn inherited(&self, im: &TImpl, s: &Sel, k: u32) -> (Def, Ty) {
        let (p, v) = self.climb(im.par, k);
        if v == 0 {
            return (0, s.iargs);
        }
        let b = self.fit(&self.timpls[p as usize - 1], s.args, 0).unwrap();
        (v, self.known(self.intern_tuple(&b)))
    }
    /// The first impl with item `k` from impl `p` (its number + 1) upwards, and the item, or 0.
    pub fn climb(&self, mut p: u32, k: u32) -> (u32, Def) {
        loop {
            let im = &self.timpls[p as usize - 1];
            let v = self.iitems[(im.items + k) as usize];
            if v != 0 || im.par == 0 {
                return (p, v);
            }
            p = im.par;
        }
    }
    /// Is item `k` of an impl `default`?
    pub fn is_default(&self, im: &TImpl, k: u32) -> bool {
        im.part
            || im.dfl && {
                let t = &self.traits[im.tr as usize];
                self.iitems[(im.items + t.nf + t.nc + t.nt + k) as usize] != 0
            }
    }
    /// A wrong object type may be why.
    #[cold]
    fn too_deep(&self, tr: u32, args: Ty) -> ! {
        self.check_dyns();
        fail(0, format!("overflow evaluating the requirement `{}`", self.brname(tr, args)))
    }
    #[inline(never)]
    fn find_impl(&self, tr: u32, args: Ty, depth: u32) -> Sel {
        if self.flows(tr, args).is_some() {
            return Sel { tr, args, im: VIRT, iargs: NONE };
        }
        if depth > self.deep() {
            self.too_deep(tr, args);
        }
        let h = self.head(self.trargs(tr, &args)[0]);
        let mut r = Sel { tr, args, im: 0, iargs: 0 };
        if self.virt(tr, args) && self.dyn_types(tr, args, depth)
            || self.traits[tr as usize].is(La::UNSIZE) && self.unsizes(args)
            || self.traits[tr as usize].is(La::TRANSMUTE) && self.transmutes(args)
            || self.traits[tr as usize].is(La::STRUCTEQ)
                && mods(args) == 0
                && self.adt(args).is_some_and(|a| a.der & 1 != 0)
        {
            r.im = VIRT;
            return r;
        }
        for h in [h, ANY] {
            let mut l = self.impls_for(tr, h, || Some(self.second(tr, args)));
            while let Some((c, im)) = l.next(self) {
                if let Some(b) = self.fit(&im, args, depth) {
                    // Of several the one that specializes the others.
                    if r.im != 0
                        && !self.traits[tr as usize].may_overlap()
                        && !self.descends(c, r.im)
                        && !self.descends(r.im, c)
                    {
                        if self.leaks(&im, args, depth) {
                            continue;
                        }
                        if self.leaks(&self.timpls[r.im as usize - 1], args, depth) {
                            (r.im, r.iargs) = (c, self.intern_tuple(&b));
                            continue;
                        }
                        self.two_impls(c, r.im, tr, args);
                    }
                    if r.im == 0 || self.descends(c, r.im) {
                        (r.im, r.iargs) = (c, self.intern_tuple(&b));
                    }
                }
            }
        }
        r
    }
    /// Fails because impls `c` and `d` both fit. Those for the same are an error of the later one.
    #[cold]
    fn two_impls(&self, c: u32, d: u32, tr: u32, args: Ty) -> ! {
        let (a, b) = (&self.timpls[c.min(d) as usize - 1], &self.timpls[c.max(d) as usize - 1]);
        if a.args == b.args && a.nb == 0 && b.nb == 0 && c.min(d) > self.base.timpls {
            fail(
                b.tok,
                format!(
                    "conflicting implementations of trait `{}` for type `{}`",
                    self.name(self.traits[tr as usize].name),
                    self.tyname(self.trargs(tr, &b.args)[0])
                ),
            );
        }
        fail(b.tok, format!("multiple impls satisfy `{}`", self.brname(tr, args)))
    }
    pub fn coind(&self, tr: u32) -> bool {
        tr & BIND == 0 && self.traits[tr as usize].is_coinductive()
    }
    pub fn brname(&self, tr: u32, args: Ty) -> String {
        if tr & BIND != 0 {
            let (a, t) = self.pair(args);
            return format!("{} == {}", self.tyname(self.intern(Tk::Proj(tr & !BIND, a))), self.tyname(t));
        }
        let l = if args & LOCAL != 0 { &[] } else { self.trargs(tr, &args) };
        let n = self.name(self.traits[tr as usize].name);
        match l {
            [] => n.into(),
            [s] => format!("{}: {n}", self.tyname(*s)),
            [s, r @ ..] => format!(
                "{}: {n}<{}>",
                self.tyname(*s),
                r.iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", ")
            ),
        }
    }
    /// What a call of trait fn `f` with concrete arguments (a tuple type) calls: a plain fn, or Err(instance).
    /// Is `t` the type `s`, or that of its last field, or the last field of that and so on?
    #[cold]
    pub fn ends_in(&self, mut s: Ty, t: Ty) -> bool {
        // A struct has a size only if its last field has one.
        while s != t {
            if s & LOCAL != 0 || s < t::NPRIM || mods(s) != 0 {
                return false;
            }
            s = self.tail_type(s);
        }
        true
    }
    /// Does fn `f` say `PointeeSized` of a type parameter? `?Sized` asks for something whose size a pointer tells.
    #[cold]
    pub fn any_pointee(&self, f: &Func) -> bool {
        let said = |mut q: u32, end: u32| {
            while q < end && !(end == u32::MAX && matches!(self.tok(q) & 63, k::LC | k::SEMI | k::EOF)) {
                if self.tok(q) == tok(k::IDENT, crate::lex::s::POINTEE_SIZED) {
                    return true;
                }
                q += 1;
            }
            false
        };
        let of = f.of_trait().map_or(0, |t| self.traits[t as usize].tok);
        [f.igt, f.gt].iter().any(|q| {
            *q != 0 && {
                let q = q & !GC;
                said(q, self.skip_angles(q))
            }
        }) || f.sig != 0 && said(f.sig + (self.tok(f.sig) >> 6) + 1, u32::MAX)
            || of != 0 && said(of, u32::MAX)
    }
    /// Does one of these bounds say that `t` is `Sized`?
    #[cold]
    pub fn asks_size(&self, t: Ty, l: &[Bound]) -> bool {
        l.iter().any(|b| {
            b.tr & BIND == 0
                && self.ends_in(self.bself(b), t)
                && (b.tr == self.lang[La::TSIZED as usize] || self.self_sized(b.tr))
        })
    }
    /// The same for the associated type `t`, also by what is above the traits in `l`, or do they say which type it is?
    #[cold]
    pub fn proj_size(&self, t: Ty, l: &[Bound]) -> bool {
        let Tk::Proj(it, _) = self.tys[t as usize] else {
            return false;
        };
        let mut l = l.to_vec();
        self.supers(&mut l);
        // `trait A: Deref<Target: Sized>`
        for i in 0..l.len() {
            let Bound { tr, args } = l[i];
            if tr & BIND != 0 {
                continue;
            }
            let x = self.traits[tr as usize];
            l.extend(
                self.bounds
                    .slice((x.b0 + x.ns) as usize, (x.na - x.ns) as usize)
                    .iter()
                    .map(|s| Bound { tr: s.tr, args: self.subst(s.args, self.trargs(tr, &args)) }),
            );
        }
        self.asks_size(t, &l) || l.iter().any(|b| b.tr == BIND | it)
    }
    /// Must what implements `tr` be `Sized`?
    pub fn self_sized(&self, tr: u32) -> bool {
        let t = &self.traits[tr as usize];
        tr <= CLONE
            || t.sized
            || self
                .bounds
                .slice(t.b0 as usize, t.ns as usize)
                .iter()
                .any(|b| b.tr & BIND == 0 && self.self_sized(b.tr))
    }
    /// Does type `t`, in a trait, hold `Self` by value, or is it `Self` if `top`?
    pub fn holds_self(&self, t: Ty, top: bool) -> bool {
        if t == NONE || t & LOCAL != 0 || !self.hasp(t) {
            return false;
        }
        if t & BASE == t::PARAM0 {
            return top && mods(t) == 0;
        }
        match self.tys[(t & BASE) as usize] {
            Tk::Array(e, _) | Tk::Slice(e) => self.holds_self(e, true),
            Tk::Ptr(e) => self.holds_self(e, false),
            Tk::App(d, a, n) => (0..n).any(|i| {
                let x = self.tylist[(a + i) as usize];
                self.holds_self(x, false) || self.holds_self(x, true) && !crate::fx::relaxed(self, d, i)
            }),
            Tk::Tuple(a, n) => {
                (0..n).any(|i| self.holds_self(self.tylist[(a + i) as usize], i + 1 != n || top && mods(t) == 0))
            }
            _ => false,
        }
    }
    pub fn resolve(&self, f: u32, args: Ty, depth: u32) -> Result<u32, u32> {
        let (m, l) = self.resolved(f, args);
        if l == NONE {
            Ok(m)
        } else {
            Err(self.instance(m, l, depth))
        }
    }
    /// Is `t` the type of an async block? Its number and arguments.
    pub fn coro(&self, t: Ty) -> Option<(u32, Ty)> {
        if mods(t) != 0 {
            return None;
        }
        match self.tys[t as usize] {
            Tk::Closure(c, a) if self.clos[c as usize].kind >= CORO => Some((c, a)),
            _ => None,
        }
    }
    /// The trait that a coroutine of such a kind has of itself.
    pub fn flow_tr(kind: u8) -> La {
        match kind {
            CORO => La::FUTURE,
            GENR => La::ITERATOR,
            AGEN => La::AITER,
            _ => La::COROUTINE,
        }
    }
    /// `args` of trait `tr`, if its type is a coroutine that has the trait of itself.
    #[inline]
    pub fn flows(&self, tr: u32, args: Ty) -> Option<(u32, Ty)> {
        if self.traits[tr as usize].lang == 0 {
            None
        } else {
            self.flows1(tr, args)
        }
    }
    fn flows1(&self, tr: u32, args: Ty) -> Option<(u32, Ty)> {
        let l = self.traits[tr as usize].lang;
        if ![La::FUTURE, La::ITERATOR, La::FUSED, La::COROUTINE, La::AITER]
            .iter()
            .any(|x| *x as u8 + 1 == l)
        {
            return None;
        }
        let (me, arg) = if l == La::COROUTINE as u8 + 1 {
            self.pair(args)
        } else {
            (args, NONE)
        };
        let (c, a) = self.coro(me)?;
        let x = &self.clos[c as usize];
        let of = Self::flow_tr(x.kind);
        (of as u8 + 1 == l && (arg == NONE || self.subst(self.pair(x.params).1, self.tuple_of(a)) == arg)
            || of == La::ITERATOR && l == La::FUSED as u8 + 1)
            .then_some((c, a))
    }
    /// The associated type `it` of trait `tr` for one of `kind` with `Clo::ret`.
    pub fn flow_ty(&self, kind: u8, ret: Ty, tr: u32, it: u32) -> Ty {
        if kind < COR {
            ret
        } else {
            let (y, r) = self.pair(ret);
            if it == self.traits[tr as usize].t0 {
                y
            } else {
                r
            }
        }
    }
    /// The definition that trait fn `f` applied to `args` means, and its arguments, `NONE` if it has none.
    pub fn resolved(&self, f: u32, args: Ty) -> (u32, Ty) {
        let Tk::Tuple(a, n) = self.tys[args as usize] else {
            unreachable!()
        };
        let l = self.tylist.slice(a as usize, n as usize);
        let tr = self.fns[f as usize].tr - 1;
        let t = self.traits[tr as usize];
        let f = if f == FCLONE { t.f0 } else { f };
        let (own, rest) = l.split_at(t.np as usize);
        let ta = if t.np == 1 { own[0] } else { self.intern_tuple(own) };
        if let Some((c, a)) = self.flows(tr, ta) {
            return if f == t.f0 { (CLOF | c, a) } else { (f, args) };
        }
        if tr == CLONE && !self.by_hand(CLONE, ta) {
            return if f == t.f0 { (FCLONE, ta) } else { (f, args) };
        }
        if t.auto && self.fn_ptr_trait(tr) && self.holds(tr, ta, 0) {
            let f0 = &self.fns[f as usize];
            return if f0.body != 0 { (f, args) } else { (FADDR, f0.ret) };
        }
        if tr.wrapping_sub(FNONCE) <= FN - FNONCE && self.callable(l[0]).is_some() {
            return (FSPREAD, self.intern_tuple(&[l[0], l[1], FKIND[(tr - FNONCE) as usize]]));
        }
        let Some(s) = self.select(tr, ta, 0) else {
            if self.virt(tr, ta) || t.is(La::TRANSMUTE) {
                return (f, args);
            }
            fail(0, self.unmet(tr, ta))
        };
        let (m, iargs) = self.slot(&s, f - t.f0);
        if m == 0 {
            return (f, args);
        }
        let Tk::Tuple(a, n) = self.tys[iargs as usize] else {
            unreachable!()
        };
        let k = n + rest.len() as u32;
        if k == 0 {
            return (di(m) as u32, NONE);
        }
        (
            di(m) as u32,
            if rest.is_empty() {
                iargs
            } else {
                self.intern_tuple(&Few::new(0, k, |i| {
                    if i < n {
                        self.tylist[(a + i) as usize]
                    } else {
                        rest[(i - n) as usize]
                    }
                }))
            },
        )
    }
    /// The definition, with its arguments, of const `c` applied to `args`.
    pub fn resolve_const(&self, c: u32, args: Ty) -> (u32, Ty) {
        let k = &self.consts[c as usize];
        if k.tr == 0 || k.tr & IMPLF != 0 {
            return (c, args);
        }
        let tr = k.tr - 1;
        let Tk::Tuple(a, _) = self.tys[args as usize] else {
            unreachable!()
        };
        let ta = if k.np == 1 { self.tylist[a as usize] } else { args };
        let Some(s) = self.select(tr, ta, 0) else {
            fail(0, self.unmet(tr, ta))
        };
        let (m, iargs) = self.slot(&s, self.iitem(mkdef(d::CONST, c), tr));
        if m == 0 {
            (c, args)
        } else {
            (di(m) as u32, iargs)
        }
    }
    /// Pushes a pointer level.
    #[inline]
    pub fn ptr_to(&self, t: Ty, m: u32) -> Ty {
        let ms = mods(t);
        if ms >> 3 == 0 {
            return if ms == 0 { t | m << 24 } else { t | m << 27 };
        }
        if t & LOCAL != 0 {
            fail(0, "pointer to inferred type nested too deeply");
        }
        self.intern(Tk::Ptr(t)) | m << 24
    }
    /// Is it an associated type that may have no size?
    #[inline]
    pub fn open_proj(&self, t: Ty) -> bool {
        mods(t) == 0
            && t & LOCAL == 0
            && self.hasj(t)
            && matches!(self.tys[t as usize], Tk::Proj(it, _) if self.atys[it as usize].rlx)
    }
    /// Has a value of this (global) type no size of its own?
    #[inline]
    pub fn no_size(&self, t: Ty) -> bool {
        t >= t::STR && mods(t) == 0 && self.tail(t).wrapping_sub(LEN_TAIL) < 2
    }
    /// The same, also of types of `extern` blocks, whose pointers are like those to others.
    pub fn lacking(&self, t: Ty) -> bool {
        t >= t::STR && mods(t) == 0 && self.tail(t) >= LEN_TAIL
    }
    /// Does a bound begin at `q` that takes `Sized` away: `?Sized`, or one of the traits above it in the hierarchy,
    /// which only core and programs with a feature name?
    pub fn relaxing(&self, q: u32) -> bool {
        let t = self.tok(q);
        t == crate::lex::odd::QUEST
            || t & 63 == k::IDENT
                && matches!(t >> 6, crate::lex::s::POINTEE_SIZED | crate::lex::s::META_SIZED)
                && (crate::inside() || !self.own(q) || self.writes("sized_hierarchy"))
    }
    /// What is at the end of values of the (global) type `t`, no pointer: `SIZED`, `LEN_TAIL`, `DYN_TAIL`, or
    /// `OPEN_TAIL` if that depends on an argument.
    #[inline]
    pub fn tail(&self, t: Ty) -> u8 {
        let c = unsafe { AtomicU8::from_ptr(self.tails.spot(t as usize)).load(Relaxed) };
        if c != 0 {
            c
        } else {
            self.find_tail(t)
        }
    }
    #[cold]
    #[inline(never)]
    fn find_tail(&self, t: Ty) -> u8 {
        let mut u = t;
        let mut n = 0;
        let c = loop {
            n += 1;
            // Endless: an error once its layout is needed.
            if n > 200 {
                return SIZED;
            }
            match self.tys[u as usize] {
                _ if u == t::STR => break LEN_TAIL,
                Tk::Slice(_) => break LEN_TAIL,
                Tk::Dyn(..) => break DYN_TAIL,
                Tk::Struct(a) if self.adts[a as usize].repr & crate::attr::FOREIGN != 0 => break THIN_TAIL,
                // Not kept while the fields are not known.
                Tk::App(a, ..) | Tk::Struct(a) if self.adts[a as usize].state != 2 => return SIZED,
                Tk::Tuple(a, n)
                    if n != 0 && {
                        let x = self.tylist[(a + n - 1) as usize];
                        mods(x) == 0 && x >= t::STR && self.tail(x) == SIZED && self.tail_unknown(x)
                    } =>
                {
                    return SIZED
                }
                _ => match self.tail_type(u) {
                    t::UNIT => break SIZED,
                    x if mods(x) != 0 => break SIZED,
                    x if matches!(self.tys[x as usize], Tk::Param(_)) || self.open_proj(x) => break OPEN_TAIL,
                    x => u = x,
                },
            }
        };
        unsafe {
            AtomicU8::from_ptr(self.tails.spot(t as usize)).store(c, Relaxed);
        }
        c
    }
    /// Does impl `im` not need item `k` of its trait, as that is `where Self: Sized` and its type has no size?
    #[cold]
    pub fn skips(&self, im: &TImpl, k: u32) -> bool {
        let t = &self.traits[im.tr as usize];
        (if k < t.nf {
            self.fns[(t.f0 + k) as usize].sized
        } else if k < t.nf + t.nc {
            false
        } else {
            self.atys[(t.t0 + k - t.nf - t.nc) as usize].sized
        }) && self.no_size(self.trargs(im.tr, &im.args)[0])
    }
    /// Was `tail` asked in vain, before the fields are known or because it is endless?
    #[inline]
    pub fn tail_unknown(&self, t: Ty) -> bool {
        unsafe { AtomicU8::from_ptr(self.tails.spot(t as usize)).load(Relaxed) == 0 }
    }
    /// Does the struct `t` end in itself?
    #[cold]
    pub fn endless_tail(&self, mut t: Ty) -> bool {
        for _ in 0..200 {
            t = self.tail_type(t);
            if t == t::UNIT || mods(t) != 0 || t < t::NPRIM {
                return false;
            }
        }
        true
    }
    /// What the last field of the struct `t` ends in, if that may have no size, or `()`.
    pub fn tail_type(&self, t: Ty) -> Ty {
        match self.tys[t as usize] {
            Tk::App(a, s, n) => {
                let x = self.adts[a as usize].tail;
                if x == t::UNIT {
                    x
                } else {
                    self.subst(x, self.tylist.slice(s as usize, n as usize))
                }
            }
            Tk::Struct(a) => self.adts[a as usize].tail,
            Tk::Tuple(a, n) if n != 0 => {
                let x = self.tylist[(a + n - 1) as usize];
                if mods(x) == 0 && x >= t::STR && self.tail(x) >= LEN_TAIL {
                    x
                } else {
                    t::UNIT
                }
            }
            _ => t::UNIT,
        }
    }
    /// The str or slice that `t`, which has no size, ends in.
    pub fn end_of(&self, mut t: Ty) -> Ty {
        while !(t == t::STR || matches!(self.tys[t as usize], Tk::Slice(_) | Tk::Dyn(..))) {
            t = self.tail_type(t);
        }
        t
    }
    /// Types passed in no register at all (must agree with the body pass).
    pub fn is_unit(&self, t: Ty) -> bool {
        t <= t::NEVER
    }
    /// Pops the outermost pointer level: (kind, pointee).
    #[inline]
    pub fn deref(&self, t: Ty) -> (u32, Ty) {
        let ms = mods(t);
        if ms >> 3 != 0 {
            return (ms >> 3, t & (BASE | 7 << 24));
        }
        let b = t & BASE;
        if b & LOCAL == 0 {
            if let Tk::Ptr(i) = self.tys[b as usize] {
                return (ms, i);
            }
        }
        (ms, b)
    }
    #[inline]
    pub fn is_fat(&self, t: Ty) -> bool {
        // Exactly one pointer level over something without a size.
        mods(t) != 0 && mods(t) >> 3 == 0 && {
            let b = t & BASE;
            b >= t::STR && b & LOCAL == 0 && self.tail(b).wrapping_sub(LEN_TAIL) < 2
        }
    }
    #[inline]
    pub fn layout(&self, t: Ty) -> Layout {
        if is_ptr(t) {
            return if self.is_fat(t) {
                Layout { size: 2 * self.pw, lg: self.pk & 3, kind: 0 }
            } else {
                Layout { size: self.pw, lg: self.pk & 3, kind: self.pk }
            };
        }
        let l = Layout::unpack(self.lay.read(t));
        if l.size != u32::MAX {
            return l;
        }
        self.compute_layout(t)
    }
    /// The type as which a value of type `t` travels between fns: that of its only field with a size if it is
    /// `repr(transparent)`, that of a pointer for `Box`, and for an enum like `Option` that of its content if a null of
    /// that is promised to be the other variant ("ABI compatibility" in the docs of fn pointers).
    #[inline]
    pub fn inner(&self, t: Ty) -> Ty {
        if t < t::NPRIM
            || mods(t) != 0
            || !matches!(self.tys[t as usize], Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..)
                if self.adts[a as usize].thin != 0)
        {
            t
        } else {
            self.inner_of(t)
        }
    }
    #[inline]
    fn inner_of(&self, t: Ty) -> Ty {
        match unsafe { AtomicU32::from_ptr(self.inners.spot(t as usize)).load(Relaxed) } {
            0 => self.find_inner(t),
            x => x - 1,
        }
    }
    /// Is it known that `inner` gives type `t` itself?
    #[inline]
    pub fn own_inner(&self, t: Ty) -> bool {
        unsafe { AtomicU32::from_ptr(self.inners.spot(t as usize)).load(Relaxed) == t + 1 }
    }
    #[inline(never)]
    fn find_inner(&self, t: Ty) -> Ty {
        let mut r = t;
        while let Some(x) = self.thin_field(r) {
            r = x;
        }
        // Not before all fields are known.
        if self.adt(t).is_some_and(|a| a.state == 2) && self.plain(t) {
            unsafe {
                AtomicU32::from_ptr(self.inners.spot(t as usize)).store(r + 1, Relaxed);
            }
        }
        r
    }
    /// One step of `inner`.
    fn thin_field(&self, t: Ty) -> Option<Ty> {
        if mods(t) != 0 || t < t::NPRIM {
            return None;
        }
        let (i, l) = match self.tys[t as usize] {
            Tk::Struct(i) | Tk::Enum(i) => (i, &[][..]),
            Tk::App(i, s, n) => (i, self.tylist.slice(s as usize, n as usize)),
            _ => return None,
        };
        let a = &self.adts[i as usize];
        if a.thin == 0 || a.nf == 0 {
            return None;
        }
        let f = |k: u32| self.subst(self.fields[k as usize].ty, l);
        match a.thin {
            1 => {
                // With parameters only a marker is known to be empty.
                let sized = |f: Ty| {
                    mods(f) != 0
                        || if self.plain(f) {
                            self.layout(f).size != 0
                        } else {
                            !matches!(self.tys[f as usize], Tk::App(i, ..) if i == self.lang[La::PHANTOM as usize])
                        }
                };
                Some((a.f0..a.f0 + a.nf).map(f).find(|x| sized(*x)).unwrap_or_else(|| {
                    if (a.f0..a.f0 + a.nf).any(|k| self.is_unit(self.inner(f(k)))) {
                        t::UNIT
                    } else {
                        f(a.f0)
                    }
                }))
            }
            2 => {
                let (v, w) = (&self.variants[a.variants as usize], &self.variants[a.variants as usize + 1]);
                if v.nfields > 1 && w.nfields > 1 {
                    return None;
                }
                let of = |v: &Variant, w: &Variant| {
                    if v.nfields != 1 {
                        return None;
                    }
                    let x = f(v.fields);
                    (self.never_null(x)
                        && (0..w.nfields).all(|k| {
                            let y = f(w.fields + k);
                            self.is_unit(y)
                                || self.plain(y) && mods(y) == 0 && {
                                    let l = self.layout(y);
                                    l.size == 0 && l.lg == 0
                                }
                        }))
                    .then_some(x)
                };
                of(v, w).or_else(|| of(w, v))
            }
            _ => {
                let y = f(a.f0 + 1);
                (self.plain(y) && mods(y) == 0 && self.layout(y).size == 0).then(|| f(a.f0))
            }
        }
    }
    /// Is a null in a `t` promised to mean the other variant of an enum around it? One of 16 bytes has no niche with
    /// us.
    fn never_null(&self, t: Ty) -> bool {
        if mods(t) != 0 {
            return self.deref(t).0 <= MUTREF;
        }
        match self.tys[t as usize] {
            Tk::FnPtr(_, _) => true,
            Tk::Struct(a) | Tk::App(a, ..) => {
                a == self.lang[La::NON_NULL as usize]
                    || a == self.lang[La::NON_ZERO as usize] && self.layout(t).size != 16
                    || matches!(self.adts[a as usize].thin, 1 | 3)
                        && !self.hides(a)
                        && self.thin_field(t).is_some_and(|x| self.never_null(x))
            }
            _ => false,
        }
    }
    /// May what is in it be anything, for an enum around it?
    fn hides(&self, a: u32) -> bool {
        self.adts[a as usize].repr & attr::UNION != 0
            || a == self.lang[La::UNSAFE_CELL as usize]
            || a == self.lang[La::MAYBE_UNINIT as usize]
    }
    /// The same for a C fn, where a struct of a fat pointer is one of two words.
    pub fn c_inner(&self, t: Ty) -> Ty {
        let i = self.inner(t);
        if self.is_fat(i) && self.target.arch != crate::target::Arch::Wasm32 {
            t
        } else {
            i
        }
    }
    /// Is that by the address of a copy? `t` as `inner` gives it.
    pub fn by_addr(&self, t: Ty) -> bool {
        mods(t) == 0 && !self.is_unit(t) && self.layout(t).kind == 0
    }
    /// Whatever else is known of a type.
    pub fn lx(&self, t: Ty) -> Lx {
        if mods(t) != 0 {
            if self.deref(t).0 <= MUTREF {
                return Lx { niche: self.nonnull(0), ..PLAIN };
            }
            // Also of a raw pointer the vtable is always there.
            return if self.is_fat(t) && self.tail(t & BASE) == DYN_TAIL {
                Lx { niche: self.nonnull(self.pw), ..PLAIN }
            } else {
                PLAIN
            };
        }
        match t {
            t::BOOL => return Lx { niche: Some(Niche { off: 0, lg: 0, lo: 0, hi: 1 }), ..PLAIN },
            t::CHAR => return Lx { niche: Some(Niche { off: 0, lg: 2, lo: 0, hi: 0x10ffff }), ..PLAIN },
            t::NEVER => return Lx { un: true, ..PLAIN },
            _ => {}
        }
        if t < t::NPRIM {
            return PLAIN;
        }
        if let Tk::FnPtr(_, _) = self.tys[t as usize] {
            return Lx { niche: self.nonnull(0), ..PLAIN };
        }
        self.layout(t);
        match self.lxi.read(t) {
            0 => PLAIN,
            i => self.lxs[i as usize - 1].lx(),
        }
    }
    fn nonnull(&self, off: u32) -> Option<Niche> {
        Some(Niche { off, lg: (self.pk & 3) as u32, lo: 1, hi: u64::MAX >> (64 - 8 * self.pw) })
    }
    /// The fn of fn item type `t`, or else `FSPREAD`, which has no caller to tell of.
    pub fn tracked(&self, t: Ty) -> u32 {
        match self.tys[(t & BASE) as usize] {
            Tk::FnDef(h, _) if mods(t) == 0 => h,
            _ => FSPREAD,
        }
    }
    /// The fn that instance `i` is of, or calls with a tuple.
    pub fn told_of(&self, i: u32) -> u32 {
        let x = &self.insts[i as usize];
        if x.f == FSPREAD {
            self.tracked(self.tuple_of(x.args)[0])
        } else {
            x.f
        }
    }
    /// The fn `core::m::name`.
    pub fn core_fn_at(&self, m: &str, name: &str) -> Option<u32> {
        let m = self.names.get(self.core.0, self.syms.find(m)?).ty;
        let f = if dk(m) == d::MOD {
            self.names.get(di(m) as u32, self.syms.find(name)?).val
        } else {
            0
        };
        (dk(f) == d::FN).then(|| di(f) as u32)
    }
    #[inline]
    pub fn enc(&self, t: Ty) -> &Enc {
        static NO: Enc = NOENC;
        let mut i = self.lxi.read(t);
        if i == 0 {
            self.layout(t);
            i = self.lxi.read(t);
        }
        if i == 0 {
            &NO
        } else {
            &self.lxs[i as usize - 1].enc
        }
    }
    /// What has no variants has discriminant 0 for `discriminant_value`.
    pub fn no_enum(&self, t: Ty) -> bool {
        !self.adt(t).is_some_and(|a| a.is_enum() && a.nvariants != 0)
    }
    /// How to tell from an enum of concrete type `t` whether it is of variant `v`.
    pub fn is_variant(&self, t: Ty, v: u32) -> Is {
        let e = self.enc(t);
        let i = v - self.adt(t).unwrap().variants;
        if e.one != NONE {
            return if e.one == i { Is::Always } else { Is::Never };
        }
        if e.big == NONE {
            return Is::In(e.off, e.kind, wrap(self.disc(v as usize), e.kind), 1);
        }
        if e.big == i {
            Is::Out(e.off, e.kind, e.start, e.n)
        } else if i.wrapping_sub(e.from) < e.n {
            Is::In(e.off, e.kind, wrap(e.start.wrapping_add((i - e.from) as i64), e.kind), 1)
        } else {
            Is::Never
        }
    }
    /// What to write so that an enum of concrete type `t` is of variant `v`, if anything: where, of which kind, the
    /// value, and what 8 more bytes behind it get.
    pub fn says(&self, t: Ty, v: u32) -> Option<(u32, u8, i64, Option<i64>)> {
        let e = self.enc(t);
        let i = v - self.adt(t).unwrap().variants;
        if e.one != NONE || e.big == i {
            return None;
        }
        if e.kind & MIXW != 0 {
            let d = self.disc128(v as usize);
            return Some((e.off, KPTR, d as i64, Some((d >> 64) as i64)));
        }
        let say = |k: u8, v: i64| Some((e.off, k, v, e.wide.then_some(v >> 63)));
        if e.big == NONE {
            return say(e.kind, wrap(self.disc(v as usize), e.kind));
        }
        // One that cannot be needs none.
        if i.wrapping_sub(e.from) >= e.n {
            return None;
        }
        say(e.kind & !BOTHW, wrap(e.start.wrapping_add((i - e.from) as i64), e.kind))
    }
    /// The variant of an enum of concrete type `t`, by what is at an offset in it: `None` is an address, which is not
    /// 0.
    pub fn variant_of(&self, t: Ty, at: impl Fn(u32, u8) -> Option<i64>) -> Option<u32> {
        let (e, a) = (self.enc(t), self.adt(t).unwrap());
        if e.one != NONE {
            return Some(a.variants + e.one);
        }
        let two = || Some((at(e.off, KPTR)?, at(e.off + 8, KPTR)?));
        let x = if e.kind & (BOTHW | MIXW) == 0 {
            at(e.off, e.kind)
        } else if e.kind & MIXW != 0 {
            two().map(|(x, y)| mixed(x as u64 as i128 | (y as i128) << 64))
        } else {
            two().map(|(x, y)| x | y)
        };
        (a.variants..a.variants + a.nvariants).find(|v| match (self.is_variant(t, *v), x) {
            (Is::In(.., s, n), Some(x)) => holds(e.kind, x, s, n),
            (Is::Out(.., s, n), Some(x)) => !holds(e.kind, x, s, n),
            (Is::Out(.., 0, 1), None) => true,
            _ => false,
        })
    }
    fn part(&self, t: Ty) -> Part {
        let l = self.layout(t);
        let x = self.lx(t);
        Part::new(l.size as u64, l.lg, x.un, x.niche)
    }
    /// Any worker may do this; those that race write equal values.
    #[cold]
    #[inline(never)]
    fn compute_layout(&self, ty: Ty) -> Layout {
        let i = ty as usize;
        let mut of = vec![];
        let mut x = PLAIN;
        let l = match self.tys[i] {
            Tk::Tuple(a, n) => {
                let p: Vec<Part> = self
                    .tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .map(|t| self.part(*t))
                    .collect();
                let l = layout::fields(&p, 0, Shape::Tail, &mut of);
                self.appoff.publish(i, self.offs.extend(&of));
                (x.niche, x.un) = (l.niche, p.iter().any(|f| f.un));
                let size = if self.no_size(ty) {
                    of[of.len() - 1] as u64 + p[p.len() - 1].size
                } else {
                    l.size
                };
                self.lay_ok(ty, size, l.lg)
            }
            Tk::FnDef(..) => Layout { size: 0, lg: 0, kind: 0 },
            // What only one state needs is behind the rest and shares its room with that of others.
            Tk::Closure(c, a) if self.clos[c as usize].kind >= CORO => {
                let _in = Inside::closure(self, ty);
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                let p: Vec<Part> = self
                    .tylist
                    .slice(c.caps as usize, c.ncaps as usize)
                    .iter()
                    .map(|t| self.part(self.subst(*t, a)))
                    .collect();
                let at = self.tylist.slice(c.at as usize, (c.ncaps - c.st - 1) as usize);
                let state = |i: usize| {
                    if i <= c.st as usize {
                        NONE
                    } else {
                        at[i - c.st as usize - 1]
                    }
                };
                let mut l: Vec<usize> = (0..p.len()).collect();
                l.sort_by_key(|i| state(*i).wrapping_add(1));
                of.resize(p.len(), 0);
                let (mut size, mut align, mut head) = (0, 0, None);
                for l in l.chunk_by(|a, b| state(*a) == state(*b)) {
                    let mut o = vec![];
                    let r = layout::fields(
                        &l.iter().map(|i| p[*i]).collect::<Vec<_>>(),
                        0,
                        head.map_or(Shape::Sized, |(s, a)| Shape::After(s, a)),
                        &mut o,
                    );
                    for (i, o) in l.iter().zip(o) {
                        of[*i] = o;
                    }
                    if head.is_none() {
                        head = Some((r.size, r.lg));
                    }
                    (size, align) = (r.size.max(size), r.lg.max(align));
                }
                if let Some((t, o)) = self.room(ty) {
                    let r = self.layout(t);
                    let al = r.lg.max(self.pk & 3);
                    size = up(size, al);
                    of.push(size as u32);
                    size += o as u64 + r.size as u64;
                    align = align.max(al);
                }
                self.appoff.publish(i, self.offs.extend(&of));
                self.lay_ok(ty, up(size, align), align)
            }
            Tk::Closure(c, a) => {
                let _in = Inside::closure(self, ty);
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                let p: Vec<Part> = self
                    .tylist
                    .slice(c.caps as usize, c.ncaps as usize)
                    .iter()
                    .map(|t| self.part(self.subst(*t, a)))
                    .collect();
                let l = layout::fields(&p, 0, Shape::Sized, &mut of);
                self.appoff.publish(i, self.offs.extend(&of));
                (x.niche, x.un) = (l.niche, p.iter().any(|f| f.un));
                self.lay_ok(ty, l.size, l.lg)
            }
            Tk::Array(e, n) => {
                let f = self.layout(e);
                if n != 0 {
                    let y = self.lx(e);
                    (x.niche, x.un) = (y.niche, y.un);
                }
                self.lay_ok(ty, (f.size as u64).saturating_mul(self.count(n)), f.lg)
            }
            Tk::Struct(a) | Tk::Enum(a) => {
                crate::ceval::fields(self, a);
                let ad = self.adts[a as usize];
                let _in = Inside::enter(self, ty, &ad);
                if ad.np != 0 {
                    fail(ad.tok, format!("missing generic arguments for `{}`", self.name(ad.name)));
                }
                let p: Vec<Part> = self
                    .fields
                    .slice(ad.f0 as usize, ad.nf as usize)
                    .iter()
                    .map(|f| self.part(f.ty))
                    .collect();
                let l;
                (l, x) = self.lay_adt(a, &p, &mut of, ty);
                for (j, o) in of.iter().enumerate() {
                    self.fields.at(ad.f0 as usize + j).off = *o;
                }
                l
            }
            Tk::App(a, s, n) => {
                crate::ceval::fields(self, a);
                let ad = self.adts[a as usize];
                let _in = Inside::enter(self, ty, &ad);
                let args = self.tylist.slice(s as usize, n as usize);
                let p: Vec<Part> = self
                    .fields
                    .slice(ad.f0 as usize, ad.nf as usize)
                    .iter()
                    .map(|f| self.part(self.subst(f.ty, args)))
                    .collect();
                let l;
                (l, x) = self.lay_adt(a, &p, &mut of, ty);
                self.appoff.publish(i, self.offs.extend(&of));
                l
            }
            // Only as the last field of a struct is this asked: nothing, and then the elements.
            Tk::Slice(e) => Layout { size: 0, lg: self.layout(e).lg, kind: 0 },
            Tk::Prim if ty == t::STR => Layout { size: 0, lg: 0, kind: 0 },
            Tk::Dyn(..) => Layout { size: 0, lg: 0, kind: 0 },
            // A field with the opaque type of an alias: the fn that defines it was checked before all others, or is one
            // of another crate.
            Tk::Proj(it, a)
                if self.opaque(it)
                    && (it < self.base.atys || {
                        if self.aliased.load(Relaxed) || crate::ceval::busy() {
                            crate::instances::ask_own(self, it);
                        }
                        self.atys[it as usize].hid != 0
                    }) =>
            {
                let r = self.reveal(it, a);
                let l = self.layout(r);
                x = self.lx(r);
                l
            }
            _ => fail(0, "type has no size"),
        };
        if x.niche.is_some() || x.un || x.enc.kind != 0 || x.enc.one != NONE {
            self.lxi.publish(i, self.lxs.extend(&[x.keep()]) + 1);
        }
        // `align > 1 || size != MAX` marks completion. One that is too large is never complete: it is an error for the
        // instance.
        if l.size as u64 != TOO_LARGE {
            self.lay.publish(i, l.pack());
        }
        l
    }
    /// All bits of the discriminant of variant `v`, of which `disc` tells one of 128 bits only as `mixed`.
    #[cold]
    pub fn disc128(&self, v: usize) -> i128 {
        let d = self.disc(v);
        let x = &self.variants[v];
        if x.state == 3 {
            crate::ceval::wide_of(self, x.disc as Ty) as i128
        } else {
            d as i128
        }
    }
    /// The discriminant of variant `v`. Those that a constant asks for before all are known are evaluated then.
    #[inline]
    pub fn disc(&self, v: usize) -> i64 {
        let x = &self.variants[v];
        if x.state == 2 {
            x.disc
        } else {
            crate::ceval::disc(self, v)
        }
    }
    /// Is `t` an enum without fields, held in a register? May be asked before its layout can be computed.
    #[inline]
    pub fn is_cenum(&self, t: Ty) -> bool {
        let Tk::Enum(a) = self.tys[t as usize] else {
            return false;
        };
        if *self.ready == 3 {
            self.layout(t).kind != 0
        } else {
            self.unit_only(a)
        }
    }
    #[cold]
    fn unit_only(&self, a: u32) -> bool {
        let vs = || {
            let a = &self.adts[a as usize];
            self.variants.slice(a.variants as usize, a.nvariants as usize).iter()
        };
        if vs().any(|v| v.kind != 2) {
            crate::ceval::fields(self, a);
        }
        self.adts[a as usize].drop == 0
            && !crate::fx::wide::is_wide(self.adts[a as usize].repr >> attr::INT)
            && self.adts[a as usize].repr & attr::ALIGNED == 0
            && self.adts[a as usize].np == 0
            && vs().all(|v| v.nfields == 0)
            && (vs().len() > 1 || self.adts[a as usize].repr & attr::C != 0 || self.adts[a as usize].repr >> 8 != 0)
    }
    /// What a constructor of `a` needs, if constants are evaluated before all fields and discriminants are known.
    #[cold]
    pub fn early(&self, a: u32) {
        crate::ceval::fields(self, a);
        let x = self.adts[a as usize];
        if x.np != 0 {
            if x.is_enum() {
                self.discs(a);
            }
        } else if !self.is_cenum(x.ty) {
            self.layout(x.ty);
        }
    }
    /// Makes sure that all discriminants of an enum are known.
    pub fn discs(&self, a: u32) {
        let a = self.adts[a as usize];
        for v in a.variants..a.variants + a.nvariants {
            self.disc(v as usize);
        }
    }
    /// Byte offset of a tuple element, or of a field (global index) of an applied generic type.
    pub fn field_off(&self, t: Ty, i: u32) -> u64 {
        match self.tys[t as usize] {
            Tk::App(a, ..) => {
                self.layout(t);
                self.offs[(self.appoff.read(t) + i - self.adts[a as usize].f0) as usize] as u64
            }
            Tk::Array(e, _) => i as u64 * self.layout(e).size as u64,
            Tk::Closure(..) | Tk::Tuple(..) => {
                self.layout(t);
                self.offs[(self.appoff.read(t) + i) as usize] as u64
            }
            Tk::Struct(_) | Tk::Enum(_) => {
                self.layout(t);
                self.fields[i as usize].off as u64
            }
            _ => 0,
        }
    }
    fn lay_ok(&self, t: Ty, size: u64, lg: u8) -> Layout {
        if size >= TOO_LARGE {
            if !GENERIC.get() {
                self.too_big(t);
            }
            return Layout { size: TOO_LARGE as u32, lg, kind: 0 };
        }
        Layout { size: size as u32, lg, kind: 0 }
    }
    /// May `ty`, with one field of that size, be a vector?
    #[cold]
    fn lay_vector(&self, ad: &Adt, ty: Ty, size: u64) {
        let name = || self.tyname(ty);
        if ad.nfields == 0 {
            fail(ad.tok, "SIMD vector cannot be empty");
        }
        let Some((e, n)) = self.vector(ty) else {
            fail(ad.tok, format!("SIMD vector's only field must be an array: `{}`", name()))
        };
        if n == 0 {
            fail(ad.tok, "SIMD vector cannot be empty");
        }
        // `#[rustc_simd_monomorphize_lane_limit = "8"]` in front of it.
        let most = self
            .syms
            .find("rustc_simd_monomorphize_lane_limit")
            .and_then(|s| {
                (1..64u32.min(ad.tok))
                    .map(|i| ad.tok - i)
                    .take_while(|q| self.tok(*q) != k::SEMI)
                    .find(|q| self.tok(*q) == tok(k::IDENT, s))
                    .and_then(|q| {
                        str_bytes(self.lit(self.tok(q + 2) >> 6), 0)
                            .iter()
                            .try_fold(0, |v, c| c.is_ascii_digit().then(|| v * 10 + (c - b'0') as u32))
                    })
            })
            .unwrap_or(1 << 15);
        if n > most {
            fail(ad.tok, format!("the SIMD type `{}` has more elements than the limit {most}", name()));
        }
        if self.layout(e).kind == 0 || e == t::BOOL || e == t::CHAR || self.adt(e).is_some() || is_wide(e) {
            fail(
                ad.tok,
                format!(
                    "monomorphising SIMD type `{}` with a non-primitive-scalar (integer/float/pointer) element \
                    type `{}`",
                    name(),
                    self.tyname(e)
                ),
            );
        }
        if size > 128 && !crate::inside() && self.own(ad.tok) {
            fail(ad.tok, format!("unsupported: `{}`, a vector of more than 128 bytes", name()));
        }
    }
    /// A struct or enum with these fields, those of all variants one after the other.
    fn lay_adt(&self, a: u32, p: &[Part], of: &mut Vec<u32>, ty: Ty) -> (Layout, Lx) {
        let ad = &self.adts[a as usize];
        if ad.repr & attr::UNION != 0 {
            let l = layout::overlaid(p, ad.repr, of);
            return (self.lay_ok(ty, l.size, l.lg), PLAIN);
        }
        if !ad.is_enum() {
            // The order is the same for all arguments, so that one with a size can be seen as one without.
            let mut l = layout::fields(p, ad.repr, if ad.tail == t::UNIT { Shape::Sized } else { Shape::Tail }, of);
            if ad.repr & attr::SIMD != 0 {
                let n = p.first().map_or(0, |p| p.size);
                // Who asks first says for all what the layout is: only the check waits for code with that type.
                if !GENERIC.get() {
                    self.lay_vector(ad, ty, n);
                }
                l.size = if ad.repr & attr::PACKED != 0 {
                    n
                } else {
                    n.checked_next_power_of_two().unwrap_or(n)
                };
                l.lg = l.size.trailing_zeros().min(7) as u8;
            }
            // Without a size: where the elements of its last field begin.
            if self.no_size(ty) {
                l.size = of[of.len() - 1] as u64 + p[p.len() - 1].size;
            }
            let mut x = Lx { niche: l.niche, un: p.iter().any(|f| f.un), enc: NOENC };
            // What `UnsafeCell` holds may change behind the back of whoever looks, and what `MaybeUninit` holds may be
            // nothing.
            if a == self.lang[La::UNSAFE_CELL as usize] {
                x.niche = None;
            } else if a == self.lang[La::MAYBE_UNINIT as usize] {
                x = PLAIN;
            } else if a == self.lang[La::NON_NULL as usize] {
                x.niche = self.nonnull(0);
            }
            // `pattern_type!`: the arguments behind the type say from where to where, both as numbers without a sign. A
            // fat pointer has it in its address.
            else if a != 0 && a == self.lang[La::PATTERN as usize] {
                let Tk::App(_, s, _) = self.tys[ty as usize] else {
                    unreachable!()
                };
                let at = |i| crate::ceval::wide_of(self, self.tylist[(s + i) as usize]);
                x.niche = Niche::within(
                    if mods(self.tylist[s as usize]) != 0 {
                        (self.pk & 3) as u32
                    } else {
                        l.size.trailing_zeros()
                    },
                    at(1),
                    at(2),
                );
            }
            // An integer or `char` that is not 0.
            else if a == self.lang[La::NON_ZERO as usize] {
                x.niche = Some(p[0].niche.map_or(
                    Niche {
                        off: 0,
                        lg: l.size.trailing_zeros(),
                        lo: 1,
                        hi: u64::MAX >> (64 - 8 * l.size.min(8)),
                    },
                    |n| Niche { lo: 1, ..n },
                ));
            } else if a == self.lang[La::NANOS as usize] {
                x.niche = Some(Niche { off: 0, lg: 2, lo: 0, hi: 999_999_999 });
            }
            return (self.lay_ok(ty, l.size, l.lg), x);
        }
        let vs = self.variants.slice(ad.variants as usize, ad.nvariants as usize);
        let ps: Vec<&[Part]> = vs
            .iter()
            .map(|v| &p[(v.fields - ad.f0) as usize..][..v.nfields as usize])
            .collect();
        // The only one may ask for the size of its own type.
        let ds: Vec<i64> = if ad.nvariants == 1 && ad.repr & !attr::ALIGNED & !attr::LOG == 0 {
            vec![0]
        } else {
            (ad.variants..ad.variants + ad.nvariants)
                .map(|v| self.disc(v as usize))
                .collect()
        };
        let int = ad.repr >> attr::INT;
        let int = if int == 0 {
            0
        } else if !crate::fx::wide::is_wide(int) {
            self.layout(int).kind
        } else {
            let small = |v| self.disc128(v as usize).unsigned_abs() < 1 << 62;
            MIXW | ((ad.variants..ad.variants + ad.nvariants).all(small) as u8) << 3
        };
        let (l, x) = layout::variants(&ps, &ds, ad.repr, int, of);
        let mut y = self.lay_ok(ty, l.size, l.lg);
        if vs.iter().all(|v| v.nfields == 0) && ad.drop == 0 && ad.repr & attr::ALIGNED == 0 && x.enc.kind & MIXW == 0 {
            y.kind = x.enc.kind;
        }
        (y, x)
    }
    #[inline]
    pub fn field_align(&self, al: u8, repr: u32) -> u8 {
        if repr & attr::PACKED != 0 {
            al.min((repr & attr::LOG) as u8)
        } else {
            al
        }
    }
    pub fn tyname(&self, t: Ty) -> String {
        if t == NONE {
            return "?".into();
        }
        if is_ptr(t) {
            let (k, i) = self.deref(t);
            return format!("{}{}", ["", "&", "&mut ", "*const ", "*mut "][k as usize], self.tyname(i));
        }
        if t & LOCAL != 0 {
            return "_".into();
        }
        match self.tys[t as usize] {
            Tk::Prim => [
                "()", "!", "bool", "char", "i128", "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64",
                "usize", "u128", "str", "f32", "f64", "f16", "f128",
            ][t as usize]
                .into(),
            Tk::Struct(a) | Tk::Enum(a) => self.name(self.adts[a as usize].name).into(),
            Tk::Tuple(a, n) => format!(
                "({})",
                self.tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .map(|x| self.tyname(*x))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Tk::Array(e, n) => {
                format!("[{}; {}]", self.tyname(e), if n < LEN { n.to_string() } else { self.tyname(n & !LEN) })
            }
            Tk::Val(ty, a, b) if is_wide(ty) => {
                let v = self.num(a) as u64 as u128 | (self.num(b) as u64 as u128) << 64;
                if ty == t::I128 {
                    (v as i128).to_string()
                } else {
                    v.to_string()
                }
            }
            Tk::Val(ty, ..) if mods(ty) != 0 || ty == t::UNIT || ty >= t::NPRIM && !self.is_cenum(ty) => {
                format!("{{const {}}}", self.tyname(ty))
            }
            Tk::Val(ty, lo, hi) => {
                let v = lo as i64 | (hi as i64) << 32;
                if ty == t::BOOL {
                    (v != 0).to_string()
                } else if ty == t::CHAR {
                    char::from_u32(lo).map_or("?".into(), |c| format!("{c:?}"))
                } else if ty >= t::U8 {
                    (v as u64).to_string()
                } else {
                    v.to_string()
                }
            }
            Tk::Slice(e) => format!("[{}]", self.tyname(e)),
            Tk::Ptr(i) => self.tyname(i),
            Tk::Param(i) => format!("T{i}"),
            Tk::Proj(it, _) if self.opaque(it) => "impl Trait".into(),
            Tk::Proj(it, a) => {
                let x = &self.atys[it as usize];
                let (a, o) = self.own_split(it, a);
                let own = if o == t::UNIT {
                    String::new()
                } else {
                    format!("<{}>", self.tuple_of(o).iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", "))
                };
                format!(
                    "<{} as {}>::{}{own}",
                    self.tyname(self.trargs(x.tr, &a)[0]),
                    self.name(self.traits[x.tr as usize].name),
                    self.name(x.name)
                )
            }
            Tk::FnPtr(l, _) => {
                let (p, r, m) = self.ptr_sig(l);
                format!(
                    "{}{}fn({}{}){}",
                    if m & 2 != 0 { "unsafe " } else { "" },
                    abi_text(m),
                    p.iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", "),
                    if m & 4 == 0 {
                        ""
                    } else if p.is_empty() {
                        "..."
                    } else {
                        ", ..."
                    },
                    if r == t::UNIT {
                        String::new()
                    } else {
                        format!(" -> {}", self.tyname(r))
                    }
                )
            }
            Tk::FnDef(f, _) => format!("fn item {{{}}}", self.name(self.fns[f as usize].name)),
            Tk::Closure(c, _) => match self.clos[c as usize].kind {
                CORO => "{async block}",
                GENR => "{gen block}",
                AGEN => "{async gen block}",
                COR => "{coroutine}",
                SCOR => "{static coroutine}",
                _ => "{closure}",
            }
            .into(),
            Tk::Dyn(..) => self.dyn_name(t),
            Tk::App(d, a, n) => format!(
                "{}<{}>",
                self.name(self.adts[d as usize].name),
                self.tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .map(|x| self.tyname(*x))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// Token after the `<...>` that starts at `q`.
    /// Behind the default of a parameter, at the next `,` or the end of the list.
    pub fn skip_default(&self, mut q: u32) -> u32 {
        let mut d = 0;
        loop {
            let t = self.tok(q);
            match t & 63 {
                k::COMMA | k::GT if d == 0 => return q,
                k::SHR | k::SHREQ if d < 2 => return q,
                k::GE if d == 0 => return q,
                k::EOF => return q,
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE => d -= 1,
                k::SHREQ => d -= 2,
                k::LP | k::LB | k::LC => q += t >> 6,
                _ => {}
            }
            q += 1;
        }
    }
    pub fn skip_angles(&self, mut q: u32) -> u32 {
        let (mut d, open) = (0, q);
        loop {
            let t = self.tok(q);
            match t & 63 {
                k::LT => d += 1,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE | k::SHREQ => {
                    d -= if t == k::GE { 1 } else { 2 };
                    if d <= 0 {
                        return q;
                    }
                }
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t >> 6,
                k::EOF | k::SEMI | k::RC => fail(open, "expected `>`"),
                _ => {}
            }
            q += 1;
            if d <= 0 {
                return q;
            }
        }
    }
    /// The default at `q` of a parameter of the list `q0..end` names neither that one nor any behind it.
    #[cold]
    #[inline(never)]
    fn forward(&self, q0: u32, q: u32, end: u32) {
        let to = self.skip_default(q);
        let mut p = q0 + 1;
        while p < end {
            while self.tok(p) == k::HASH {
                p = self.generic_attrs(p);
            }
            let (n, e) = (self.tok(p + (self.tok(p) == kw(s::CONST)) as u32), self.skip_default(p));
            if e >= to && n & 63 == k::IDENT {
                if let Some(x) = (q..to).find(|&x| {
                    self.tok(x) == n && !matches!(self.tok(x - 1), k::DOT | k::PATH) && self.tok(x + 1) != k::COLON
                }) {
                    fail(x, "generic parameter defaults cannot reference parameters before they are declared");
                }
            }
            p = e + 1;
        }
    }
    /// The lifetime parameter at `q` of the list at `q0`.
    fn lifetime(&self, q0: u32, q: u32) {
        let t = self.tok(q);
        if t >> 6 == s::STATIC || t >> 6 == s::UNDERSCORE {
            fail(q, format!("invalid lifetime parameter name: `'{}`", self.name(t >> 6)));
        }
        self.life(q);
        let mut p = q;
        while p > q0 {
            p -= 1;
            if self.tok(p) == t && self.tok(p - 1) & 63 != k::COLON && self.tok(p - 1) != k::PLUS {
                fail(
                    q,
                    format!(
                        "the name `'{}` is already used for a generic parameter in this item's generic parameters",
                        self.name(t >> 6)
                    ),
                );
            }
        }
    }
    /// Notes that life.rs must look at the lifetimes in something, number `i` of its table.
    #[cold]
    pub fn note_life(&self, what: LifeIn, i: usize) {
        self.lifeq.lock().unwrap()[what as usize].push(i as u32);
    }
    /// The lifetime at `q` has a name that one can have.
    pub fn life(&self, q: u32) {
        let n = self.tok(q) >> 6;
        if n < NKW && n != s::STATIC && n != s::UNDERSCORE
            || n == crate::lex::GENI >> 6 && self.own(q) && self.edition_of(q) == "2024"
        {
            fail(q, "lifetimes cannot use keyword names");
        }
    }
    /// Walks a generic parameter list at `<`, reporting type parameter names: (count, token after `>`).
    /// The second argument of `f` is the token of the name; before that of a constant is `const`.
    pub fn generics(&self, q: u32, mut f: impl FnMut(u32, u32)) -> (u32, u32) {
        let mut q = q & !GC;
        let (end, q0, mut dflt, mut miss) = (self.skip_angles(q), q, false, 0);
        let mut n = 0;
        let mut head = true;
        let mut d = 0;
        while q < end {
            let t = self.tok(q);
            match t & 63 {
                k::HASH if head => {
                    q = self.generic_attrs(q);
                    continue;
                }
                k::LIFE if head => {
                    if n != 0 {
                        fail(q, "lifetime parameters must be declared prior to type and const parameters");
                    }
                    self.lifetime(q0, q);
                    if matches!(self.tok(q + 1) & 63, k::IDENT | k::LIFE) {
                        fail(q + 1, "expected one of `,`, `:`, or `>`");
                    }
                }
                k::LT => d += 1,
                k::GT | k::GE => d -= 1,
                k::SHR | k::SHREQ => d -= 2,
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t >> 6,
                k::COMMA if d == 1 => {
                    if head {
                        fail(q, "expected a generic parameter, found `,`");
                    }
                    head = true;
                    q += 1;
                    continue;
                }
                k::IDENT if head => {
                    if miss != 0 {
                        break;
                    }
                    if dflt {
                        miss = q;
                    }
                    f(t >> 6, q);
                    n += 1;
                    if !matches!(self.tok(q + 1), k::COLON | k::COMMA | k::EQ | k::GT | k::GE | k::SHR | k::SHREQ) {
                        fail(q + 1, "expected one of `,`, `:`, `=`, or `>`");
                    }
                }
                _ if head && t != kw(s::CONST) => fail(q, "expected one of `#`, `>`, `const`, identifier, or lifetime"),
                _ => {}
            }
            match t {
                k::EQ | k::ADDEQ | k::GE | k::SHREQ if d == 1 => {
                    if n == 0 && self.tok(q - 1) & 63 == k::LIFE {
                        fail(q, "unexpected default lifetime parameter");
                    }
                    if (self.tok(q0 - 1) == kw(s::IMPL) || self.tok(q0 - 2) == kw(s::FN))
                        && !self.writes("invalid_type_param_default")
                    {
                        fail(q, "defaults for generic parameters are not allowed here");
                    }
                    (dflt, miss) = (true, 0);
                    self.forward(q0, q + 1, end);
                }
                _ => {}
            }
            if q + 1 < end && t != k::LT && t != kw(s::CONST) {
                head = false;
            }
            q += 1;
        }
        if d < 0 {
            fail(end - 1, "expected one of `:`, `=`, `where`, or `{`, found `>`");
        }
        if miss != 0 {
            fail(miss, "generic parameters with a default must be trailing");
        }
        (n, end)
    }

    // ---- names
    /// Those of the crates below come first.
    pub fn impl_at(&self, i: usize) -> &Impl {
        let n = self.base.impls as usize;
        if i < n {
            &self.lib_impls[i]
        } else {
            &self.impls[i - n]
        }
    }
    pub fn items(&self, im: &Impl) -> &[(u32, Def, u32)] {
        self.assoc.slice(im.items as usize, im.n as usize)
    }
    pub fn is_visible(&self, vis: u32, mut from: u32) -> bool {
        while from != vis {
            if from == 0 {
                return false;
            }
            from = self.modules[from as usize].parent;
        }
        true
    }
    /// The same for a module in the crate, as fast as it gets.
    #[inline]
    pub fn sees(&self, vis: u32, from: u32) -> bool {
        self.open(vis) || vis == from || self.is_visible(vis, from)
    }
    /// Is what is visible in `vis` so in the whole crate?
    #[inline]
    pub fn open(&self, vis: u32) -> bool {
        vis == 0 || vis == *self.root
    }
    /// The smaller of two areas in which something is visible, of which one is in the other.
    pub fn narrower(&self, a: u32, b: u32) -> u32 {
        if self.is_visible(a, b) {
            b
        } else {
            a
        }
    }
    /// A struct or enum in the (global) type `t` that is not visible in all of the area `from`.
    pub fn hidden(&self, t: Ty, from: u32) -> Option<&Adt> {
        if t == NONE || t & LOCAL != 0 || self.gp(t & BASE) & 128 == 0 {
            return None;
        }
        let list = |a: u32, n: u32| {
            self.tylist
                .slice(a as usize, n as usize)
                .iter()
                .find_map(|t| self.hidden(*t, from))
        };
        let adt = |a: u32| Some(&self.adts[a as usize]).filter(|a| !self.open(a.vis) && !self.is_visible(a.vis, from));
        match self.tys[(t & BASE) as usize] {
            Tk::Struct(a) | Tk::Enum(a) => adt(a),
            Tk::App(a, s, n) => adt(a).or_else(|| list(s, n)),
            Tk::Tuple(s, n) => list(s, n),
            Tk::Array(e, _)
            | Tk::Slice(e)
            | Tk::Ptr(e)
            | Tk::FnPtr(e, _)
            | Tk::Proj(_, e)
            | Tk::FnDef(_, e)
            | Tk::Closure(_, e)
            | Tk::Dyn(_, e, _) => self.hidden(e, from),
            _ => None,
        }
    }
    /// `v`, or the smallest area of a struct or enum in `t`.
    fn area(&self, t: Ty, mut v: u32) -> u32 {
        while let Some(a) = self.hidden(t, v) {
            v = a.vis;
        }
        v
    }
    /// A struct or enum of this crate in the (global) type `t` that is not `pub`.
    fn not_pub(&self, t: Ty) -> Option<&Adt> {
        if t == NONE || t & LOCAL != 0 || t & BASE < t::NPRIM {
            return None;
        }
        let list = |a: u32, n: u32| self.tylist.slice(a as usize, n as usize).iter().find_map(|t| self.not_pub(*t));
        let adt = |a: u32| Some(&self.adts[a as usize]).filter(|x| a >= self.base.adts && x.vis != 0);
        match self.tys[(t & BASE) as usize] {
            Tk::Struct(a) | Tk::Enum(a) => adt(a),
            Tk::App(a, s, n) => adt(a).or_else(|| list(s, n)),
            Tk::Tuple(s, n) => list(s, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.not_pub(e),
            _ => None,
        }
    }
    /// A trait of this crate that is not public and of which `t` names an associated type.
    #[cold]
    fn private_proj(&self, t: Ty) -> Option<&Trait> {
        if t == NONE || t & LOCAL != 0 || !self.hasj(t) {
            return None;
        }
        let list = |a: u32, n: u32| {
            self.tylist
                .slice(a as usize, n as usize)
                .iter()
                .find_map(|t| self.private_proj(*t))
        };
        match self.tys[(t & BASE) as usize] {
            Tk::Proj(i, e) => {
                let tr = self.atys[i as usize].tr;
                if tr >= self.base.traits && tr & OPAQUE == 0 && {
                    let t = &self.traits[tr as usize];
                    self.names.get(t.module, t.name).tvis != 0
                } {
                    Some(&self.traits[tr as usize])
                } else {
                    self.private_proj(e)
                }
            }
            Tk::App(_, s, n) | Tk::Tuple(s, n) => list(s, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.private_proj(e),
            _ => None,
        }
    }
    /// `v`, or the smallest area of a trait that an object in `t` is of.
    #[cold]
    fn dyn_area(&self, t: Ty, v: u32) -> u32 {
        if t == NONE || t & LOCAL != 0 || t & BASE < t::NPRIM {
            return v;
        }
        let list = |a: u32, n: u32| {
            self.tylist
                .slice(a as usize, n as usize)
                .iter()
                .fold(v, |v, t| self.dyn_area(*t, v))
        };
        match self.tys[(t & BASE) as usize] {
            Tk::App(_, s, n) | Tk::Tuple(s, n) => list(s, n),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) => self.dyn_area(e, v),
            Tk::Dyn(..) => self.dyn_bounds(t & BASE).iter().filter(|b| b.tr & BIND == 0).fold(v, |v, b| {
                let t = &self.traits[b.tr as usize];
                self.narrower(v, self.names.get(t.module, t.name).tvis)
            }),
            _ => v,
        }
    }
    /// Rejects associated types of an impl that are visible in fewer places than the trait and the types it is for.
    pub fn check_area(&self, tr: u32, args: Ty, ty: Ty, tk: u32) {
        let t = &self.traits[tr as usize];
        if let Some(a) = self.not_pub(ty) {
            if self.names.get(t.module, t.name).tvis == 0
                && self
                    .trargs(tr, &args)
                    .iter()
                    .all(|t| self.not_pub(*t).is_none() && self.dyn_area(*t, 0) == 0)
            {
                fail(tk, format!("private type `{}` in public interface", self.name(a.name)));
            }
        }
        if self.hasj(ty) {
            if let Some(x) = self.private_proj(ty) {
                if self.names.get(t.module, t.name).tvis == 0
                    && self
                        .trargs(tr, &args)
                        .iter()
                        .all(|t| self.not_pub(*t).is_none() && self.private_proj(*t).is_none())
                {
                    fail(tk, format!("private trait `{}` in public interface", self.name(x.name)));
                }
            }
        }
        if self.gp(ty & BASE) & 128 == 0 {
            return;
        }
        let v = self.trargs(tr, &args).iter().fold(
            if tr < NBT {
                0
            } else {
                self.names.get(t.module, t.name).tvis
            },
            |v, t| self.area(*t, v),
        );
        if let Some(a) = self.hidden(ty, v) {
            let v = self.trargs(tr, &args).iter().fold(v, |v, t| self.dyn_area(*t, v));
            if self.hidden(ty, v).is_some() {
                fail(tk, format!("private type `{}` in public interface", self.name(a.name)));
            }
        }
    }
    /// Looks `sym` up in module `m`. `ns` 0 = types, 1 = values. Explicit names, then globs.
    #[inline]
    pub fn lookup(&self, m: u32, sym: u32, ns: usize) -> Def {
        let e = self.names.get(m, sym);
        let r = if ns == 0 { e.ty } else { e.val };
        if r != 0 && dk(r) != d::IMPORT {
            return r;
        }
        if self.modules[m as usize].globs != 0 {
            return self.lookup_globs::<false, false>(m, sym, ns, m).0;
        }
        0
    }
    /// Do the globs of module `m` give different things for `sym`, which it does not define itself?
    // Not within `ty_unsized`, which each type goes through: few names come from globs.
    #[inline(never)]
    pub fn clash(&self, m: u32, sym: u32, ns: usize) -> bool {
        let e = self.names.get(m, sym);
        (if ns == 0 { e.ty } else { e.val }) == 0 && self.clash_of(m, sym, ns) && !self.lets_clash(m)
    }
    /// Does a supertrait of `tr` name an associated type? `S: Send2<B>, B: Body` with `trait Send2<B: Body>:
    /// Up<B::Data>`.
    pub fn names_types(&self, tr: u32, depth: u32) -> bool {
        let t = &self.traits[(tr & !BIND) as usize];
        t.np > 1
            && depth < 8
            && self
                .bounds
                .slice(t.b0 as usize, t.na as usize)
                .iter()
                .any(|s| self.hasj(s.args) || self.names_types(s.tr, depth + 1))
    }
    /// Does a name that is visible within `v` come to `m` through a glob in `cur`? That takes only what `cur` sees
    /// itself.
    #[inline]
    fn through_glob(&self, v: u32, cur: u32, m: u32) -> bool {
        self.is_visible(v, m) && (cur == m || self.is_visible(v, cur))
    }
    /// In a module of another crate that is but a lint.
    #[cold]
    fn lets_clash(&self, m: u32) -> bool {
        m < *self.root && self.syms.find("ambiguous_glob_imports").is_some_and(|n| self.allows(n))
    }
    /// The same, whatever the module itself has under the name.
    pub fn clash_of(&self, m: u32, sym: u32, ns: usize) -> bool {
        let own = |m: u32| {
            let e = self.names.get(m, sym);
            if ns == 0 && m & TYOWN == 0 {
                (e.ty, e.tvis)
            } else {
                (e.val, e.vvis)
            }
        };
        // Mostly there is one: `use super::*`.
        let one = self.globs[self.modules[m as usize].globs as usize - 1];
        if one.next == 0 && dk(one.target) == d::MOD && own(di(one.target) as u32).0 != 0 {
            return false;
        }
        let (mut seen, mut i, mut found) = (vec![m], 0, 0);
        while i < seen.len() {
            let cur = seen[i];
            i += 1;
            let mut gl = self.modules[cur as usize].globs;
            while gl != 0 {
                let gb = self.globs[gl as usize - 1];
                gl = gb.next;
                if cur != m && !self.is_visible(gb.vis, m) {
                    continue;
                }
                let is_mod = dk(gb.target) == d::MOD;
                let t = di(gb.target) as u32;
                let (r, v) = own(if is_mod { t } else { TYOWN | t });
                if r != 0
                    && if is_mod {
                        self.through_glob(v, cur, m)
                    } else {
                        dk(r) == d::VARIANT
                    }
                {
                    if found != 0 && found != r {
                        return true;
                    }
                    found = r;
                }
                // A name of its own hides what comes from globs there, seen or not.
                else if is_mod && r == 0 && self.modules[t as usize].globs != 0 && !seen.contains(&t) {
                    seen.push(t);
                }
            }
        }
        false
    }
    /// Trait `tr` comes to module `m` through globs. Is it only by its name, which another trait has there because its
    /// glob is the first?
    #[inline(never)]
    pub fn outrun(&self, m: u32, tr: u32) -> bool {
        let one = self.globs[self.modules[m as usize].globs as usize - 1];
        // Mostly there is one: `use super::*`.
        if one.next == 0 && dk(one.target) == d::MOD && self.names.get(di(one.target) as u32, SCOPE | tr).ty != 0 {
            return false;
        }
        let r = self.first_glob(m, self.traits[tr as usize].name);
        dk(r) == d::TRAIT && r != mkdef(d::TRAIT, tr) && !self.renamed_glob(m, tr, &mut vec![])
    }
    /// The globs of module `m`, in the order written.
    fn globs_of(&self, m: u32) -> Vec<Def> {
        let (mut l, mut gl) = (vec![], self.modules[m as usize].globs);
        while gl != 0 {
            let gb = self.globs[gl as usize - 1];
            gl = gb.next;
            l.push(gb.target);
        }
        l.reverse();
        l
    }
    /// The trait `sym` of those that module `m` has only from globs: the first of them counts, if all are defined where
    /// the globs point, or if there is but one. 0 if that is not known: names that such a module imports itself arrive
    /// before these, in the order of the steps in which rustc resolves imports.
    fn first_glob(&self, m: u32, sym: u32) -> Def {
        let (mut first, mut late, mut from) = (0, true, vec![]);
        for x in self.globs_of(m) {
            let t = di(x) as u32;
            if dk(x) != d::MOD {
                if self.names.get(TYOWN | t, sym).val != 0 {
                    return 0;
                }
                continue;
            }
            let (r, v) = self.lookup_vis(t, sym, 0, m);
            if r == 0 || !self.is_visible(v, m) {
                continue;
            }
            if dk(r) != d::TRAIT {
                return 0;
            }
            if first == 0 {
                first = r;
            }
            // All names of another crate are known from the start.
            late &= t < *self.root || self.traits[di(r)].module == t;
            from.push(t);
        }
        if from.len() > 1 && !late {
            return 0;
        }
        if from.len() == 1 && from[0] >= *self.root && self.names.get(from[0], sym).ty == 0 {
            return self.first_glob(from[0], sym);
        }
        first
    }
    /// Does trait `tr` come through the globs of module `m` under another name than its own?
    fn renamed_glob(&self, m: u32, tr: u32, seen: &mut Vec<u32>) -> bool {
        if seen.contains(&m) || self.modules[m as usize].globs == 0 {
            return false;
        }
        seen.push(m);
        self.globs_of(m).into_iter().any(|x| {
            dk(x) == d::MOD
                && (self.names.get(di(x) as u32, SCOPE | tr).val != 0 || self.renamed_glob(di(x) as u32, tr, seen))
        })
    }
    /// What `sym` is in module `m`, and where that is visible, seen from module `from`: a name that arrives in several
    /// ways counts as visible if one of them is.
    pub fn lookup_vis(&self, m: u32, sym: u32, ns: usize, from: u32) -> (Def, u32) {
        let e = self.names.get(m, sym);
        let r = if ns == 0 { (e.ty, e.tvis) } else { (e.val, e.vvis) };
        if r.0 != 0 && dk(r.0) != d::IMPORT {
            return r;
        }
        if self.modules[m as usize].globs != 0 {
            return self.lookup_globs::<false, true>(m, sym, ns, from);
        }
        (0, 0)
    }
    /// `STRICT`: `NONE` if an import that is not resolved yet could change the answer.
    /// `VIS`: also says where the name is visible, for `from`.
    #[inline(never)]
    pub fn lookup_globs<const STRICT: bool, const VIS: bool>(
        &self,
        m: u32,
        sym: u32,
        ns: usize,
        from: u32,
    ) -> (Def, u32) {
        let mut open = self.modules[m as usize].open != 0;
        let mut seen = Few::new(m, 1, |m| m);
        // Per module in `seen`: where names that came through it so far are visible.
        let mut area = Few::new(0, VIS as u32, |_| 0);
        let mut i = 0;
        let (mut found, mut fvis) = (0, 0);
        // Breadth-first over the glob graph; every hop must be visible from the module that globs.
        while i < seen.len() {
            let cur = seen[i];
            let cv = if VIS { area[i] } else { 0 };
            i += 1;
            let mut gl = self.modules[cur as usize].globs;
            while gl != 0 {
                let gb = self.globs[gl as usize - 1];
                gl = gb.next;
                if cur != m && !self.is_visible(gb.vis, m) {
                    continue;
                }
                let gv = if VIS { self.narrower(cv, gb.vis) } else { 0 };
                let (own, tm) = if dk(gb.target) == d::MOD {
                    (di(gb.target) as u32, di(gb.target) as u32)
                } else {
                    (TYOWN | di(gb.target) as u32, NONE)
                };
                let e = self.names.get(own, sym);
                // Variants are also types.
                let (r, v) = if ns == 0 && tm != NONE {
                    (e.ty, e.tvis)
                } else {
                    (e.val, e.vvis)
                };
                if r != 0
                    && dk(r) != d::IMPORT
                    && (tm == NONE && dk(r) == d::VARIANT && !(ns == 1 && self.no_value(r, m))
                        || tm != NONE && self.through_glob(v, cur, m))
                {
                    // The list is the wrong way round, and the first counts where a clash is but a lint.
                    if !VIS {
                        found = r;
                        continue;
                    }
                    let v = self.narrower(
                        gv,
                        if tm == NONE {
                            self.adt(di(gb.target) as u32).unwrap().vis
                        } else {
                            v
                        },
                    );
                    if found == 0 {
                        (found, fvis) = (r, v);
                    } else if self.is_visible(v, fvis) {
                        (found, fvis) = (r, v);
                    }
                }
                // A name of its own hides what comes from globs there, seen or not.
                else if tm != NONE && (r == 0 || dk(r) == d::IMPORT) {
                    if STRICT {
                        open |= r != 0 && dk(r) == d::IMPORT || self.modules[tm as usize].open != 0;
                    }
                    // Nothing arrives through a module without globs but its own names.
                    if self.modules[tm as usize].globs == 0 {
                        continue;
                    }
                    if !VIS {
                        if !seen.contains(&tm) {
                            seen.push(tm);
                        }
                    } else if !seen.iter().zip(area.iter()).any(|(s, a)| *s == tm && self.is_visible(*a, gv)) {
                        seen.push(tm);
                        area.push(gv);
                    }
                }
            }
            if found != 0 && (!VIS || self.sees(fvis, from)) {
                return (found, fvis);
            }
            if STRICT && open {
                return (NONE, 0);
            }
        }
        (found, fvis)
    }
    /// Is struct or variant `x` nothing in the namespace of values, seen from module `from`: with braces, or
    /// `#[non_exhaustive]` in another crate?
    pub fn no_value(&self, x: Def, from: u32) -> bool {
        let (a, kind, open) = if dk(x) == d::VARIANT {
            let v = &self.variants[di(x)];
            (v.adt as usize, v.kind, v.open)
        } else {
            let a = &self.adts[di(x)];
            (di(x), a.kind, a.der & crate::attr::OPEN != 0)
        };
        kind == 0 || open && self.crate_of(self.adts[a].module) != self.crate_of(from)
    }
    /// Next path segment inside `d`, for module `from`: nothing if it is not visible there.
    pub fn member(&self, x: Def, sym: u32, ns: usize, from: u32) -> Def {
        match dk(x) {
            d::MOD => {
                let (r, v) = self.lookup_vis(di(x) as u32, sym, ns, from);
                if self.sees(v, from) {
                    r
                } else {
                    0
                }
            }
            d::TYPE => self.names.get(TYOWN | di(x) as u32, sym).val,
            _ => 0,
        }
    }
    /// `lookup` in module `m`, and if that is a block, then in what is around it.
    #[inline]
    pub fn lexical(&self, mut m: u32, sym: u32, ns: usize) -> Def {
        loop {
            let r = self.lookup(m, sym, ns);
            if r != 0 || !self.modules[m as usize].block {
                return r;
            }
            m = self.modules[m as usize].parent;
        }
    }
    /// The module that `self` is in `m`: itself, unless it is a block.
    #[inline]
    pub fn real(&self, mut m: u32) -> u32 {
        while self.modules[m as usize].block {
            m = self.modules[m as usize].parent;
        }
        m
    }
    /// `lookup` of a name that is not qualified: the prelude comes last.
    #[inline]
    pub fn scoped(&self, m: u32, sym: u32, ns: usize) -> Def {
        let mut r = self.lexical(m, sym, ns);
        if r == 0 && ns == 0 && *self.others {
            r = self.other_crate(m, sym);
        }
        if r == 0 {
            self.in_prel(m, sym, ns)
        } else {
            r
        }
    }
    /// The crate `sym` among those that the crate of `m` was given: such a name hides one of the prelude.
    #[cold]
    pub fn other_crate(&self, m: u32, sym: u32) -> Def {
        self.names.get(self.crate_of(m), EXT | sym).ty
    }
    /// What the prelude has for module `m` as `sym`.
    #[inline]
    pub fn in_prel(&self, m: u32, sym: u32, ns: usize) -> Def {
        if *self.prel == 0 {
            return 0;
        }
        let p = self.prel_in(m);
        if p == NONE {
            0
        } else {
            self.lookup(p, sym, ns)
        }
    }
    /// The prelude of module `m`, or `NONE`.
    #[inline]
    pub fn prel_in(&self, m: u32) -> u32 {
        if m >= *self.root {
            if self.feat(crate::mac::BARE) && self.bare(m) {
                NONE
            } else {
                *self.prel
            }
        } else if self.in_core(m) {
            self.prelc[3]
        } else {
            self.prel_of(m)
        }
    }
    #[cold]
    fn prel_of(&self, m: u32) -> u32 {
        let r = self.crate_of(m);
        self.crates.iter().find(|c| c.root == r).map_or(*self.prel, |c| {
            if c.feats & crate::mac::BARE != 0 && self.bare(m) {
                NONE
            } else {
                (if c.feats & crate::mac::NOSTD != 0 {
                    &self.prelc
                } else {
                    &self.prels
                })[edition_ix(&c.edition)]
            }
        })
    }
    /// Is module `m` in one with `#![no_implicit_prelude]`?
    #[cold]
    pub fn bare(&self, mut m: u32) -> bool {
        loop {
            let x = &self.modules[m as usize];
            if x.bare {
                return true;
            }
            if x.parent == 0 {
                return false;
            }
            m = x.parent;
        }
    }
    /// Is module `m` one of our core?
    #[inline]
    /// Does this crate have the feature `n`? Once its attributes are read. The library has all.
    #[cold]
    pub fn feature(&self, n: &str) -> bool {
        crate::inside() || self.mac.named.lock().unwrap().iter().any(|x| self.name(*x) == n)
    }
    /// Has this crate the name `n` in it, say of a feature or a lint? It is not looked at where.
    #[cold]
    pub fn writes(&self, n: &str) -> bool {
        self.syms
            .find(n)
            .is_some_and(|n| self.old.nsym == 0 || self.old.making || n >= self.old.nsym || self.wrote(n))
    }
    /// Is the lint `n` named anywhere but in `deny` and `forbid`?
    #[cold]
    pub fn allows(&self, n: u32) -> bool {
        self.files.own().iter().any(|c| {
            let l = self.toks_at(c.base, c.base + c.n);
            (0..l.len()).any(|i| {
                l[i] == tok(k::IDENT, n)
                    && match l[..i].iter().rposition(|t| t & 63 == k::LP) {
                        Some(p) if p != 0 && l[p - 1] & 63 == k::IDENT => {
                            !matches!(self.name(l[p - 1] >> 6), "deny" | "forbid")
                        }
                        _ => true,
                    }
            })
        })
    }
    pub fn wrote(&self, n: u32) -> bool {
        self.files
            .own()
            .iter()
            .any(|c| self.toks_at(c.base, c.base + c.n).contains(&tok(k::IDENT, n)))
    }
    pub fn in_core(&self, m: u32) -> bool {
        m.wrapping_sub(self.core.0) < self.core.1
    }
    /// Or of the real alloc or std, or of a crate that they use? Then its code is that of the library, however the
    /// program is made.
    #[inline]
    pub fn in_lib(&self, m: u32) -> bool {
        m < self.old.modules || self.in_core(m)
    }
    /// May a program not name `sym` of module `m`, or that module itself (`NONE`)? Without its feature
    /// `core::intrinsics` has only what was stable before it.
    #[cold]
    pub fn gated(&self, m: u32, sym: u32) -> bool {
        m == *self.intrm
            && (sym == NONE || !matches!(self.name(sym), "transmute" | "copy" | "copy_nonoverlapping" | "write_bytes"))
            && !self.writes("core_intrinsics")
    }
    /// `sym` of module `m`, named at `q`: is it one of those of `core::intrinsics` that were stable before the module
    /// was not? Then a lint says so.
    #[cold]
    pub fn by_accident(&self, m: u32, sym: u32, q: u32) {
        if m == *self.intrm && self.own(q) && !self.gated(m, sym) && self.gated(m, NONE) {
            self.lint.note(
                q,
                crate::lint::l::unstable_imports,
                "use of deprecated import through accidentally stabilized module `intrinsics`".into(),
            );
        }
    }
    /// The module around module `x`; 0 for a root.
    pub fn up(&self, x: Def) -> Def {
        match self.modules[self.real(di(x) as u32) as usize].parent {
            0 => 0,
            p => mkdef(d::MOD, self.real(p)),
        }
    }
    /// First segment of a path (type namespace), handling crate/self/super. What is neither in the module nor primitive
    /// is a crate.
    pub fn first(&self, m: u32, sym: u32, ns: usize) -> Def {
        match sym {
            s::CRATE => mkdef(d::MOD, self.crate_of(m)),
            s::SELF => mkdef(d::MOD, self.real(m)),
            s::SUPER => self.up(mkdef(d::MOD, m)),
            _ => {
                let r = self.scoped(m, sym, ns);
                if r == 0 && ns == 0 {
                    self.global(m, sym)
                } else {
                    r
                }
            }
        }
    }
    /// A name that every module of the crate of `m` has: a primitive type or trait, or another crate.
    pub fn global(&self, m: u32, sym: u32) -> Def {
        match prim(sym) {
            r if r != 0 && !(dk(r) == d::TRAIT && self.traits[di(r)].module != 0) => r,
            _ => self.outside(m, sym),
        }
    }
    /// The path of the file with the token `q` as programs see it.
    pub fn shown_path(&self, p: &str, q: u32) -> String {
        for (from, to) in self.crate_at(q).remap.iter().rev() {
            if let Ok(r) = std::path::Path::new(p).strip_prefix(from) {
                return if r.as_os_str().is_empty() {
                    to.clone()
                } else {
                    std::path::Path::new(to).join(r).to_string_lossy().into_owned()
                };
            }
        }
        p.into()
    }
    /// What `extern crate sym` finds in the crate of module `m`.
    pub fn krate(&self, m: u32, sym: u32) -> Def {
        match self.names.get(self.crate_of(m), EXT | sym).ty {
            0 => self.names.get(0, sym).ty,
            r => r,
        }
    }
    /// The crate that has the name `sym` in the crate of module `m`: what `::sym` is there.
    #[inline(never)]
    pub fn outside(&self, m: u32, sym: u32) -> Def {
        match self.names.get(self.crate_of(m), EXT | sym).ty {
            0 if sym == crate::lex::s::STD
                && self.unseen.name
                && !self.std.load(Relaxed)
                && self.crate_of(m) == *self.root =>
            {
                0
            }
            0 if sym == crate::lex::s::ALLOC && !self.alloc.load(Relaxed) && self.crate_of(m) == *self.root => 0,
            0 => self.names.get(0, sym).ty,
            r => r,
        }
    }
    /// The root of the crate of module `m` if that is of edition 2015.
    #[inline]
    pub fn root15(&self, m: u32) -> Option<u32> {
        if self.e15.1 {
            self.root15_(m)
        } else {
            None
        }
    }
    #[cold]
    fn root15_(&self, m: u32) -> Option<u32> {
        let r = self.crate_of(m);
        self.crates.iter().any(|c| c.root == r && c.edition == "2015").then_some(r)
    }
    /// The root of the crate of module `m` if the path that begins at `q` there is from a macro of edition 2015, and
    /// the crate is not: names are looked up in the root, and then among the crates.
    #[inline]
    pub fn virt15(&self, m: u32, q: u32) -> Option<u32> {
        if q >= crate::load::X0 && (self.e15.1 || crate::pm::any_edition()) {
            self.virt15_(m, q)
        } else {
            None
        }
    }
    #[cold]
    fn virt15_(&self, m: u32, q: u32) -> Option<u32> {
        let t = self.tok(q);
        (t & 63 == k::IDENT && !crate::mac::dollar(t) && self.root15(m).is_none() && self.edition_of(q) == "2015")
            .then(|| self.crate_of(m))
    }
    /// What `::sym` is in module `m`, in namespace `ns`.
    /// The name is written at `q`.
    pub fn colons(&self, m: u32, q: u32, sym: u32, ns: usize) -> Def {
        match self
            .root15(m)
            .or_else(|| self.virt15(m, q))
            .map_or(0, |r| self.lookup(r, sym, ns))
        {
            0 if ns == 0 => self.outside(m, sym),
            x => x,
        }
    }
    /// The edition of the crate with the token `q`; that of our core for the macros that are built in.
    #[cold]
    pub fn edition(&self, q: u32) -> &str {
        use crate::{load::X0, mac::PTOKS};
        if q < X0 && q >= X0 - PTOKS as u32 {
            return "2024";
        }
        self.crates
            .iter()
            .rev()
            .find(|c| q >= if q >= X0 { c.xtok } else { c.tok })
            .map_or("2021", |c| &c.edition)
    }
    /// Is it the `$crate` of this one?
    pub fn is_root(&self, t: u32) -> bool {
        crate::mac::dollar(t) && self.names.get(0, t >> 6).ty == mkdef(d::MOD, *self.root)
    }
    /// The root of the crate that module `m` is in.
    #[inline]
    pub fn crate_of(&self, mut m: u32) -> u32 {
        let r = *self.root;
        if m >= r {
            return r;
        }
        while m != 0 && self.modules[m as usize].parent != 0 {
            m = self.modules[m as usize].parent;
        }
        m
    }
    /// The fn that a tuple struct or variant is, made when it is first used as a value. It has no text: `derived`, with
    /// `import` 2 and what it makes in `igt`.
    #[cold]
    pub fn ctor_fn(&self, x: Def) -> u32 {
        *self
            .ctors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(x)
            .or_insert_with(|| {
                let ai = if dk(x) == d::VARIANT {
                    self.variants[di(x)].adt
                } else {
                    di(x) as u32
                };
                let a = self.adts[ai as usize];
                let (fields, n, name) = if dk(x) == d::VARIANT {
                    let v = &self.variants[di(x)];
                    (v.fields, v.nfields, v.name)
                } else {
                    (a.fields, a.nfields, a.name)
                };
                let ps: Vec<Ty> = self.fields.slice(fields as usize, n as usize).iter().map(|f| f.ty).collect();
                let ret = if a.np == 0 {
                    a.ty
                } else {
                    self.intern_app(ai, &(0..a.np).map(|i| t::PARAM0 + i).collect::<Vec<_>>())
                };
                self.fns.extend(&[Func {
                    name,
                    module: a.module,
                    self_ty: ret,
                    sig: a.tok,
                    body: a.tok,
                    params: self.tylist.extend(&ps),
                    nparams: n,
                    ret,
                    import: 2,
                    igt: x,
                    gt: 0,
                    tr: 0,
                    b0: a.b0,
                    nb: a.nb as u16,
                    nig: 0,
                    nib: 0,
                    np: a.np as u16,
                    has_self: false,
                    sized: false,
                    cabi: false,
                    win: false,
                    vari: false,
                    asyn: false,
                    unsaf: false,
                    feat: false,
                    inner: false,
                    konst: true,
                    track: false,
                    anon: false,
                    opaques: 0,
                    imp: 0,
                    forever: false,
                    still: false,
                    gives: false,
                    intr: 0,
                    inl: 0,
                    vis: 0,
                }])
            })
    }
    /// The code of fn `f`, which has no parameters: `Reloc::target`. Those of other crates and derived ones are
    /// compiled when something refers to them, like instances.
    #[inline]
    /// The type arguments in `t`, those of a call of `f`: with `...` the types of what is behind the parameters come
    /// after them.
    #[cold]
    pub fn own_args(&self, f: u32, t: Ty) -> Ty {
        let l = self.tuple_of(t);
        let n = self.fns[f as usize].np as usize;
        if l.len() == n {
            t
        } else {
            self.intern_tuple(&l[..n])
        }
    }
    pub fn plain_fn(&self, f: u32) -> u32 {
        if f < *self.direct || f >= *self.dfn0 || self.is_short(f) {
            self.dep_fn(f)
        } else {
            f
        }
    }
    /// The same for a call. Code of the image calls what the library only declares and the program has as something of
    /// C: through a slot, which the linker changes. What is compiled anew does so too: so it has the same bytes.
    #[inline]
    pub fn called(&self, f: u32) -> u32 {
        if f < self.base.fns && self.fns[f as usize].body == 0 && self.slotted(f) {
            f
        } else {
            self.plain_fn(f)
        }
    }
    #[cold]
    pub fn slotted(&self, f: u32) -> bool {
        let x = &self.fns[f as usize];
        !crate::inside()
            && self.target.arch == crate::target::Arch::X64
            && x.cabi
            && x.import & attr::OWN != 0
            && x.import & !attr::OWN >= self.base.fns
    }
    /// See `short`.
    pub fn is_short(&self, f: u32) -> bool {
        let x = &self.fns[f as usize];
        self.short != 0
            && x.body != 0
            && x.np == 0
            && x.opaques == 0
            && !x.cabi
            && f >= self.base.fns
            && f < *self.dfn0
            && f != *self.main
            && x.inl & (crate::inline::NEVER | crate::inline::OUT) == 0
            && self.tok(x.body) >> 6
                <= if x.inl != 0 {
                    8 * crate::inline::HINTED as u32
                } else {
                    self.short
                }
    }
    /// Is the body of such a fn only in place of what the linker puts there?
    pub fn of_linker(&self, intr: u8) -> bool {
        matches!(intr, intr::LOCATE | intr::TRY)
    }
    #[cold]
    fn dep_fn(&self, f: u32) -> u32 {
        let x = &self.fns[f as usize];
        // A new one has to go into `of_linker` too.
        if x.intr == intr::LOCATE {
            return crate::cg::RPANIC | crate::cg::ROUTINE_LOCATE;
        }
        if x.intr == intr::TRY && self.unwinds {
            if self.unwind {
                self.ask_unwind();
            }
            return crate::cg::RPANIC | crate::cg::ROUTINE_TRY;
        }
        let f = if x.body == 0 && x.import & attr::OWN != 0 {
            if x.cabi && f >= self.base.fns && self.target.arch == crate::target::Arch::Wasm32 {
                crate::wasm::same_types(self, f, x.import & !attr::OWN);
            }
            x.import & !attr::OWN
        } else {
            f
        };
        if f >= self.base.fns && f < *self.dfn0 && !self.is_short(f) || self.fns[f as usize].body == 0 {
            f
        } else {
            RINST | self.instance(f, t::UNIT, 0)
        }
    }
    /// There is something to do on the way of a panic.
    #[cold]
    pub fn ask_unwind(&self) {
        if self.unwind_fns[crate::unwind::part::PERSONALITY].load(Relaxed) != NONE {
            return;
        }
        for i in 0..self.unwind_fns.len() {
            let f = self.lang[La::UNWSTART as usize + i];
            if f != 0 {
                self.unwind_fns[i].store(self.instance(f, t::UNIT, 0), Relaxed);
            }
        }
    }
    /// Is there a core? Then panics go to its `panic_impl`, and lib/intrins.rs has the parts.
    pub fn has_core(&self) -> bool {
        self.lang[La::UNWSAID as usize] != 0
    }
    /// `name` of module `m` of the real std, if the program stands on that.
    #[cold]
    pub fn real_std(&self, m: &str, name: &str, ns: usize) -> Option<Def> {
        let std = self.names.get(0, crate::lex::s::STD).ty;
        if dk(std) != d::MOD || di(std) as u32 == self.core.0 {
            return None;
        }
        let m = self.names.get(di(std) as u32, self.syms.find(m)?).ty;
        if dk(m) != d::MOD {
            return None;
        }
        let x = self.lookup(di(m) as u32, self.syms.find(name)?, ns as _);
        (x != 0).then_some(x)
    }
    /// The real core's trait `GlobalAlloc`, and its fn for the `k`th of those that alloc declares, see `attr::connect`.
    #[cold]
    pub fn galloc_fn(&self, k: u32) -> Option<(u32, u32)> {
        let m = self.lookup(self.core.0, self.syms.find("alloc")?, 0);
        let t = if dk(m) == d::MOD {
            self.lookup(di(m) as u32, self.syms.find("GlobalAlloc")?, 0)
        } else {
            0
        };
        if dk(t) != d::TRAIT {
            return None;
        }
        let (n, tr) =
            (self.syms.find(["alloc", "dealloc", "realloc", "alloc_zeroed"][k as usize])?, &self.traits[di(t)]);
        Some((di(t) as u32, (tr.f0..tr.f0 + tr.nf).find(|&f| self.fns[f as usize].name == n)?))
    }
    pub fn str_obj(&self, sym: u32) -> (u32, u32) {
        let mut m = self.strs.lock().unwrap();
        let o = *m.entry((sym, true)).or_insert_with(|| {
            if let Some(o) = self.made([crate::pre::STR, sym, 1, 0]) {
                return o;
            }
            let mut b = str_bytes(self.lit(sym), 0);
            if is_cstr(self.lit(sym)) {
                b.push(0);
            }
            self.new_obj(Obj {
                unset: vec![],
                bytes: b,
                relocs: vec![],
                align: 1,
                cst: false,
                own: NONE,
                var: false,
                val: false,
            })
        });
        (o, self.ob(o as usize).bytes.len() as u32)
    }
}
pub fn prim(sym: u32) -> Def {
    match sym {
        s::BOOL => mkdef(d::TYPE, t::BOOL),
        s::TCHAR => mkdef(d::TYPE, t::CHAR),
        s::TSTR => mkdef(d::TYPE, t::STR),
        s::F32..=s::F128 => mkdef(d::TYPE, sym - s::F32 + t::F32),
        s::I128..=s::U128 => mkdef(d::TYPE, sym - s::I128 + t::I128),
        s::COPY => mkdef(d::TRAIT, COPY),
        s::CLONE => mkdef(d::TRAIT, CLONE),
        s::FNONCE => mkdef(d::TRAIT, FNONCE),
        s::FNMUT => mkdef(d::TRAIT, FNMUT),
        s::TFN => mkdef(d::TRAIT, FN),
        s::TDROP => mkdef(d::TRAIT, DROP),
        _ => 0,
    }
}
#[inline]
pub fn up(x: u64, lg: u8) -> u64 {
    (x + (1 << lg) - 1) & !((1 << lg) - 1)
}
impl std::ops::Index<std::ops::RangeFull> for VArr<u32> {
    type Output = VArr<u32>;
    fn index(&self, _: std::ops::RangeFull) -> &VArr<u32> {
        self
    }
}

/// Resolves inferred types and those that depend on generic parameters (see `Body::keep`).
#[inline]
pub fn res(g: &G, lt: &[Ty], t: Ty) -> Ty {
    if t & LOCAL == 0 {
        return t;
    }
    let r = lt[(t & (LOCAL - 1)) as usize];
    let m = mods(t);
    if m == 0 {
        r
    } else {
        let r = g.ptr_to(r, m & 7);
        if m >> 3 != 0 {
            g.ptr_to(r, m >> 3)
        } else {
            r
        }
    }
}

thread_local! { static AUTO: std::cell::RefCell<Vec<(u32, Ty)>> = const { std::cell::RefCell::new(vec![]) }; }
/// The goals about auto traits that are being evaluated in this thread, in all searches: an impl may ask for another
/// trait, whose impls ask for an auto trait again. A cycle within one search holds; one that goes through another trait
/// does not, and is an error.
struct Above;
impl Above {
    fn new(g: &G, tr: u32, t: Ty, first: bool) -> Above {
        let l = AUTO.with(|l| {
            let mut l = l.borrow_mut();
            let r = (l.len(), first && l.contains(&(tr, t)));
            l.push((tr, t));
            r
        });
        let up = Above; // before `fail`, which may unwind
                        // The type may be too long to print.
        if l.1 || l.0 > g.limits().min(1000) as usize && Above::deep(g) {
            fail(0, format!("overflow evaluating the requirement `_: {}`", g.name(g.traits[tr as usize].name)));
        }
        up
    }
    /// What an async block holds, and what is behind an opaque type, does not count as a step.
    #[cold]
    fn deep(g: &G) -> bool {
        AUTO.with(|l| {
            let l = l.borrow();
            l.len() > 1000
                || l.iter()
                    .filter(|x| {
                        mods(x.1) != 0
                            || g.coro(x.1).is_none() && !matches!(g.tys[x.1 as usize], Tk::Proj(it, _) if g.opaque(it))
                    })
                    .count()
                    > g.limits() as usize
        })
    }
}
impl Drop for Above {
    fn drop(&mut self) {
        AUTO.with(|l| {
            l.borrow_mut().pop();
        });
    }
}

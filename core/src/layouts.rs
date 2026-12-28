//! Layouts: sizes, alignments and places of fields; how an enum tells its variants apart; as what a type travels
//! between fns (`inner`); what is at the end of types without a size (`tail`).
use crate::{attr, fx::wide::is_wide, glob::*, ir::wrap, layout, layout::*, lex::*};
use std::collections::HashMap;
use std::sync::atomic::Ordering::*;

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
pub const UNSET: Layout = Layout { size: u32::MAX, lg: 0, kind: 0 };
/// No type may have so many bytes. While the body of a generic fn is checked that is no error: impls by macro for
/// arrays of all lengths are never used.
pub const TOO_LARGE: u64 = (1 << 31) - (1 << 16);
thread_local!(pub static GENERIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
thread_local! {
    /// Opaque types that may have no size, of which this thread has asked in vain what they are: `find_tail`.
    pub static ASKED_IN_VAIN: std::cell::RefCell<Vec<ATyId>> = const { std::cell::RefCell::new(vec![]) };
    /// Does this thread read the body of a fn, which looks at the end what it has asked in vain?
    pub static IN_BODY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// What the opaque types are that the body defines which this thread reads again for that.
    pub static OWN_OPAQUE: std::cell::RefCell<Vec<(ATyId, Ty)>> = const { std::cell::RefCell::new(vec![]) };
}
thread_local!(static LAYING: std::cell::RefCell<Vec<Ty>> = const { std::cell::RefCell::new(vec![]) });
/// Runs `f`, which reads the body of a fn. That may need the layout of a type that waits here for what the body tells:
/// it is no part of itself.
pub fn apart<T>(f: impl FnOnce() -> T) -> T {
    let waiting = LAYING.take();
    let r = f();
    LAYING.set(waiting);
    r
}
/// The value of `a` has one of itself in it. If the last field of a struct says so by a projection, rustc finds no end
/// of it before it looks at the layout.
#[cold]
fn endless(g: &G, a: &Adt, circle: &[Ty]) -> ! {
    if a.kind == Form::Named && a.nfields != 0 && g.tok(a.tok - 1) == a.name << 6 | k::IDENT {
        let mut q = a.tok;
        while g.tok(q).kind() != k::LC {
            q += 1;
        }
        let end = q + g.tok(q).payload();
        let last = (q..end)
            .rev()
            .find(|q| g.tok(*q) == k::COLON && g.tok(*q - 1).kind() == k::IDENT);
        if last.is_some_and(|q| g.tok(q + 1) == k::LT) {
            fail(0, format!("reached the recursion limit finding the struct tail for `{}`", g.name(a.name)));
        }
    }
    let id = |t: &Ty| match g.kind(*t) {
        Tk::Struct(i) | Tk::Enum(i) | Tk::App(i, ..) => Some(i),
        _ => None,
    };
    recursive_types(g, circle.iter().filter_map(id).collect(), a)
}
/// The structs and enums `circle` hold each other in this order, `a` among them; those of other crates do not count.
#[cold]
pub fn recursive_types(g: &G, mut circle: Vec<AdtId>, a: &Adt) -> ! {
    circle.retain(|i| *i >= g.base.adts);
    circle.dedup();
    // It begins with the one that is written first.
    if let Some(first) = (0..circle.len()).min_by_key(|i| g.order(g.adts[circle[*i]].tok)) {
        circle.rotate_left(first);
    }
    let name = |i: &AdtId| format!("`{}`", g.name(g.adts[*i].name));
    let names: Vec<String> = circle.iter().map(name).collect();
    let msg = match names.len() {
        0 | 1 => format!("recursive type `{}` has infinite size", g.name(a.name)),
        n if n > 5 => format!("recursive types {} and {} more have infinite size", names[..5].join(", "), n - 5),
        n => format!("recursive types {} and {} have infinite size", names[..n - 1].join(", "), names[n - 1]),
    };
    let first = circle.first().filter(|_| names.len() > 1).map_or(a.tok, |i| g.adts[*i].tok);
    fail(crate::attr::head_of(g, first - 1), msg)
}
/// A type whose layout this thread is computing.
struct Inside;
impl Inside {
    fn enter(g: &G, t: Ty, a: &Adt) -> Self {
        LAYING.with_borrow_mut(|l| {
            if l.len() > 200 || l.contains(&t) {
                let circle = l.iter().position(|x| *x == t).map_or(vec![], |i| l[i..].to_vec());
                endless(g, a, &circle)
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
pub fn endless_closure(g: &G, circle: &[Ty]) -> ! {
    let all: Vec<(CloId, Ty)> = circle
        .iter()
        .filter_map(|t| match g.kind(*t) {
            Tk::Closure(c, a) => Some((c, a)),
            _ => None,
        })
        .collect();
    let is_coro = |c: CloId| g.clos[c].kind.peek().is_block();
    let plain = |x: &&(CloId, Ty)| is_coro(x.0) && g.tuple_of(x.1).is_empty();
    let c = all
        .iter()
        .find(plain)
        .or(all.iter().find(|x| is_coro(x.0)))
        .unwrap_or(&all[0])
        .0;
    let c = &g.clos[c];
    if !c.kind.peek().is_block() {
        fail(c.tok, "cannot resolve opaque type");
    }
    let of_fn = c
        .within
        .peek()
        .as_fn()
        .is_some_and(|f| g.fns[f].asyn && c.tok <= g.fns[f].body());
    fail(
        c.tok,
        format!(
            "recursion in {} requires boxing",
            match c.kind.peek() {
                CloKind::Async if of_fn => "an async fn",
                CloKind::Async => "an async block",
                CloKind::Gen if of_fn => "a gen fn",
                CloKind::Gen => "a gen block",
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
pub const SIZED: u8 = 1;
pub const OPEN_TAIL: u8 = 2;
pub const LEN_TAIL: u8 = 3;
pub const DYN_TAIL: u8 = 4;
/// A type of an `extern` block: it has no size, but pointers to it have nothing more.
pub const THIN_TAIL: u8 = 5;
#[inline]
pub fn up(x: u64, lg: u8) -> u64 {
    (x + (1 << lg) - 1) & !((1 << lg) - 1)
}

impl G {
    /// The extern type that `t` ends in, if nobody can tell where its last field is: it ends in an extern type and is
    /// not the first.
    #[cold]
    pub fn thin_end(&self, t: Ty) -> Option<Ty> {
        if mods(t) != 0 || t.is_prim() || self.tail(t) != THIN_TAIL {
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
    /// `t` is a type and an intrinsic of core that is not for it, which generic code calls for it all the same.
    #[cold]
    fn unfit_intrinsic(&self, t: Ty) -> ! {
        let &[t, intrinsic] = self.tuple_of(t) else {
            unreachable!()
        };
        let Tk::FnDef(f, _) = self.tys[intrinsic] else {
            unreachable!()
        };
        let (name, at) = self.called_intrinsic(self.name(self.fns[f].name));
        let wants = match &name[..] {
            "float_to_int_unchecked" | "fma" | "powi" | "sin" | "cos" => "float",
            n if ["exp", "log"].iter().any(|x| n.starts_with(x)) => "float",
            n if n.ends_with("_fast") || n.ends_with("_algebraic") => "float",
            n if n.starts_with("atomic_") => "integer or pointer",
            _ => "integer",
        };
        let msg = format!(
            "invalid monomorphization of `{name}` intrinsic: expected basic {wants} type, found `{}`",
            self.tyname(t)
        );
        CompileError::new(at, msg).with_code(511).raise()
    }
    /// May `intrinsic`, a load or a store of 16 bytes on x86-64, use AVX? Without even `cmpxchg16b` rustc calls a fn of
    /// libatomic, and the linker does not find it.
    #[cold]
    fn avx_or_cmpxchg16b(&self, intrinsic: Ty) -> bool {
        let has = |name: &str| self.features.iter().any(|f| f == name);
        if self.old.making {
            fail(0, "an image is for any processor");
        }
        if !has("avx") && !has("cmpxchg16b") {
            let Tk::FnDef(f, _) = self.tys[intrinsic] else {
                unreachable!()
            };
            let (name, at) = self.called_intrinsic(self.name(self.fns[f].name));
            let msg = format!(
                "undefined symbol: `__{name}_16`: atomic numbers of 128 bits need `-C target-feature=+cmpxchg16b`"
            );
            fail(at, msg);
        }
        has("avx")
    }
    /// Intrinsic `name`, or if the program calls only another one with the same body that one, and where it does; 0 if
    /// it calls none by its name.
    fn called_intrinsic(&self, name: &str) -> (String, u32) {
        const SAME: [(&str, &str); 6] = [
            ("_fast", "_algebraic"),
            ("wrapping_", "unchecked_"),
            ("unchecked_div", "exact_div"),
            ("cttz", "cttz_nonzero"),
            ("ctlz", "ctlz_nonzero"),
            ("atomic_cxchg", "atomic_cxchgweak"),
        ];
        let others = SAME.iter().filter(|x| name.contains(x.0)).map(|x| name.replace(x.0, x.1));
        std::iter::once(name.to_string())
            .chain(others)
            .find_map(|n| {
                let at = self.call_by_name(self.syms.find(&n)?)?;
                Some((n, at))
            })
            .unwrap_or((name.to_string(), 0))
    }
    /// Where the program first calls a fn of the library that is called `name`, if it does by this name.
    fn call_by_name(&self, name: u32) -> Option<u32> {
        let own = |f: FnId| !self.in_lib(self.fns[f].module) && self.fns[f].has_body();
        let calls = |q: &u32| {
            self.tok(*q) == crate::lex::tok(k::IDENT, name)
                && (self.tok(q + 1).kind() == k::LP || self.tok(q + 1) == k::PATH && self.tok(q + 2) == k::LT)
        };
        (self.base.fns.bits()..self.fns.len() as u32)
            .map(FnId::at)
            .filter(|f| own(*f))
            .find_map(|f| {
                let open = self.fns[f].body();
                (open..open + self.tok(open).payload()).find(calls)
            })
    }
    /// The value of `op::SIZEOF`: `what` it asks about `t`, as in `intr`.
    pub fn about(&self, what: u32, t: Ty) -> i64 {
        let t = self.unveiled(t);
        match what as u8 {
            intr::ALIGN | intr::UNIT => {
                let e = if mods(t) != 0 {
                    t
                } else if t == t::STR {
                    t::U8
                } else if let Some(Tk::Slice(e)) = self.itself(t) {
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
                if t == t::STR || matches!(self.kind(t), Tk::Slice(_)) && mods(t) == 0 {
                    0
                } else {
                    self.layout(t).size as i64
                }
            }
            intr::ULEN => {
                let l = self.tuple_of(t);
                if let (Tk::Array(_, n), true) = {
                    let (t, u) = self.unsized_end(l[0], l[1]);
                    (self.itself(t).unwrap_or(Tk::Prim), !self.is_dyn(u))
                } {
                    n.bits() as i64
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
            intr::OFLOW => self.checks_overflow() as i64,
            intr::UB => (self.ub != crate::pre::quiet()) as i64,
            intr::LANES => self.lanes(t),
            intr::AVX => self.avx_or_cmpxchg16b(t) as i64,
            intr::UNFIT => self.unfit_intrinsic(t),
            intr::THIN => self.thin_end(t).is_some() as i64,
            intr::ISDYN => (mods(t) == 0 && self.tail(t) == DYN_TAIL) as i64,
            intr::NEEDS_DROP => {
                (if self.dr.peek() {
                    self.needs_drop(t)
                } else {
                    self.has_glue(t)
                }) as i64
            }
            _ => {
                if mods(t) == 0 && matches!(self.itself(t), Some(Tk::Array(..))) {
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
        let a = self.adt(t).filter(|a| a.repr & attr::SIMD != 0 && a.nfields != 0)?;
        let l = if let Some(Tk::App(_, s)) = self.itself(t) {
            self.list(s)
        } else {
            &[]
        };
        let f = self.subst(self.fields[a.f0].ty, l);
        if let Tk::Array(e, n) = self.kind(f) {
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
        match self.kind(t) {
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
            let n = match g.kind(t) {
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
    pub fn unlike(&self, tok: u32, a: Ty, b: Ty) -> ! {
        CompileError::new(tok, "cannot transmute between types of different sizes, or dependently-sized types")
            .note(format!("source type: `{}` ({})", self.tyname(a), self.size_told(a)))
            .note(format!("target type: `{}` ({})", self.tyname(b), self.size_told(b)))
            .raise()
    }
    /// What rustc says of the size of `ty` where it matters.
    fn size_told(&self, ty: Ty) -> String {
        if is_ptr(ty) {
            let tail = self.tail_end(self.deref(ty).1);
            if self.is_open(tail) {
                return format!("pointer to `{}`", self.tyname(tail));
            }
        } else if self.is_open(ty) {
            return "this type does not have a fixed size".into();
        } else if self.no_size(ty) {
            return format!("the size for values of type `{}` cannot be known", self.tyname(ty));
        }
        match guard(|| self.layout(ty).size) {
            Ok(size) if !self.hasj(ty) => format!("{} bits", size as u64 * 8),
            _ => match self.open_part(ty) {
                Some(part) => format!("size can vary because of {}", self.tyname(part)),
                None => "this type does not have a fixed size".into(),
            },
        }
    }
    fn is_open(&self, ty: Ty) -> bool {
        !is_ptr(ty) && matches!(self.itself(ty), Some(Tk::Param(_) | Tk::Proj(..)))
    }
    /// The type that `ty` ends in, through structs.
    fn tail_end(&self, mut ty: Ty) -> Ty {
        while !is_ptr(ty) && matches!(self.itself(ty), Some(Tk::App(..) | Tk::Struct(_))) {
            match self.tail_type(ty) {
                t::UNIT => break,
                end => ty = end,
            }
        }
        ty
    }
    /// The first parameter or projection that a value of type `ty` has within.
    fn open_part(&self, ty: Ty) -> Option<Ty> {
        if self.is_open(ty) {
            return Some(ty);
        }
        if is_ptr(ty) || !self.hasj(ty) {
            return None;
        }
        match self.tys[ty] {
            Tk::Array(of, _) => self.open_part(of),
            Tk::Tuple(..) => self.tuple_of(ty).iter().find_map(|x| self.open_part(*x)),
            Tk::App(..) => self.parts(ty, |_| true).iter().find_map(|x| self.open_part(x.2)),
            _ => None,
        }
    }
    /// What is in a union is never dropped or looked at.
    pub fn is_union(&self, t: Ty) -> bool {
        self.adt(t).is_some_and(|a| a.repr & attr::UNION != 0)
    }
    pub fn all_fields(&self, t: Ty) -> Vec<(Option<VariantId>, u32, Ty)> {
        self.parts(t, |_| true)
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
    /// log2 of the alignment of type `t`, if that is the same whatever its parameters are.
    #[cold]
    pub fn needs_lg(&self, t: Ty, depth: u32) -> Option<u32> {
        if t.is_local() || depth > 30 {
            return None;
        }
        if mods(t) != 0 {
            return Some(self.pw.ilog2());
        }
        if !self.hasp(t) {
            return Some(self.layout(t).lg as u32);
        }
        match self.tys[t] {
            Tk::Array(e, _) => self.needs_lg(e, depth + 1),
            Tk::Tuple(a) => self
                .list(a)
                .iter()
                .try_fold(0, |l, part| Some(l.max(self.needs_lg(*part, depth + 1)?))),
            Tk::App(a, ..) if self.is_lang(a, La::PHANTOM) => Some(0),
            Tk::App(a, ..) if self.adts[a].repr & crate::attr::UNION == 0 && !self.adts[a].is_enum() => {
                let r = self.adts[a].repr;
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
    /// The layouts of these types are not known while bodies are read, as they are made of `impl Trait` of aliases.
    #[cold]
    pub fn unlaid(&self, l: &[Ty]) {
        for &t in l {
            self.set_nature(t, self.nature(t).and(Nature::CLOSURE));
        }
        // And of all that was made of them.
        for t in (self.base.tys..self.tys.len() as u32).map(Ty::at) {
            let list = |a: List| self.list(a).iter().fold(Nature::NONE, |x, t| x.and(self.nature(t.base())));
            let x = match self.tys[t] {
                Tk::Array(e, _)
                | Tk::Slice(e)
                | Tk::Ptr(e)
                | Tk::FnPtr(e, _)
                | Tk::Dyn(_, e, _)
                | Tk::FnDef(_, e)
                | Tk::Proj(_, e) => self.nature(e.base()),
                Tk::Tuple(a) => list(a),
                Tk::App(d, a) => list(a).and(self.nature(self.adts[d].ty.base())),
                _ => Nature::NONE,
            };
            if x.has_any(Nature::CLOSURE) {
                self.set_nature(t, self.nature(t).and(Nature::CLOSURE));
            }
        }
    }
    /// Has a value of this (global) type no size of its own?
    #[inline]
    pub fn no_size(&self, t: Ty) -> bool {
        t >= t::STR && mods(t) == 0 && self.tail(t).wrapping_sub(LEN_TAIL) < 2
    }
    /// The same, also of types of `extern` blocks, whose pointers are like those to others.
    pub fn lacking(&self, t: Ty) -> bool {
        t >= t::STR
            && mods(t) == 0
            && if !self.sigs.peek() && self.hasj(t) {
                self.may_lack_size(t)
            } else {
                self.tail(t) >= LEN_TAIL
            }
    }
    /// `lacking`, before a body can be read to tell what is behind an opaque type: an `impl Trait + ?Sized` has no size
    /// as far as others are told, whatever it is.
    #[cold]
    fn may_lack_size(&self, mut t: Ty) -> bool {
        for _ in 0..200 {
            if mods(t) != 0 || t < t::STR {
                return false;
            }
            t = match self.tys[t] {
                Tk::Proj(it, _) if self.opaque(it) => return self.may_lack_opaque(it),
                Tk::Tuple(a) if a.len() != 0 => *self.list(a).last().unwrap(),
                Tk::App(a, ..) | Tk::Struct(a)
                    if self.adts[a].state == FieldsAre::Read && self.tail_type(t) != t::UNIT =>
                {
                    self.tail_type(t)
                }
                _ => return self.tail(t) >= LEN_TAIL,
            };
        }
        false
    }
    /// What is at the end of values of the (global) type `t`, no pointer: `SIZED`, `LEN_TAIL`, `DYN_TAIL`, or
    /// `OPEN_TAIL` if that depends on an argument.
    #[inline]
    pub fn tail(&self, t: Ty) -> u8 {
        let c = self.tails[t].load(Relaxed);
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
            match self.tys[u] {
                _ if u == t::STR => break LEN_TAIL,
                Tk::Slice(_) => break LEN_TAIL,
                Tk::Dyn(..) => break DYN_TAIL,
                Tk::Struct(a) if self.adts[a].repr & crate::attr::FOREIGN != 0 => break THIN_TAIL,
                // A pointer to an `impl Trait + ?Sized` has what that needs, though nobody may know what it is.
                Tk::Proj(it, args) if self.opaque(it) && self.may_lack_opaque(it) => {
                    match self.behind_opaque(it, args) {
                        Some(x) if mods(x) != 0 => break SIZED,
                        Some(x) if matches!(self.itself(x), Some(Tk::Param(_))) || self.open_proj(x) => {
                            break OPEN_TAIL
                        }
                        Some(x) => u = x,
                        None => return SIZED,
                    }
                }
                Tk::Proj(it, _) if self.opaque(it) => break SIZED,
                // Not kept while the fields are not known.
                Tk::App(a, ..) | Tk::Struct(a) if self.adts[a].state != FieldsAre::Read => return SIZED,
                Tk::Tuple(a)
                    if n != 0 && {
                        let x = *self.list(a).last().unwrap();
                        mods(x) == 0 && x >= t::STR && self.tail(x) == SIZED && self.tail_unknown(x)
                    } =>
                {
                    return SIZED
                }
                _ => match self.tail_type(u) {
                    t::UNIT => break SIZED,
                    x if mods(x) != 0 => break SIZED,
                    x if matches!(self.itself(x), Some(Tk::Param(_))) || self.open_proj(x) => break OPEN_TAIL,
                    x => u = x,
                },
            }
        };
        self.tails[t].store(c, Relaxed);
        c
    }
    /// What values of opaque type `it` end in, see `AType::end`. None if the body that tells it waits for this one:
    /// that is noted.
    #[cold]
    fn behind_opaque(&self, it: ATyId, args: Ty) -> Option<Ty> {
        if let Some(own) = OWN_OPAQUE.with_borrow(|own| own.iter().find(|x| x.0 == it).map(|x| x.1)) {
            return Some(own);
        }
        let told = || {
            let end = self.atys[it].end.get();
            end.map(|end| self.subst(end, self.tuple_of(args)))
        };
        if let Some(end) = told() {
            return Some(end);
        }
        if it >= self.base.atys && self.sigs.peek() {
            let asked = ASKED_IN_VAIN.take();
            let found = guard(|| hiding(|| crate::instances::ask_own(self, it)));
            ASKED_IN_VAIN.set(asked);
            // The body that waits for this one may have told it all the same.
            if let Some(end) = told() {
                return Some(end);
            }
            // Any other error is told where that body is read.
            let waits = |e: &CompileError| [crate::fx::opaque::LATER, crate::fx::opaque::AGAIN].contains(&&e.msg[..]);
            if found.is_err_and(|e| !waits(&e)) {
                return None;
            }
        }
        // Such a pointer is never taken for thin on a guess: the length would be lost, and with that memory is read
        // that is not its own. A body that asked in vain is read again.
        if !IN_BODY.get() {
            fail(self.atys[it].tok, "internal compiler error: the size of an opaque type is not known yet");
        }
        ASKED_IN_VAIN.with_borrow_mut(|all| all.push(it));
        None
    }
    /// What values of `t`, which is behind an opaque type, end in: a parameter or an associated type of one, another
    /// opaque type, `str`, some slice, a trait object, or `()` if they have a size.
    pub fn size_end(&self, mut t: Ty) -> Ty {
        for _ in 0..200 {
            if mods(t) != 0 || t < t::STR {
                return t::UNIT;
            }
            match self.tys[t] {
                Tk::Slice(_) => return self.intern(Tk::Slice(t::UNIT)),
                Tk::Dyn(..) | Tk::Param(_) | Tk::Proj(..) => return t,
                _ if t == t::STR => return t,
                Tk::App(a, ..) | Tk::Struct(a) if self.adts[a].state != FieldsAre::Read => {
                    fail(self.adts[a].tok, "internal compiler error: the end of a struct is not known yet")
                }
                _ => t = self.tail_type(t),
            }
        }
        t::UNIT
    }
    /// Was `tail` asked in vain, before the fields are known or because it is endless?
    #[inline]
    pub fn tail_unknown(&self, t: Ty) -> bool {
        self.tails[t].load(Relaxed) == 0
    }
    /// Does the struct `t` end in itself?
    #[cold]
    pub fn endless_tail(&self, mut t: Ty) -> bool {
        for _ in 0..200 {
            t = self.tail_type(t);
            if t == t::UNIT || mods(t) != 0 || t.is_prim() {
                return false;
            }
        }
        true
    }
    /// `t`, or what is behind it if it is an opaque type that may have no size: code is made for that.
    #[inline]
    fn unveiled(&self, mut t: Ty) -> Ty {
        while mods(t) == 0 && !t.is_prim() && !t.is_local() && self.hasj(t) {
            match self.tys[t] {
                Tk::Proj(it, args) if self.opaque(it) => t = self.reveal(it, args),
                _ => break,
            }
        }
        t
    }
    /// What the last field of the struct `t` ends in, if that may have no size, or `()`.
    pub fn tail_type(&self, t: Ty) -> Ty {
        match self.tys[t] {
            Tk::App(a, s) => {
                let x = self.adts[a].tail;
                if x == t::UNIT {
                    x
                } else {
                    self.subst(x, self.list(s))
                }
            }
            Tk::Struct(a) => self.adts[a].tail,
            // A parameter, or what ends in one.
            Tk::Proj(it, args) if self.opaque(it) && self.tail(t) == OPEN_TAIL => {
                self.behind_opaque(it, args).unwrap_or(t::UNIT)
            }
            Tk::Tuple(a) if a.len() != 0 => {
                let x = *self.list(a).last().unwrap();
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
        t = self.unveiled(t);
        while !(t == t::STR || matches!(self.itself(t), Some(Tk::Slice(_) | Tk::Dyn(..)))) {
            t = self.unveiled(self.tail_type(t));
        }
        t
    }
    /// Types passed in no register at all (must agree with the body pass).
    pub fn is_unit(&self, t: Ty) -> bool {
        t <= t::NEVER
    }
    #[inline]
    pub fn is_fat(&self, t: Ty) -> bool {
        // Exactly one pointer level over something without a size.
        mods(t) != 0 && mods(t) >> 3 == 0 && {
            let b = t.base();
            b >= t::STR && !b.is_local() && self.tail(b).wrapping_sub(LEN_TAIL) < 2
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
        let l = self.lay.row(t).get();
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
        if t.is_prim()
            || mods(t) != 0
            || !matches!(self.itself(t), Some(Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..))
                if self.adts[a].thin != Thin::No)
        {
            t
        } else {
            self.inner_of(t)
        }
    }
    #[inline]
    fn inner_of(&self, t: Ty) -> Ty {
        match Maybe::of_bits(self.inners[t].load(Relaxed)).get() {
            None => self.find_inner(t),
            Some(x) => x,
        }
    }
    /// Is it known that `inner` gives type `t` itself?
    #[inline]
    pub fn own_inner(&self, t: Ty) -> bool {
        self.inners[t].load(Relaxed) == Maybe::from(Some(t)).bits()
    }
    #[inline(never)]
    fn find_inner(&self, t: Ty) -> Ty {
        let mut r = t;
        while let Some(x) = self.thin_field(r) {
            r = x;
        }
        // Not before all fields are known.
        if self.adt(t).is_some_and(|a| a.state == FieldsAre::Read) && self.plain(t) {
            self.inners[t].store(Maybe::from(Some(r)).bits(), Relaxed);
        }
        r
    }
    /// One step of `inner`.
    fn thin_field(&self, t: Ty) -> Option<Ty> {
        if mods(t) != 0 || t.is_prim() {
            return None;
        }
        let (i, l) = match self.tys[t] {
            Tk::Struct(i) | Tk::Enum(i) => (i, &[][..]),
            Tk::App(i, s) => (i, self.list(s)),
            _ => return None,
        };
        let a = &self.adts[i];
        if a.thin == Thin::No || a.nf == 0 {
            return None;
        }
        let f = |k: FieldId| self.subst(self.fields[k].ty, l);
        match a.thin {
            Thin::Transparent => {
                // With parameters only a marker is known to be empty.
                let sized = |f: Ty| {
                    mods(f) != 0
                        || if self.plain(f) {
                            self.layout(f).size != 0
                        } else {
                            !matches!(self.itself(f), Some(Tk::App(i, ..)) if self.is_lang(i, La::PHANTOM))
                        }
                };
                Some(a.f0.run(a.nf).map(f).find(|x| sized(*x)).unwrap_or_else(|| {
                    if a.f0.run(a.nf).any(|k| self.is_unit(self.inner(f(k)))) {
                        t::UNIT
                    } else {
                        f(a.f0)
                    }
                }))
            }
            Thin::LikeOption => {
                let (v, w) = (&self.variants[a.variants], &self.variants[a.variants.nth(1)]);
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
                            let y = f(w.fields.nth(k));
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
            // The allocator behind the pointer.
            Thin::Box | Thin::No => {
                let y = f(a.f0.nth(1));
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
        match self.tys[t] {
            Tk::FnPtr(_, _) => true,
            Tk::Struct(a) | Tk::App(a, ..) => {
                self.is_lang(a, La::NON_NULL)
                    || self.is_lang(a, La::NON_ZERO) && self.layout(t).size != 16
                    || matches!(self.adts[a].thin, Thin::Transparent | Thin::Box)
                        && !self.hides(a)
                        && self.thin_field(t).is_some_and(|x| self.never_null(x))
            }
            _ => false,
        }
    }
    /// May what is in it be anything, for an enum around it?
    fn hides(&self, a: AdtId) -> bool {
        self.adts[a].repr & attr::UNION != 0 || self.is_lang(a, La::UNSAFE_CELL) || self.is_lang(a, La::MAYBE_UNINIT)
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
            return if self.is_fat(t) && self.tail(t.base()) == DYN_TAIL {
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
        if t.is_prim() {
            return PLAIN;
        }
        if let Some(Tk::FnPtr(_, _)) = self.itself(t) {
            return Lx { niche: self.nonnull(0), ..PLAIN };
        }
        self.layout(t);
        match self.lxi.row(t).get() {
            0 => PLAIN,
            i => self.lxs[i as usize - 1].lx(),
        }
    }
    fn nonnull(&self, off: u32) -> Option<Niche> {
        Some(Niche { off, lg: (self.pk & 3) as u32, lo: 1, hi: u64::MAX >> (64 - 8 * self.pw) })
    }
    /// What has no variants has discriminant 0 for `discriminant_value`.
    pub fn no_enum(&self, t: Ty) -> bool {
        !self.adt(t).is_some_and(|a| a.is_enum() && a.nvariants != 0)
    }
    /// How to tell from an enum of concrete type `t` whether it is of variant `v`.
    pub fn is_variant(&self, t: Ty, v: VariantId) -> Is {
        let e = self.enc(t);
        let i = v.behind(self.adt(t).unwrap().variants);
        if e.one != NONE {
            return if e.one == i { Is::Always } else { Is::Never };
        }
        if e.big == NONE {
            return Is::In(e.off, e.kind, wrap(self.disc(v), e.kind), 1);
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
    pub fn says(&self, t: Ty, v: VariantId) -> Option<(u32, u8, i64, Option<i64>)> {
        let e = self.enc(t);
        let i = v.behind(self.adt(t).unwrap().variants);
        if e.one != NONE || e.big == i {
            return None;
        }
        if e.kind & MIXW != 0 {
            let d = self.disc128(v);
            return Some((e.off, KPTR, d as i64, Some((d >> 64) as i64)));
        }
        let say = |k: u8, v: i64| Some((e.off, k, v, e.wide.then_some(v >> 63)));
        if e.big == NONE {
            return say(e.kind, wrap(self.disc(v), e.kind));
        }
        // One that cannot be needs none.
        if i.wrapping_sub(e.from) >= e.n {
            return None;
        }
        say(e.kind & !BOTHW, wrap(e.start.wrapping_add((i - e.from) as i64), e.kind))
    }
    /// The variant of an enum of concrete type `t`, by what is at an offset in it: `None` is an address, which is not
    /// 0.
    pub fn variant_of(&self, t: Ty, at: impl Fn(u32, u8) -> Option<i64>) -> Option<VariantId> {
        let (e, a) = (self.enc(t), self.adt(t).unwrap());
        if e.one != NONE {
            return Some(a.variants.nth(e.one));
        }
        let two = || Some((at(e.off, KPTR)?, at(e.off + 8, KPTR)?));
        let x = if e.kind & (BOTHW | MIXW) == 0 {
            at(e.off, e.kind)
        } else if e.kind & MIXW != 0 {
            two().map(|(x, y)| mixed(x as u64 as i128 | (y as i128) << 64))
        } else {
            two().map(|(x, y)| x | y)
        };
        a.variants.run(a.nvariants).find(|v| match (self.is_variant(t, *v), x) {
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
        let mut of = vec![];
        let mut x = PLAIN;
        let l = match self.tys[ty] {
            Tk::Tuple(a) => {
                let p: Vec<Part> = self.list(a).iter().map(|t| self.part(*t)).collect();
                let l = layout::fields(&p, 0, Shape::Tail, &mut of);
                self.keep_offsets(ty, &of);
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
            Tk::Closure(c, a) if self.clos[c].kind.peek().is_block() => {
                let _in = Inside::closure(self, ty);
                let c = &self.clos[c];
                let a = self.tuple_of(a);
                let p: Vec<Part> = self.list(c.caps.peek()).iter().map(|t| self.part(self.subst(*t, a))).collect();
                let at = self
                    .states
                    .slice(c.at.peek() as usize, (c.caps.peek().len() - c.st.peek() - 1) as usize);
                let state = |i: usize| {
                    if i <= c.st.peek() as usize {
                        NONE
                    } else {
                        at[i - c.st.peek() as usize - 1]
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
                self.keep_offsets(ty, &of);
                self.lay_ok(ty, up(size, align), align)
            }
            Tk::Closure(c, a) => {
                let _in = Inside::closure(self, ty);
                let c = &self.clos[c];
                let a = self.tuple_of(a);
                let p: Vec<Part> = self.list(c.caps.peek()).iter().map(|t| self.part(self.subst(*t, a))).collect();
                let l = layout::fields(&p, 0, Shape::Sized, &mut of);
                self.keep_offsets(ty, &of);
                (x.niche, x.un) = (l.niche, p.iter().any(|f| f.un));
                self.lay_ok(ty, l.size, l.lg)
            }
            Tk::Array(e, n) => {
                let f = self.layout(e);
                if !n.is_zero() {
                    let y = self.lx(e);
                    (x.niche, x.un) = (y.niche, y.un);
                }
                self.lay_ok(ty, (f.size as u64).saturating_mul(self.count(n)), f.lg)
            }
            Tk::Struct(a) | Tk::Enum(a) => {
                crate::fields::need(self, a);
                let ad = self.adts[a];
                let _in = Inside::enter(self, ty, &ad);
                if ad.np != 0 {
                    fail(
                        ad.tok,
                        format!("missing generics for {} `{}`", crate::wording::adt_kind(&ad), self.name(ad.name)),
                    );
                }
                let p: Vec<Part> = self
                    .fields
                    .slice(ad.f0, ad.nf as usize)
                    .iter()
                    .map(|f| self.part(f.ty))
                    .collect();
                let l;
                (l, x) = self.lay_adt(a, &p, &mut of, ty);
                for (j, o) in of.iter().enumerate() {
                    self.fields[ad.f0.nth(j as u32)].off.set(*o);
                }
                l
            }
            Tk::App(a, s) => {
                crate::fields::need(self, a);
                let ad = self.adts[a];
                let _in = Inside::enter(self, ty, &ad);
                let args = self.list(s);
                let p: Vec<Part> = self
                    .fields
                    .slice(ad.f0, ad.nf as usize)
                    .iter()
                    .map(|f| self.part(self.subst(f.ty, args)))
                    .collect();
                let l;
                (l, x) = self.lay_adt(a, &p, &mut of, ty);
                self.keep_offsets(ty, &of);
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
                        self.atys[it].hid.get().is_some()
                    }) =>
            {
                let r = self.reveal(it, a);
                let l = self.layout(r);
                x = self.lx(r);
                l
            }
            _ => {
                if *crate::fx::slice::WHERE {
                    eprintln!("NO SIZE {} {:?} {}", self.tyname(ty), self.itself(ty), std::backtrace::Backtrace::force_capture());
                }
                fail(0, "type has no size")
            }
        };
        if x.niche.is_some() || x.un || x.enc.kind != 0 || x.enc.one != NONE {
            self.lxi.row(ty).set(self.lxs.extend(&[x.keep()]) + 1);
        }
        // `align > 1 || size != MAX` marks completion. One that is too large is never complete: it is an error for the
        // instance.
        if l.size as u64 != TOO_LARGE {
            self.lay.row(ty).set(l);
        }
        l
    }
    /// All bits of the discriminant of variant `v`, of which `disc` tells one of 128 bits only as `mixed`.
    #[cold]
    pub fn disc128(&self, v: VariantId) -> i128 {
        let d = self.disc(v);
        let x = &self.variants[v];
        if x.state.peek() == DiscIs::KnownWide {
            crate::ceval::wide_of(self, Ty::of_bits(x.disc.peek() as u32)) as i128
        } else {
            d as i128
        }
    }
    /// The discriminant of variant `v`. Those that a constant asks for before all are known are evaluated then.
    #[inline]
    pub fn disc(&self, v: VariantId) -> i64 {
        let x = &self.variants[v];
        if x.state.peek() == DiscIs::Known {
            x.disc.peek()
        } else {
            crate::discriminants::need(self, v)
        }
    }
    /// Is `t` an enum without fields, held in a register? May be asked before its layout can be computed.
    #[inline]
    pub fn is_cenum(&self, t: Ty) -> bool {
        let Some(Tk::Enum(a)) = self.itself(t) else {
            return false;
        };
        // The body that is read may be the one that tells what is in the opaque type of a field.
        if self.ready.peek() == 3 && !self.aliased.load(Relaxed) {
            self.layout(t).kind != 0
        } else {
            self.unit_only(a)
        }
    }
    #[cold]
    fn unit_only(&self, a: AdtId) -> bool {
        let vs = || {
            let a = &self.adts[a];
            self.variants.slice(a.variants, a.nvariants as usize).iter()
        };
        if vs().any(|v| v.kind != Form::Unit) {
            crate::fields::need(self, a);
        }
        self.adts[a].drop.is_none()
            && !self.adts[a].int_type().is_some_and(crate::fx::wide::is_wide)
            && self.adts[a].repr & attr::ALIGNED == 0
            && self.adts[a].np == 0
            && vs().all(|v| v.nfields == 0)
            && (vs().len() > 1 || self.adts[a].repr & attr::C != 0 || self.adts[a].repr >> 8 != 0)
    }
    /// What a constructor of `a` needs, if constants are evaluated before all fields and discriminants are known.
    #[cold]
    pub fn early(&self, a: AdtId) {
        crate::fields::need(self, a);
        let x = self.adts[a];
        if x.np != 0 {
            if x.is_enum() {
                self.discs(a);
            }
        } else if !self.is_cenum(x.ty) {
            self.layout(x.ty);
        }
    }
    /// Makes sure that all discriminants of an enum are known.
    pub fn discs(&self, a: AdtId) {
        let a = self.adts[a];
        for v in a.variants.run(a.nvariants) {
            self.disc(v);
        }
    }
    /// Where the offsets of the fields of `t` begin in `offs`: of an `App`, a tuple or a closure that has a layout.
    #[inline]
    fn first_offset(&self, t: Ty) -> u32 {
        debug_assert!(matches!(self.itself(t), Some(Tk::App(..) | Tk::Tuple(..) | Tk::Closure(..))));
        self.found.row(t).get()
    }
    #[inline]
    fn keep_offsets(&self, t: Ty, offsets: &[u32]) {
        debug_assert!(matches!(self.itself(t), Some(Tk::App(..) | Tk::Tuple(..) | Tk::Closure(..))));
        self.found.row(t).set(self.offs.extend(offsets));
    }
    /// Byte offset of a tuple element, or of a field (global index) of an applied generic type.
    pub fn field_off(&self, t: Ty, i: u32) -> u64 {
        match self.tys[t] {
            Tk::App(a, ..) => {
                self.layout(t);
                self.offs[(self.first_offset(t) + i - self.adts[a].f0.bits()) as usize] as u64
            }
            Tk::Array(e, _) => i as u64 * self.layout(e).size as u64,
            Tk::Closure(..) | Tk::Tuple(..) => {
                self.layout(t);
                self.offs[(self.first_offset(t) + i) as usize] as u64
            }
            Tk::Struct(_) | Tk::Enum(_) => {
                self.layout(t);
                self.fields[FieldId::at(i)].off.peek() as u64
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
            CompileError::new(ad.tok, "SIMD vector's only field must be an array")
                .label(name())
                .raise()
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
                        str_bytes(self.lit(self.tok(q + 2).payload()), 0)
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
    fn lay_adt(&self, a: AdtId, p: &[Part], of: &mut Vec<u32>, ty: Ty) -> (Layout, Lx) {
        let ad = &self.adts[a];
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
            if self.is_lang(a, La::UNSAFE_CELL) {
                x.niche = None;
            } else if self.is_lang(a, La::MAYBE_UNINIT) {
                x = PLAIN;
            } else if self.is_lang(a, La::NON_NULL) {
                x.niche = self.nonnull(0);
            }
            // `pattern_type!`: the arguments behind the type say from where to where, both as numbers without a sign. A
            // fat pointer has it in its address.
            else if a.row() != 0 && self.is_lang(a, La::PATTERN) {
                let Some(Tk::App(_, s)) = self.itself(ty) else {
                    unreachable!()
                };
                let at = |i| crate::ceval::wide_of(self, self.list(s)[i as usize]);
                x.niche = Niche::within(
                    if mods(self.list(s)[0]) != 0 {
                        (self.pk & 3) as u32
                    } else {
                        l.size.trailing_zeros()
                    },
                    at(1),
                    at(2),
                );
            }
            // An integer or `char` that is not 0.
            else if self.is_lang(a, La::NON_ZERO) {
                x.niche = Some(p[0].niche.map_or(
                    Niche {
                        off: 0,
                        lg: l.size.trailing_zeros(),
                        lo: 1,
                        hi: u64::MAX >> (64 - 8 * l.size.min(8)),
                    },
                    |n| Niche { lo: 1, ..n },
                ));
            } else if self.is_lang(a, La::NANOS) {
                x.niche = Some(Niche { off: 0, lg: 2, lo: 0, hi: 999_999_999 });
            }
            return (self.lay_ok(ty, l.size, l.lg), x);
        }
        let vs = self.variants.slice(ad.variants, ad.nvariants as usize);
        let ps: Vec<&[Part]> = vs
            .iter()
            .map(|v| &p[v.fields.behind(ad.f0) as usize..][..v.nfields as usize])
            .collect();
        // The only one may ask for the size of its own type.
        let ds: Vec<i64> = if ad.nvariants == 1 && ad.repr & !attr::ALIGNED & !attr::LOG == 0 {
            vec![0]
        } else {
            ad.variants.run(ad.nvariants).map(|v| self.disc(v)).collect()
        };
        let int = if let Some(int) = ad.int_type().filter(|int| !crate::fx::wide::is_wide(*int)) {
            self.layout(int).kind
        } else if ad.int_type().is_none() {
            0
        } else {
            let small = |v| self.disc128(v).unsigned_abs() < 1 << 62;
            MIXW | (ad.variants.run(ad.nvariants).all(small) as u8) << 3
        };
        let (l, x) = layout::variants(&ps, &ds, ad.repr, int, of);
        let mut y = self.lay_ok(ty, l.size, l.lg);
        if vs.iter().all(|v| v.nfields == 0)
            && ad.drop.is_none()
            && ad.repr & attr::ALIGNED == 0
            && x.enc.kind & MIXW == 0
        {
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
}

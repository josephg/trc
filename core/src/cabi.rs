//! The C calling conventions: Apple's for arm64 (AAPCS64 with packed stack arguments), System V and that of Windows for
//! x86-64, clang's for wasm32.
//!
//! Only what our own convention does not do is here: aggregates, arguments on the stack, small integers from outside.
use crate::lex::Token;
use crate::{attr, cg::*, fx::wide::is_wide, glob::*, ir::*, target::Arch};

/// How a parameter travels. `reg`: in registers from this one on (wasm: as this parameter), or `NONE`: at `off` of the
/// stack arguments. Floats: in vector registers from `vreg` on, and so those units of `By::Bytes` whose bits `sse` has.
#[derive(Clone, Copy)]
pub struct Pass {
    pub reg: u32,
    pub vreg: u32,
    pub sse: u8,
    pub off: u32,
    pub by: By,
    /// Of the value itself
    pub lay: Layout,
}
/// Nothing, as it has no size | a scalar | the address of a copy | the bytes in units of 8 | the only scalar in it, of
/// this kind | so many floats of this kind | a 128-bit integer as two i64
#[derive(Clone, Copy, PartialEq)]
pub enum By {
    None,
    Val,
    Ref,
    Bytes,
    One(u8),
    Hfa(u8, u32),
    Two,
    /// x86-64: 16 bytes, or 32 or 64, in one vector register
    Wide,
}
/// `regs`: of the others. `stack`: bytes of arguments there, which begin at a multiple of `align`. `ret`: `By::Ref` if
/// the caller passes an address for the result. `vregs`: how many vector registers have arguments.
pub struct CSig {
    pub args: Vec<Pass>,
    pub stack: u32,
    pub align: u32,
    pub ret: Pass,
    pub vregs: u32,
    pub regs: u32,
}
/// Parameters, result, how many of the parameters come before `...`, or `NONE`, and is it as Windows has it?
pub type CFn = (Vec<Ty>, Ty, u32, bool);

/// The kind of the halves of a 128-bit integer among `leaves`.
const HALF: u8 = KPTR | 0x40;
/// A vector of 8, 16, 32 or 64 bytes, plus log2 of that; also as a load kind for `Cg::cmem`.
const VEC: u8 = 0x80 | FL;
/// The size of a scalar or vector of this kind.
fn bytes(k: u8) -> u32 {
    1 << if k & VEC == VEC { k & 7 } else { k & 3 }
}
/// Has `t` 128 bits as an integer, or as an enum without data, which travels as the integer of its discriminant?
fn is_wide_integer(g: &G, t: Ty) -> bool {
    let is_enum = |a: &Adt| a.is_enum() && a.nf == 0 && a.int_type().is_some_and(is_wide);
    is_wide(t) || g.adt(t).is_some_and(is_enum)
}
/// The scalars in a value of type `t` at `off`. With floats, classes come from this: x86-64 one per 8 bytes, arm64 up
/// to 4 equal ones (HFA).
fn leaves(g: &G, t: Ty, off: u32, f: &mut dyn FnMut(u32, u8)) {
    let l = g.layout(t);
    if l.size == 0 {
        return;
    }
    if l.kind != 0 {
        return f(off, l.kind);
    }
    if mods(t) != 0 {
        f(off, g.pk);
        return f(off + g.pw, g.pk);
    }
    if is_wide_integer(g, t) {
        f(off, HALF);
        return f(off + 8, HALF);
    }
    match g.look(t) {
        Tk::Array(e, n) => {
            let z = g.layout(e).size;
            for i in 0..if z == 0 { n.or_many().min(1) } else { n.known() } {
                leaves(g, e, off + i * z, f);
            }
        }
        Tk::Tuple(a) => {
            for i in 0..a.len() {
                leaves(g, g.list(a)[i as usize], off + g.field_off(t, i) as u32, f);
            }
        }
        Tk::Pattern(of, ..) => leaves(g, of, off, f),
        Tk::Closure(c, a) => {
            let c = &g.clos[c];
            for i in 0..c.caps.peek().len() {
                leaves(g, g.subst(g.list(c.caps.peek())[i as usize], g.tuple_of(a)), off + g.field_off(t, i) as u32, f);
            }
        }
        _ => {
            let (a, args) = (
                g.adt(t).unwrap(),
                if let Some(Tk::App(_, s)) = g.itself(t) {
                    g.list(s)
                } else {
                    &[]
                },
            );
            // Around a niche: that is in the largest variant.
            if a.repr & attr::SIMD != 0 {
                return f(off, VEC | l.size.trailing_zeros() as u8);
            }
            let e = g.enc(t);
            if a.is_enum() && e.one == NONE && e.big == NONE {
                if e.kind & MIXW != 0 {
                    f(off, KPTR);
                    f(off + 8, KPTR);
                } else {
                    f(off, e.kind);
                }
            }
            for i in a.f0.run(a.nf) {
                leaves(g, g.subst(g.fields[i].ty, args), off + g.field_off(t, i.bits()) as u32, f);
            }
        }
    }
}
/// Is there a vector in it that may travel in a register of vectors?
fn vectors(g: &G, t: Ty, l: Layout) -> bool {
    l.size.wrapping_sub(1) < 64 && mods(t) == 0 && !t.is_prim() && g.inside(t, attr::SIMD)
}
#[cold]
fn no_vectors(g: &G, t: Ty) -> ! {
    crate::fail::unsupported(
        g.adt(t).map_or(0, |a| a.tok),
        format!("unsupported: type `{}` with this `repr` in a call from or to C", g.tyname(t)),
    )
}
/// x86-64: how `t`, with vectors in it, travels; which of its units of 8 are in vector registers of their own; and
/// without empty ones at the end, its size.
#[cold]
fn sysv_vectors(g: &G, t: Ty, l: Layout) -> (By, u8, u32) {
    // 1 an integer, 2 a float or the first unit of a vector, 3 another one of a vector. What is less wins.
    let (mut cls, mut bad) = ([4u8; 8], false);
    leaves(g, t, 0, &mut |o, k| {
        bad |= o % bytes(k) != 0;
        for w in o / 8..(o + bytes(k)).div_ceil(8) {
            let c = &mut cls[w as usize];
            *c = (*c).min(if k & FL == 0 {
                1
            } else if w == o / 8 {
                2
            } else {
                3
            });
        }
    });
    let n = l.size.div_ceil(8) as usize;
    if bad || n > 2 && (cls[0] != 2 || cls[1..n].iter().any(|c| *c != 3)) {
        return (By::Ref, 0, l.size);
    }
    if n > 1 && cls[0] == 2 && cls[1] == 3 {
        return (By::Wide, 0, l.size);
    }
    let sse = (0..n).map(|i| ((cls[i] | 1 == 3) as u8) << i).sum::<u8>();
    (By::Bytes, sse, if n == 2 && cls[1] == 4 { 8 } else { l.size })
}
/// The first of these types that goes in a vector register of 32 or 64 bytes for C, for which `f` does not have the
/// feature, and that. Those with parameters are left out.
#[cold]
pub fn lacking(g: &G, l: &[Ty], ret: Ty, f: FnId) -> Option<(Ty, &'static str)> {
    if g.target.arch != Arch::X64 {
        return None;
    }
    l.iter()
        .copied()
        .chain([ret])
        .filter(|t| !t.is_local() && !g.hasp(*t) && !g.no_size(*t))
        .find_map(|t| {
            let l = g.layout(t);
            if l.size <= 16 || !vectors(g, t, l) || sysv_vectors(g, t, l).0 != By::Wide {
                return None;
            }
            let n = if l.size <= 32 { "avx" } else { "avx512f" };
            (!g.has_feature(Some(f), n)).then_some((t, n))
        })
}
/// In C it is an array there, which goes as its address.
fn valist(g: &G, t: Ty) -> bool {
    mods(t) == 0 && matches!(g.itself(t), Some(Tk::App(a, _) | Tk::Struct(a)) if a == g.lang_adt(La::VALIST))
}
pub fn classify(g: &G, params: &[Ty], ret: Ty) -> CSig {
    classify_v(g, params, ret, NONE)
}
/// With `fixed` parameters before `...`. For wasm only those may be given. The convention of Windows on x86-64: each
/// argument has a place of its own, the first four a register (`reg` is its number among those of System V), the others
/// are behind room for these four. What does not have the size of a register goes as the address of a copy, and what
/// has no size takes a place, too.
pub fn classify_win(g: &G, params: &[Ty], ret: Ty) -> CSig {
    let by = |t: Ty| {
        let t = g.c_inner(t);
        if g.is_unit(t) {
            return (By::None, Layout { size: 0, lg: 0, kind: 0 });
        }
        let l = g.layout(t);
        if l.size == 8 && vectors(g, t, l) {
            no_vectors(g, t);
        }
        (
            if l.size == 0 {
                By::None
            } else if l.kind != 0 {
                By::Val
            } else if l.size <= 8 && l.size.is_power_of_two() {
                By::Bytes
            } else {
                By::Ref
            },
            l,
        )
    };
    let (mut rb, rl) = by(ret);
    let inner = g.c_inner(ret);
    if is_wide_integer(g, inner) || g.vector(inner).is_some() {
        rb = By::Wide;
    }
    let first = (rb == By::Ref) as u32;
    let args: Vec<Pass> = params
        .iter()
        .zip(first..)
        .map(|(t, n)| {
            let (by, lay) = by(*t);
            let p = Pass { reg: NONE, vreg: 0, sse: 0, off: 0, by, lay };
            if by == By::None {
                p
            } else if n > 3 {
                Pass { off: 8 * n, ..p }
            } else if by == By::Val && lay.kind & FL != 0 {
                Pass { reg: n, vreg: n, ..p }
            } else {
                Pass { reg: WIN[n as usize], ..p }
            }
        })
        .collect();
    CSig {
        stack: 8 * (args.len() as u32 + first).max(4),
        align: 16,
        args,
        regs: 0,
        vregs: 0,
        ret: Pass { reg: 0, vreg: 0, sse: 0, off: 0, by: rb, lay: rl },
    }
}
/// rcx, rdx, r8 and r9, as numbers of arguments of System V.
const WIN: [u32; 4] = [3, 2, 4, 5];
pub fn classify_v(g: &G, params: &[Ty], ret: Ty, fixed: u32) -> CSig {
    let arch = g.target.arch;
    let by = |t: Ty| -> (By, Layout, u8, u32) {
        let t = g.c_inner(t);
        if g.is_unit(t) {
            return (By::None, Layout { size: 0, lg: 0, kind: 0 }, 0, 0);
        }
        let l = g.layout(t);
        if l.kind == 0 && vectors(g, t, l) {
            match arch {
                Arch::X64 => {
                    let (by, sse, size) = sysv_vectors(g, t, l);
                    return (by, l, sse, size);
                }
                Arch::Wasm32 => no_vectors(g, t),
                _ => {}
            }
        }
        // `size`: without units of 8 at the end that have nothing in them.
        let (mut sse, mut size) = (0, l.size);
        (
            if l.size == 0 {
                By::None
            } else if l.kind != 0 {
                By::Val
            } else if arch == Arch::Arm64 {
                let (mut n, mut k) = (0, 0);
                // How often a part is there does not count: some may be in the same place, in a union.
                if l.size <= 64 {
                    leaves(g, t, 0, &mut |o, x| {
                        if n == 0 {
                            k = x;
                        } else if x != k {
                            k = 0;
                        }
                        n = n.max(o + bytes(x));
                    });
                    n /= bytes(k);
                }
                if k & FL != 0 && n <= 4 && n * bytes(k) == l.size {
                    By::Hfa(k, n)
                } else if l.size <= 16 {
                    By::Bytes
                } else {
                    By::Ref
                }
            } else if arch == Arch::X64 {
                let (mut int, mut bad) = (0u8, l.size > 16);
                if !bad {
                    leaves(g, t, 0, &mut |o, x| {
                        bad |= o & ((1 << (x & 3)) - 1) != 0;
                        if x & FL != 0 {
                            sse |= 1 << (o / 8);
                        } else {
                            int |= 1 << (o / 8);
                        }
                    });
                }
                sse &= !int;
                if bad {
                    By::Ref
                } else {
                    if int | sse == 1 {
                        size = size.min(8);
                    }
                    By::Bytes
                }
            } else {
                let mut one = None;
                if l.size <= 8 {
                    let mut n = 0;
                    leaves(g, t, 0, &mut |_, k| {
                        n += 1;
                        one = (n == 1 && 1 << (k & 3) == l.size).then_some(k);
                    });
                }
                one.map_or(By::Ref, By::One)
            },
            l,
            sse,
            size,
        )
    };
    let (rb, rl, rs, rz) = by(ret);
    let nreg = match arch {
        Arch::Arm64 => 8,
        Arch::X64 => 6,
        _ => u32::MAX,
    };
    let (mut reg, mut vreg, mut sp, mut align) = ((rb == By::Ref && arch != Arch::Arm64) as u32, 0, 0u32, 16);
    let args = params
        .iter()
        .enumerate()
        .map(|(i, t)| {
            // Apple's arm64: all on the stack, in units of 8.
            let on = i as u32 >= fixed && arch == Arch::Arm64;
            if on {
                (reg, vreg) = (nreg, 8);
            }
            let (mut b, lay, sse, size) = by(*t);
            if b == By::None {
                return Pass { reg: NONE, vreg: 0, sse, off: 0, by: b, lay };
            }
            let v = match b {
                By::Hfa(_, n) => n,
                By::Val if lay.kind & FL != 0 && arch != Arch::Wasm32 => 1,
                By::Wide => 1,
                _ => sse.count_ones(),
            };
            let n = if b == By::Bytes {
                size.div_ceil(8) - v
            } else {
                (v == 0) as u32
            };
            // x86-64: what is larger is itself among the stack arguments.
            let copy = arch == Arch::X64 && b == By::Ref && !valist(g, *t);
            if arch == Arch::Wasm32 && lay.size == 16 && {
                let (mut n, mut w) = (0, true);
                leaves(g, *t, 0, &mut |_, k| {
                    n += 1;
                    w &= k == HALF;
                });
                n == 2 && w
            } {
                reg += 2;
                return Pass { reg: reg - 2, vreg: 0, sse: 0, off: 0, by: By::Two, lay };
            }
            if copy {
                b = By::Bytes;
            } else if n <= nreg - reg && v <= 8 - vreg {
                reg += n;
                vreg += v;
                return Pass { reg: reg - n, vreg: vreg - v, sse, off: 0, by: b, lay: Layout { size, ..lay } };
            }
            // arm64: nothing goes to a register of the same sort after the first that did not fit. Apple packs scalars
            // and floats, these also in structs with another alignment.
            if arch == Arch::Arm64 {
                if v != 0 {
                    vreg = 8;
                } else {
                    reg = nreg;
                }
            }
            let (al, size) = if arch == Arch::Arm64 && b == By::Val && !on {
                (lay.size, lay.size)
            } else if let (By::Hfa(k, _), false) = (b, on) {
                (bytes(k), lay.size)
            } else if let By::Bytes | By::Hfa(..) | By::Wide = b {
                ((lay.align()).max(8), (lay.size + 7) & !7)
            } else {
                (8, 8)
            };
            let off = (sp + al - 1) & !(al - 1);
            align = align.max(al);
            sp = off + size;
            Pass { reg: NONE, vreg: 0, sse, off, by: b, lay }
        })
        .collect();
    CSig {
        args,
        regs: reg,
        vregs: vreg,
        stack: (sp + 7) & !7,
        align,
        ret: Pass {
            reg: 0,
            vreg: 0,
            sse: rs,
            off: 0,
            by: rb,
            lay: if rb == By::Bytes { Layout { size: rz, ..rl } } else { rl },
        },
    }
}
/// A signature as `classify` takes it: of fn `f` with type arguments `args`.
pub fn sig_of(g: &G, f: FnId, args: &[Ty]) -> (Vec<Ty>, Ty) {
    let f = &g.fns[f];
    (g.list(f.params).iter().map(|t| g.subst(*t, args)).collect(), g.subst(f.ret, args))
}
/// The same for the fn `c` of a call in `b`.
#[inline(never)]
pub fn callee(g: &G, b: &Ir, c: u32) -> CFn {
    if c & GENF == 0 {
        let c = FnId::at(c);
        let (p, r) = sig_of(g, c, &[]);
        let x = &g.fns[c];
        if !x.has_body() && (!g.in_core(x.module) || g.name(g.modules[x.module].name) == "libm_") {
            no_soft(g, 0, &p, r);
        }
        return (p, r, NONE, x.win);
    }
    let (f, s, n) = b.gcalls[(c & !GENF) as usize];
    let f = f.expect_fn();
    let l = if n == TUPLE {
        g.tuple_of(res(g, b.ltres, Ty::of_bits(s)))
    } else {
        &b.gargs[s as usize..(s + n) as usize]
    };
    // For a variadic fn they are the types of what is behind its parameters.
    if g.fns[f].vari {
        let (own, l) = l.split_at(g.fns[f].np as usize);
        let (mut p, r) = sig_of(g, f, own);
        let n = p.len() as u32;
        p.extend(l);
        return (p, r, n, g.fns[f].win);
    }
    let (p, r) = sig_of(g, f, l);
    (p, r, NONE, g.fns[f].win)
}
/// `f16` and `f128` travel as an integer and in memory, which is not what C does. Between the library's own
/// declarations and compiler_builtins it does not matter.
fn no_soft(g: &G, at: u32, l: &[Ty], ret: Ty) {
    fn soft(g: &G, t: Ty, n: u32) -> bool {
        crate::fx::soft::is_soft(t)
            || mods(t) == 0
                && !t.is_prim()
                && n < 60
                && !g.hasp(t)
                && match g.look(t) {
                    Tk::Array(e, _) => soft(g, e, n + 1),
                    Tk::Struct(_) | Tk::App(..) => g.all_fields(t).iter().any(|x| soft(g, x.2, n + 1)),
                    _ => false,
                }
    }
    if let Some(t) = l.iter().chain([&ret]).find(|t| **t != Ty::NONE && soft(g, **t, 0)) {
        crate::fail::unsupported(at, format!("unsupported: `{}` in the signature of an extern fn", g.tyname(*t)));
    }
}
/// Rejects C fns with parameters that C does not have.
pub fn check(g: &G) {
    for i in g.own_fns() {
        let f = &g.fns[i];
        // One that is only declared may never be called; a call fails in `classify`.
        if !f.cabi {
            continue;
        }
        let l = g.list(f.params);
        if !f.has_body() {
            if l.iter().chain([&f.ret]).any(|t| g.vector(*t).is_some()) && !g.writes("simd_ffi") {
                fail(f.sig, "use of a SIMD type in FFI is highly experimental and may result in invalid code");
            }
            continue;
        }
        if !crate::inside() {
            no_soft(g, f.sig, l, f.ret);
        }
    }
    // Those with parameters of their own are found by `connect`.
    let is_generic = |f: &FnId| *f >= g.base.fns && g.fns[*f].is_generic() && g.own(g.fns[*f].sig);
    // An error must not be raised while the list is locked: whoever asks for it next would crash.
    let generic = g.exports.lock().unwrap().iter().filter_map(|x| x.0.as_fn()).find(is_generic);
    if let Some(f) = generic {
        fail(g.fns[f].sig - 1, "functions generic over types or consts must be mangled");
    }
    if g.customs.load(std::sync::atomic::Ordering::Relaxed) {
        for f in g.fns.slice(g.base.fns, g.own_fns().len()) {
            if f.cabi && G::custom(g.fn_marks(f)) {
                custom(g, f);
            }
        }
    }
}
/// Rejects an `extern "custom"` that is not `unsafe`, has parameters or a result, or a body other than a `naked_asm!`.
fn custom(g: &G, f: &Func) {
    if f.has_body() && !g.nakeds.lock().unwrap().contains(&f.body()) {
        fail(f.sig, "an `extern \"custom\"` function can only be declared externally or defined via naked functions");
    }
    if !f.unsaf {
        fail(
            f.sig,
            if !f.has_body() && f.home.is_own() {
                "foreign functions with the \"custom\" ABI cannot be safe"
            } else {
                "functions with the \"custom\" ABI must be unsafe"
            },
        );
    }
    if f.asyn {
        fail(f.sig, "functions with the \"custom\" ABI cannot be `async`");
    }
    custom_sig(g, f.sig);
}
/// The same for the parameters, which begin at `p`, and the result, which must not be an alias of `()` either.
pub fn custom_sig(g: &G, p: u32) {
    let q = p + g.tok(p).payload() + 1;
    let bad = if g.tok(p).payload() != 1 {
        p + 1
    } else if g.tok(q) == crate::lex::k::ARROW
        && (g.tok(q + 1).kind() != crate::lex::k::LP || g.tok(q + 1).payload() != 1)
    {
        q + 1
    } else {
        return;
    };
    fail(bad, "invalid signature for `extern \"custom\"` function");
}

/// Load kinds for `Cg::piece`: that many bytes, not a power of two; with `TAIL` at the end of a value of 8 or more.
const ODD: u8 = 0x40;
const TAIL: u8 = 0x20;
/// The load kind of unit `w` of an aggregate.
fn unit(size: u32, w: u32) -> u8 {
    let n = (size - 8 * w).min(8);
    if n.is_power_of_two() {
        8 | n.trailing_zeros() as u8
    } else {
        ODD | if w != 0 { TAIL } else { 0 } | n as u8
    }
}
/// Where the result of a C call has to be stored: the address in a slot, or the frame, plus an offset; and how it
/// travels.
pub type CRet = Option<((Option<i32>, i32), Pass)>;
/// The first vector register for arguments and results.
const V: u32 = 32;
impl Pass {
    /// Calls `f` for each part in a register: which, its offset, its size, and its load kind.
    fn parts(&self, nth: impl Fn(u32) -> u32, mut f: impl FnMut(u32, i32, u32, u8)) {
        if let By::Hfa(k, n) = self.by {
            for i in 0..n {
                f(V + self.vreg + i, (i * bytes(k)) as i32, bytes(k), k);
            }
            return;
        }
        let (mut r, mut v) = (self.reg, V + self.vreg);
        for w in 0..self.lay.size.div_ceil(8) {
            let (o, z, k) = (8 * w as i32, (self.lay.size - 8 * w).min(8), unit(self.lay.size, w));
            if self.sse >> w & 1 != 0 {
                f(v, o, z, k);
                v += 1;
            } else {
                f(nth(r), o, z, k);
                r += 1;
            }
        }
    }
}

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// As `mem`, also for vectors.
    #[inline]
    fn cmem(&mut self, store: bool, k: u8, r: u32, n: u32, off: i32) {
        if k & VEC == VEC && k & 7 != 3 {
            self.wide(store, k & 7, r - V, n, off);
        } else {
            self.mem(store, if k & VEC == VEC { KF64 } else { k }, r, n, off);
        }
    }
    /// Loads what `k` says.
    #[inline]
    pub fn piece(&mut self, k: u8, d: u32, n: u32, off: i32) {
        if k & ODD == 0 {
            return self.cmem(false, k, d, n, off);
        }
        let z = (k & 7) as i32;
        if k & TAIL != 0 {
            self.mem(false, KPTR, d, n, off + z - 8);
            return self.shr(d, 64 - 8 * z as u32);
        }
        // Two that overlap.
        let (lo, lk) = if z == 3 { (2, 9) } else { (4, 10) };
        self.mem(false, lk, Self::B, n, off + z - lo);
        self.mem(false, lk, d, n, off);
        self.join(d, Self::B, 8 * (z - lo) as u32);
    }
    /// Stores the low `z` bytes of `r`, which it may destroy.
    fn put(&mut self, r: u32, n: u32, mut off: i32, mut z: u32) {
        for lg in [3u8, 2, 1, 0] {
            if z >> lg & 1 != 0 {
                self.mem(true, 8 | lg, r, n, off);
                off += 1 << lg;
                z -= 1 << lg;
                if z != 0 {
                    self.shr(r, 8 << lg);
                }
            }
        }
    }
    /// For a call of a C fn: puts stack arguments in place and leaves in `fl` what `place` is to do for the registers.
    #[inline(never)]
    pub fn c_args(&mut self, g: &G, b: &Ir, (ps, rt, fixed, win): &CFn, sret: &mut Ref) -> CRet {
        let s = if *win {
            classify_win(g, ps, *rt)
        } else {
            classify_v(g, ps, *rt, *fixed)
        };
        if *fixed != NONE && !win {
            self.vregs = Some(s.vregs);
        }
        // `go` starts again with more room.
        if s.stack > self.out || s.align > self.out_align {
            self.out = self.out.max(s.stack);
            self.out_align = self.out_align.max(s.align);
            self.overflow = true;
        }
        let fl = std::mem::take(&mut self.fl);
        let mut out = Vec::with_capacity(8);
        let mut vs: Vec<(Ref, i32, u8, u32)> = vec![];
        let (mut ret, mut floats) = (None, vec![]);
        if *sret != NOREF && s.ret.lay.kind == 0 {
            match s.ret.by {
                By::Ref => {
                    if g.target.arch == Arch::X64 {
                        out.push((*sret, 0, 0));
                        *sret = NOREF;
                    }
                }
                By::Bytes | By::Hfa(..) | By::Wide => {
                    let at = if rk(*sret) == ADDR {
                        (None, self.home[ri(*sret)].in_frame())
                    } else {
                        let (n, off) = self.base(b, *sret, Self::A);
                        self.addi(Self::A, n, off as i64);
                        let s = self.slot();
                        self.mem(true, KPTR, Self::A, Self::SP, s);
                        (Some(s), 0)
                    };
                    ret = Some((at, s.ret));
                    *sret = NOREF;
                }
                _ => {
                    self.drop1(b, *sret);
                    *sret = NOREF;
                }
            }
        }
        let mut it = fl.iter();
        // `place` puts the arguments into the registers of System V. From there they go to those of Windows, the last
        // one first: each goes to one that none before it came from.
        let to = |s: &mut Self, r: u32| {
            if *win {
                s.then.push((Self::arg(r as usize), Self::arg(s.then.len())));
            }
        };
        if *win && !out.is_empty() {
            to(self, WIN[0]);
        }
        for (a, t) in s.args.iter().zip(ps) {
            if g.is_unit(g.inner(*t)) {
                continue;
            }
            let &(r, o, mut k) = it.next().unwrap();
            // Of a struct of a fat pointer `call` made two.
            if k != 0 && g.is_fat(g.inner(*t)) {
                it.next();
                k = 0;
            }
            match a.by {
                By::None => self.drop1(b, r),
                By::Bytes | By::Hfa(..) if a.reg != NONE => {
                    let mut n = 0;
                    to(self, a.reg);
                    a.parts(
                        |_| 0,
                        |to, at, _, k| {
                            n += 1;
                            if to >= V {
                                vs.push((r, o + at, k, to));
                            } else {
                                out.push((r, o + at, k));
                            }
                        },
                    );
                    if rk(r) == TMP && self.uses[ri(r)] != 255 {
                        self.uses[ri(r)] += n - 1;
                    }
                }
                By::Val if a.reg != NONE && a.lay.kind & FL != 0 => {
                    if *win && *fixed != NONE {
                        floats.push(a.vreg);
                    }
                    vs.push((r, o, k, V + a.vreg))
                }
                By::Wide if a.reg != NONE => vs.push((r, o, VEC | a.lay.size.trailing_zeros() as u8, V + a.vreg)),
                _ if a.reg != NONE => {
                    to(self, a.reg);
                    out.push((r, o, k))
                }
                By::Bytes | By::Hfa(..) | By::Wide => {
                    let (n, off) = self.base(b, r, Self::B);
                    self.copy(Self::SP, a.off as i32, n, off + o, a.lay.size);
                }
                _ => {
                    let r = if k != 0 {
                        let (n, off) = self.base(b, r, Self::A);
                        self.mem(false, k, Self::A, n, off + o);
                        Self::A
                    } else {
                        self.reg(b, r, Self::A)
                    };
                    self.mem(
                        true,
                        if a.by == By::Val && g.target.arch == Arch::Arm64 {
                            a.lay.kind
                        } else {
                            KPTR
                        },
                        r,
                        Self::SP,
                        a.off as i32,
                    );
                }
            }
        }
        self.then.reverse();
        // With `...` floats are in both.
        for n in floats {
            self.then.push((Self::arg(WIN[n as usize] as usize), V + n));
        }
        if !vs.is_empty() {
            self.c_floats(b, vs);
        }
        self.fl = out;
        ret
    }
    /// Loads vector registers for a call: first what comes from others of them, each when nothing needs its target any
    /// more.
    fn c_floats(&mut self, b: &Ir, mut l: Vec<(Ref, i32, u8, u32)>) {
        let from = |s: &Self, x: &(Ref, i32, u8, u32)| {
            if x.2 == 0 && rk(x.0) == TMP && !b.insts[ri(x.0)].crosses() && s.loc[ri(x.0)].k == Lk::Reg {
                s.loc[ri(x.0)].r as u32
            } else {
                0
            }
        };
        let mut held = 0; // the target of what a cycle left in A
        loop {
            let src: Vec<u32> = l.iter().map(|x| from(self, x)).collect();
            if held != 0 && !src.contains(&held) {
                self.mov(held, Self::A);
                held = 0;
            }
            let Some(i) = (0..l.len()).find(|&i| src[i] >= V && !(0..l.len()).any(|j| j != i && src[j] == l[i].3))
            else {
                let Some(i) = src.iter().position(|s| *s >= V) else {
                    break;
                };
                let r = self.reg(b, l[i].0, Self::B);
                self.mov(Self::A, r);
                held = l.swap_remove(i).3;
                continue;
            };
            let r = self.reg(b, l[i].0, Self::B);
            if r != l[i].3 {
                self.mov(l[i].3, r);
            }
            l.swap_remove(i);
        }
        for (r, o, k, to) in l {
            if k != 0 {
                let (n, off) = self.base(b, r, Self::B);
                self.cmem(false, k, to, n, off + o);
            } else {
                let r = self.reg(b, r, to);
                if r != to {
                    self.mov(to, r);
                }
            }
        }
    }
    /// Stores a result that came in registers.
    pub fn c_result(&mut self, (at, p): ((Option<i32>, i32), Pass)) {
        let n = self.at(at, Self::B);
        if p.by == By::Wide {
            self.wide(true, p.lay.size.trailing_zeros() as u8, 0, n, at.1);
        } else {
            p.parts(
                |r| [Self::R0, Self::R1][r as usize],
                |r, o, z, k| {
                    if r >= V {
                        self.cmem(true, k, r, n, at.1 + o);
                    } else {
                        self.put(r, n, at.1 + o, z);
                    }
                },
            );
        }
        if let Some(s) = at.0 {
            self.slots_free.push((s as u32 - self.spill_base) / 8);
        }
    }
    /// Parameters of a C fn. Here no local lives in an argument register.
    #[inline(never)]
    pub fn c_params(&mut self, g: &G, b: &Ir) {
        let (named, rest) = match b.params.split_last() {
            Some((l, x)) if l & REST != 0 => (x, Some(l & !REST)),
            _ => (b.params, None),
        };
        let ps: Vec<Ty> = named.iter().map(|l| res(g, b.ltres, b.locals[*l as usize].ty)).collect();
        let rt = res(g, b.ltres, b.ret);
        let s = if b.win {
            classify_win(g, &ps, rt)
        } else {
            classify(g, &ps, rt)
        };
        if s.ret.by == By::Ref {
            let r = if g.target.arch == Arch::X64 {
                Self::arg(if b.win { WIN[0] as usize } else { 0 })
            } else {
                Self::SRET
            };
            self.to_home(ri(b.sret), KPTR, r);
        }
        let (up, base) = self.stack_param(Self::NARG);
        if let Some(l) = rest {
            let home = self.home[l as usize];
            if !home.is_nowhere() {
                // Where the arguments behind the parameters are on the stack. x86-64: that, how much of the registers
                // is taken, and what is in all of them.
                let from = (base + s.stack as i32) as i64;
                if let Lives::Register(r) = home.get() {
                    self.addi(r, up, from);
                } else {
                    self.addi(Self::A, up, from);
                    self.mem(true, KPTR, Self::A, Self::SP, home.in_frame());
                }
                if g.target.arch == Arch::X64 {
                    let at = home.in_frame();
                    self.movi(Self::A, s.regs as i64 * 8 | (48 + 16 * s.vregs as i64) << 32);
                    self.mem(true, KPTR, Self::A, Self::SP, at + 8);
                    for i in 0..6 {
                        self.mem(true, KPTR, Self::arg(i), Self::SP, at + 16 + 8 * i as i32);
                    }
                    for i in 0..8 {
                        self.mem(true, KF64, V + i, Self::SP, at + 64 + 16 * i as i32);
                    }
                }
            }
        }
        // Vector registers first: the others copy with them.
        for on in 0..3 {
            for (a, &l) in s.args.iter().zip(named) {
                let home = self.home[l as usize];
                let fl = match a.by {
                    By::Hfa(..) | By::Wide => true,
                    By::Val => a.lay.kind & FL != 0,
                    _ => a.sse != 0,
                };
                if a.by == By::None || home.is_nowhere() || on != if a.reg == NONE { 2 } else { !fl as u32 } {
                    continue;
                }
                let on = a.reg == NONE;
                let off = base + a.off as i32;
                match a.by {
                    By::Bytes | By::Hfa(..) | By::Wide if on => {
                        self.copy(Self::SP, home.in_frame(), up, off, a.lay.size)
                    }
                    By::Bytes | By::Hfa(..) => a.parts(
                        |r| Self::arg(r as usize),
                        |r, o, z, k| {
                            if r >= V {
                                self.cmem(true, k, r, Self::SP, home.in_frame() + o);
                            } else {
                                self.put(r, Self::SP, home.in_frame() + o, z);
                            }
                        },
                    ),
                    By::Wide => self.wide(true, a.lay.size.trailing_zeros() as u8, a.vreg, Self::SP, home.in_frame()),
                    By::Ref => {
                        let r = if on {
                            self.mem(false, KPTR, Self::A, up, off);
                            Self::A
                        } else {
                            Self::arg(a.reg as usize)
                        };
                        self.copy(Self::SP, home.in_frame(), r, 0, a.lay.size);
                    }
                    _ => {
                        let k = a.lay.kind;
                        let r = if on {
                            let r = match home.get() {
                                Lives::Register(r) => r,
                                _ => Self::A,
                            };
                            self.mem(false, k, r, up, off);
                            r
                        } else {
                            if fl {
                                V + a.vreg
                            } else {
                                let r = Self::arg(a.reg as usize);
                                self.small(r, k);
                                r
                            }
                        };
                        self.to_home(l as usize, k, r);
                    }
                }
            }
        }
    }
    /// Returns an aggregate from a C fn: it is at `ins.a`, and `ins.b` the address that the caller gave, if it did.
    #[inline(never)]
    pub fn c_give(&mut self, g: &G, b: &Ir, ins: Inst, t: Ty) {
        let (s, z) = (
            if b.win {
                classify_win(g, &[], t)
            } else {
                classify(g, &[], t)
            },
            g.layout(t).size,
        );
        let (n, o) = self.base(b, ins.a, Self::A);
        match s.ret.by {
            By::Ref => {
                let d = self.reg(b, ins.b, Self::B);
                self.copy(d, 0, n, o, z);
                if g.target.arch == Arch::X64 {
                    let d = self.lreg(ri(ins.b), Self::R0);
                    self.mov(Self::R0, d);
                }
            }
            By::Bytes | By::Hfa(..) => {
                // The base may be the first result register: that one last.
                let mut l = vec![];
                s.ret
                    .parts(|r| [Self::R0, Self::R1][r as usize], |r, at, _, k| l.push((r, at, k)));
                for &(r, at, k) in l.iter().rev() {
                    if r >= V {
                        self.cmem(false, k, r, n, o + at);
                    } else {
                        self.piece(k, r, n, o + at);
                    }
                }
            }
            By::Wide => self.wide(false, z.trailing_zeros() as u8, 0, n, o),
            _ => {}
        }
    }
    /// Windows wants rdi, rsi and xmm6 to xmm15 as they were: they are above all else in the frame. System V lets them
    /// change.
    #[cold]
    pub fn win_regs(&mut self, store: bool) {
        let at = (self.frame - WIN_ROOM) as i32;
        for i in 0..10 {
            self.wide(store, 4, 6 + i, Self::SP, at + 16 * i as i32);
        }
        for i in 0..2 {
            self.mem(store, KPTR, Self::arg(i), Self::SP, at + 160 + 8 * i as i32);
        }
    }
}
/// The bytes that `Cg::win_regs` needs.
pub const WIN_ROOM: u32 = 176;

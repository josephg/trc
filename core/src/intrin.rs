//! Intrinsics: fns of core with `#[rustc_intrinsic]` whose calls become instructions. Where the type is known and a
//! scalar they are made here, of the operations of the IR and of `UN`, `ROR` and `BITS`; for others (128 bits,
//! parameters of the fn around) the body that core gives them is called.
use super::*;
use crate::{ir::un, target::Arch};

/// What `UN` makes of a constant `v` of kind `k`; also for `ceval`.
pub fn fold_un(w: u32, v: i64, k: u8) -> i64 {
    if k & FL != 0 {
        let f = |x: f64| match w {
            un::SQRT => x.sqrt(),
            un::FLOOR => x.floor(),
            un::CEIL => x.ceil(),
            un::TRUNC => x.trunc(),
            un::RINT => x.round_ties_even(),
            _ => x.round(),
        };
        // For these double rounding does no harm.
        return if w == un::ABS {
            v & !(1 << ((8 << (k & 3)) - 1))
        } else if k == KF32 {
            (f(f32::from_bits(v as u32) as f64) as f32).to_bits() as i64
        } else {
            f(f64::from_bits(v as u64)).to_bits() as i64
        };
    }
    let (x, y) = (v as u32, v as u64);
    if k & 3 == 3 {
        match w {
            un::CTPOP => y.count_ones() as i64,
            un::CLZ => y.leading_zeros() as i64,
            un::CTZ => y.trailing_zeros() as i64,
            un::BSWAP => y.swap_bytes() as i64,
            _ => y.reverse_bits() as i64,
        }
    } else {
        (match w {
            un::CTPOP => x.count_ones(),
            un::CLZ => x.leading_zeros(),
            un::CTZ => x.trailing_zeros(),
            un::BSWAP => x.swap_bytes(),
            _ => x.reverse_bits(),
        }) as i64
    }
}
/// `v` rotated right by `n`, both of kind `k` (32 or 64 bits).
pub fn fold_ror(v: i64, n: i64, k: u8) -> i64 {
    if k & 3 == 3 {
        (v as u64).rotate_right(n as u32 & 63) as i64
    } else {
        (v as u32).rotate_right(n as u32 & 31) as i64
    }
}

/// Orderings as rustc numbers them.
const RELAXED: u32 = 0;
const ACQUIRE: u32 = 2;
const SEQ_CST: u32 = 4;

impl Fx<'_> {
    /// `const_eval_select(args, a, b)`: a call of `b`, or of `a` in a constant (`CHOICE`), without the two calls and
    /// the tuple between. `None`: the long way.
    fn choice(&mut self, ret: Ty, base: usize, gv: u32) -> Option<E> {
        let g = self.g;
        let [a, f, h] = [0, 1, 2].map(|i| self.sh(self.ltl[(gv + i) as usize]));
        if self.dead || Ty::any_local([a, f, h]) || g.hasp(a) || g.hasc(a) || self.nd(a) {
            return None;
        }
        let (Tk::FnDef(f, fa), Tk::FnDef(h, ha)) = (g.kind(f), g.kind(h)) else {
            return None;
        };
        let parts = match g.kind(a) {
            Tk::Tuple(parts) => g.list(parts),
            _ if g.is_unit(a) => &[],
            _ => return None,
        };
        let plain = |f: FnId| {
            let f = &g.fns[f];
            !f.cabi && !f.vari && !f.unsaf && f.home.is_own() && f.intr == 0 && f.opaques.is_none()
        };
        if mods(a) != 0 || !plain(f) || !plain(h) {
            return None;
        }
        // The tuple is in memory, and so are the fn items, which have no size.
        let some = !g.is_unit(a);
        if self.args.len() != base + 2 + some as usize || self.args[base..].iter().any(|x| x.1 < ARGT) {
            return None;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let p = self.args[base].0;
        self.args.truncate(base);
        if some {
            for (i, &t) in (0..).zip(parts) {
                let e = E::new(t, L(p, g.field_off(a, i) as u32));
                match self.cls(t) {
                    Cls::Unit => {}
                    Cls::Agg => {
                        let q = self.addr(p, g.field_off(a, i) as u32);
                        self.push_mem(q, t);
                    }
                    _ => {
                        let e = self.rv(e);
                        self.push_arg(e);
                    }
                }
            }
        }
        let c = self.b.gcalls.len() as u32;
        for (f, a) in [(h, ha), (f, fa)] {
            let l = g.tuple_of(a);
            self.room
                .b
                .gcalls
                .push((f.into(), self.room.b.gargs.len() as u32, l.len() as u32));
            self.b.gargs.extend(l);
        }
        let e = self.emit_call(GENF | c, ret, base, ND, CHOICE);
        if g.loud && g.fns[h].track {
            let i = self.last_call;
            self.tell_at(i, pn::CALL);
        }
        Some(e)
    }
    /// `panic::Location` of the expression that is being compiled.
    /// `None`: call its body.
    #[cold]
    #[inline(never)]
    pub(super) fn intrinsic(&mut self, fun: &Func, ret: Ty, base: usize, gv: u32) -> Option<E> {
        match fun.intr {
            // In a fn that tells the place of its caller its body finds out.
            intr::CALLER if !self.g.loud || !self.b.track => {
                let q = self.g.callpos(self.st);
                let o = crate::places::caller(self.g, q);
                return Some(E::new(ret, S(mk(OBJ, o))));
            }
            // 1: no panic, the end at once.
            intr::HALT | intr::NOWHERE => {
                let why = if fun.intr == intr::NOWHERE {
                    Trap::Never
                } else {
                    Trap::Stop
                };
                self.raw(op::TRAP, why.into(), t::UNIT, 0, 1);
                (self.dead, self.div) = (true, true);
                return Some(Self::never());
            }
            intr::CALLER | intr::LOCATE | intr::PANICF => return None,
            // `fn<T>(b: Box<MaybeUninit<T>>, x: T)` as `fn<B, T>(b: B, x: T)`: core does not know a box.
            intr::TWIN => {
                let v = self.ltl[gv as usize];
                let gv = self.ltl.len() as u32;
                self.ltl.extend([ret, v]);
                return Some(self.call_end(fun.code.same().expect("a twin is connected"), base, ND, gv, Ty::NONE));
            }
            intr::CONSTS => {
                let r = self.raw(op::SIZEOF, Mode::NONE, t::U8, fun.intr as u32, 0);
                return Some(E::new(ret, S(r)));
            }
            intr::LANES | intr::VARIANTS | intr::AVX | intr::UNFIT => {
                let ty = self.sh(self.ltl[gv as usize]);
                let r = self.raw(op::SIZEOF, Mode::NONE, ty, fun.intr as u32, 0);
                return Some(E::new(ret, S(r)));
            }
            intr::NUMBER => {
                let ty = self.sh(self.ltl[gv as usize]);
                let (p, t0) = self.args[base];
                self.hz(p, t0);
                self.args.truncate(base);
                let r = self.e1(op::DISC, ty, p, 0);
                return Some(E::new(ret, S(r)));
            }
            intr::HIDE => {
                let (p, t0) = self.args[base];
                self.hz(p, t0);
                self.args.truncate(base);
                self.raw(op::HIDE, Mode::NONE, t::UNIT, p, 0);
                self.last_side = self.pos();
                return Some(Self::unit());
            }
            intr::CHOOSE => return self.choice(ret, base, gv),
            // Two scalars that are one fat pointer.
            intr::PAIR | intr::META => {
                let (meta, &[(p, t0), (n, t1)]) = (fun.intr == intr::META, &self.args[base..]) else {
                    return None;
                };
                if self.dead || t0 >= ARGT || t1 >= ARGT || self.cls(ret) != (if meta { Cls::Scalar } else { Cls::Fat })
                {
                    return None;
                }
                self.args.truncate(base);
                self.hz(p, t0);
                self.hz(n, t1);
                return Some(E::new(ret, if meta { S(n) } else { F(p, n) }));
            }
            intr::WORD..=intr::WORDEQ => return self.word(fun, ret, base, gv),
            _ => {}
        }
        if fun.intr >= intr::OLOAD && fun.intr != intr::OTHER {
            self.ord_lint(fun.intr);
            return None;
        }
        if fun.intr > intr::TRANSMUTE
            && Some(fun.module) == self.g.intrm.peek()
            && !self.g.in_lib(self.module)
            && self.module >= self.g.root.peek()
            && !matches!(self.g.name(fun.name), "copy" | "copy_nonoverlapping" | "write_bytes")
            && !self.g.feature("core_intrinsics")
            && self.g.wrote(fun.name)
            && self.g.mine(self.g.written(self.p))
            && !self.g.owned.load(std::sync::atomic::Ordering::Relaxed)
        {
            self.err(format!("use of unstable library feature `core_intrinsics`: `{}`", self.g.name(fun.name)));
        }
        if fun.intr == intr::OTHER
            && fun.params.len() == 4
            && self.g.name(fun.name) == "carrying_mul_add"
            && self.sh(self.ltl[gv as usize]) == t::U128
        {
            return self.wide_mul(base);
        }
        if fun.intr == intr::OTHER {
            if !crate::inside() && !self.g.in_lib(self.module) {
                self.note_simd(fun, gv);
            }
            return None;
        }
        // What the program is made with, also in the library. Assertions for debugging are always on. The own code of a
        // real crate is without these checks, as that of rustc's std is, but what a program calls of its generic fns
        // has them if it wants to: see `pre::LAX`.
        if fun.intr == intr::UB && (crate::inside() || self.g.in_lib(self.module) && self.g.asking()) {
            self.b.lib |= crate::pre::ASKS;
            let r = self.raw(op::SIZEOF, Mode::NONE, t::U8, intr::UB as u32, 0);
            return Some(E::new(ret, S(r)));
        }
        // In a constant they are there also without the option. Programs of a project share the body and may differ in
        // it.
        if fun.intr == intr::OFLOW
            && !self.cmode
            && (self.g.opt.has(crate::opt::WRAP) || crate::project::on() || self.g.mixes_overflow())
        {
            self.b.lib |= crate::pre::DEPENDS;
            let r = self.raw(op::SIZEOF, Mode::NONE, t::U8, intr::OFLOW as u32, 0);
            return Some(E::new(ret, S(r)));
        }
        if matches!(fun.intr, intr::OFLOW | intr::UB) {
            self.b.lib |= crate::pre::DEPENDS;
            let v = self.imm(if fun.intr == intr::UB {
                self.g.ub
            } else {
                self.cmode || !self.g.opt.has(crate::opt::WRAP)
            } as i64);
            return Some(E::new(ret, S(v)));
        }
        if (intr::WADD..=intr::READ).contains(&fun.intr) {
            return self.simple(fun, ret, base, gv);
        }
        // A program can declare one wrongly.
        let (tys, args) = match fun.intr {
            intr::TYPE_NAME => (1, 0),
            intr::DISCR => (1, 1),
            0..=intr::NEEDS_DROP => (1, 0),
            intr::DROP | intr::SIZE_VAL | intr::ALIGN_VAL => (1, 1),
            intr::TRANSMUTE => (2, 1),
            intr::ADD..=intr::ROR => (1, 2),
            intr::FENCE | intr::CFENCE => (1, 0),
            intr::ACAS | intr::ACASW => (3, 3),
            intr::ALOAD => (3, 1),
            intr::ASTORE => (3, 2),
            intr::AXCHG.. => (2, 2),
            _ => (1, 1),
        };
        if fun.np < tys || fun.params.len() != args {
            return None;
        }
        let ty = self.sh(self.ltl[gv as usize]);
        if matches!(fun.intr, intr::SIZE | intr::ALIGN)
            && (self.unsized_(ty) || !self.g.in_core(self.module) && self.may_open(ty) && !self.env_asks_size(ty))
        {
            self.no_size(ty, self.p - 1);
        }
        if fun.intr == intr::TRANSMUTE && !self.g.in_core(self.module) {
            self.room
                .trans
                .push((self.room.ltl[gv as usize], self.room.ltl[gv as usize + 1], self.room.p - 1));
        }
        let v = match fun.intr {
            intr::DROP => {
                let ((p, t0), m) = (self.args[base], self.args.get(base + 1).copied());
                self.args.truncate(base);
                if t0 >= ARGT && t0 != NONE {
                    if self.dr {
                        let F(p, m) = self.unpack(E::new(Ty::of_bits(t0 & !ARGT), L(p, 0))).v() else {
                            unreachable!()
                        };
                        self.drop_with(ty, p, m);
                    }
                    return Some(Self::unit());
                }
                self.hz(p, t0);
                if let Some((m, t1)) = m {
                    self.hz(m, t1);
                    if self.dr {
                        self.drop_with(ty, p, m);
                    }
                    return Some(Self::unit());
                }
                if self.dr && self.nd(ty) {
                    self.b.ncalls += 1;
                    self.b.ndrops += 1;
                    self.u(p);
                    let r = self.raw(op::DROP, Mode::NONE, ty, p, NONE);
                    self.last_call = r;
                    self.last_side = self.pos();
                }
                return Some(Self::unit());
            }
            intr::SIZE_VAL | intr::ALIGN_VAL => {
                if self.lacking(ty) && !self.unsized_(ty) {
                    self.no_size(ty, self.p.saturating_sub(1));
                }
                let (a, n) = (self.args[base], self.args.get(base + 1).copied());
                self.args.truncate(base);
                if self.dead {
                    return Some(E::new(ret, self.poison(ret)));
                }
                // By instance: so much per element, or of a fixed size.
                if a.1 >= ARGT && a.1 != NONE {
                    let F(_, m) = self.unpack(E::new(Ty::of_bits(a.1 & !ARGT), L(a.0, 0))).v() else {
                        unreachable!()
                    };
                    if fun.intr != intr::SIZE_VAL {
                        let v = self.align_with(ty, m);
                        return Some(E::new(ret, S(v)));
                    }
                    let v = self.size_with(ty, m);
                    return Some(E::new(ret, S(v)));
                }
                // The second reading uses the pointer: closures must capture it.
                if self.incl && a.1 < ARGT && self.may_open(ty) {
                    let z = self.imm(0);
                    self.e2(op::GE, t::USIZE, a.0, z);
                }
                self.hz(a.0, a.1);
                if self.g.bigs.load(std::sync::atomic::Ordering::Relaxed) && self.conc(ty) && !self.g.hasj(ty) {
                    let at = self.p - 1;
                    crate::glob::moved(0, || at, || self.g.layout(ty));
                }
                let what = if fun.intr == intr::SIZE_VAL {
                    intr::SIZE
                } else {
                    intr::ALIGN
                } as u32;
                let el = if mods(ty) != 0 {
                    Ty::NONE
                } else {
                    match self.lk(ty) {
                        Lt::Slice(e) => self.sh(e),
                        Lt::Link(t::STR) => t::U8,
                        _ => Ty::NONE,
                    }
                };
                let size = self.raw(op::SIZEOF, Mode::NONE, if el != Ty::NONE { el } else { ty }, what, 0);
                match n {
                    Some((n, t1)) if what == intr::SIZE as u32 => {
                        self.hz(n, t1);
                        // Its pointer is fat, but what it is may only be known later.
                        if el != Ty::NONE {
                            self.e2(op::WMUL, t::USIZE, n, size)
                        } else {
                            self.size_with(ty, n)
                        }
                    }
                    Some((n, t1)) if el == Ty::NONE => {
                        self.hz(n, t1);
                        self.align_with(ty, n)
                    }
                    _ => size,
                }
            }
            // What it is may not be known yet.
            intr::TYPE_NAME => {
                let p = self.raw(op::FNADDR, Mode::NONE, t::USIZE, 2, ty.bits());
                let n = self.raw(op::SIZEOF, Mode::NONE, ty, intr::NAME as u32, 0);
                return Some(E::new(ret, F(p, n)));
            }
            intr::DISCR => {
                let (p, t0) = self.args[base];
                self.args.truncate(base);
                if self.dead {
                    return Some(E::new(ret, self.poison(ret)));
                }
                self.hz(p, t0);
                if let Some(w) = self.wide_disc(ty) {
                    let d = self.memlocal(w);
                    self.copy(w, d.p, 0, p, 0);
                    return Some(E::new(w, M(d.p, 0)));
                }
                // 16 bytes are the enum's first. That is known in an instance.
                if !self.conc(ty) {
                    let d = self.memlocal(ret);
                    let size = self.raw(op::SIZEOF, Mode::NONE, ret, intr::SIZE as u32, 0);
                    let (n, few, end) = (self.imm(16), self.label(), self.label());
                    let c = self.bin(op::EQ, t::USIZE, size, n);
                    self.br(false, c, few);
                    self.copy(ret, d.p, 0, p, 0);
                    self.jmp(end);
                    self.bind(few);
                    let r = self.e1(op::DISC, ty, p, 0);
                    let r = if self.g.pw == 4 {
                        self.e1(op::CAST, ret, r, t::I64.bits())
                    } else {
                        r
                    };
                    self.store(ret, d.p, 0, r);
                    self.bind(end);
                    // Of `Option<T>` it is a number already, and of the `7.0` in `&7.0` it turns out to be one later.
                    return Some(self.pre0::<false>(E::new(ret, L(d.p, 0))));
                }
                let r = self.e1(op::DISC, ty, p, 0);
                // That has 64 bits, which only matters where registers are typed.
                if self.g.pw == 4 {
                    self.e1(op::CAST, ret, r, t::I64.bits())
                } else {
                    r
                }
            }
            what if what <= intr::NEEDS_DROP => {
                if what != intr::NEEDS_DROP && self.conc(ty) {
                    let n = self.g.about(what as u32, ty);
                    self.imm(n)
                } else {
                    self.raw(op::SIZEOF, Mode::NONE, ty, what as u32, 0)
                }
            }
            intr::FENCE | intr::CFENCE => {
                // We do not reorder anything. x86-64 only moves loads before earlier stores.
                let o = self.order(gv);
                let arch = self.g.target.arch;
                if fun.intr == intr::FENCE && (arch == Arch::Arm64 || arch == Arch::X64 && o == SEQ_CST) {
                    self.raw(op::FENCE, Mode::NONE, t::UNIT, (o == ACQUIRE) as u32, 0);
                    self.last_side = self.pos();
                }
                return Some(Self::unit());
            }
            what if what >= intr::ALOAD => {
                return self.atomic(fun, ty, base, gv + fun.np as u32 - 1 - (what <= intr::ASTORE) as u32)
            }
            what => {
                let mut to = ret;
                if what == intr::TRANSMUTE {
                    to = self.sh(self.ltl[gv as usize + 1]);
                    if !self.conc(to)
                        || self.cls(to) != Cls::Scalar
                        || !self.conc(ty)
                        || self.cls(ty) != Cls::Scalar
                        || self.g.layout(to).size != self.g.layout(ty).size
                    {
                        return self.transmute(ty, to, base);
                    }
                }
                if !self.conc(ty) || self.cls(ty) != Cls::Scalar || self.g.layout(ty).kind == 0 {
                    return None;
                }
                if self.due() != 0 {
                    self.take_args(base);
                }
                let mut a = [NOREF; 2];
                for i in base..self.args.len() {
                    let (r, t0) = self.args[i];
                    if t0 < ARGT {
                        self.hz(r, t0);
                    }
                    a[i - base] = r;
                }
                self.args.truncate(base);
                match what {
                    intr::TRANSMUTE => {
                        let e = E::new(to, S(self.retype(a[0], ty, to)));
                        return Some(if self.incl && mods(ty) != 0 {
                            self.raw_value(e)
                        } else {
                            e
                        });
                    }
                    intr::ADD | intr::SUB | intr::MUL => return Some(self.overflowing(what, ty, a[0], a[1])),
                    intr::ROL | intr::ROR => self.rotate(ty, a[0], a[1], what == intr::ROL),
                    _ if is_float(ty) => self.funary(what - intr::CTPOP, ty, a[0]),
                    _ => self.unary_bits(what - intr::CTPOP, ty, a[0]),
                }
            }
        };
        Some(E::new(ret, S(v)))
    }
    /// `transmute` by way of memory: the argument is read as the other type. The real core does nothing more often, and
    /// mostly in fns that others call for one access.
    fn transmute(&mut self, ty: Ty, to: Ty, base: usize) -> Option<E> {
        if self.dead
            || Ty::any_local([ty, to])
            || self.args.len() == base
            || self.args.len() > base + 2
            || matches!(self.cls(to), Cls::Unit)
        {
            return None;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let (a, b) = (self.args[base], self.args.get(base + 1).copied());
        self.args.truncate(base);
        if a.1 < ARGT {
            self.hz(a.0, a.1);
        }
        if let Some(b) = b {
            self.hz(b.0, b.1);
        }
        let p = if a.1 >= ARGT {
            a.0
        } else {
            let d = self.memlocal(ty);
            match b {
                None => self.store(ty, d.p, 0, a.0),
                Some(b) => {
                    self.store(t::USIZE, d.p, 0, a.0);
                    self.store(t::USIZE, d.p, self.g.pw, b.0);
                }
            }
            d.p
        };
        let e = self.pre0::<false>(E::new(to, L(p, 0)));
        Some(if let M(..) = e.v() {
            let d = self.memlocal(to);
            self.put(d, e);
            E::new(to, M(d.p, 0))
        } else {
            e
        })
    }
    /// The pointer in a `NonNull<T>`, if that is one word.
    pub(super) fn word_of(&self, t: Ty) -> Option<Ty> {
        let t = self.sh(t);
        if mods(t) != 0 {
            return None;
        }
        let Lt::App(a, l) = self.lk(t) else { return None };
        if !self.g.is_lang(a, La::NON_NULL) {
            return None;
        }
        let x = self.sh(self.telem(l, 0));
        let ptr = self.ptr_to(x, CPTR);
        (!self.is_var(x) && self.cls(ptr) == Cls::Scalar).then_some(ptr)
    }
    /// Fns of `NonNull<T>` and `Unique<T>` for a `T` with a size: they would be calls that put a word into memory and
    /// take it out again, and a step of a slice's iterator has ten. Where the type is not known yet, or has no size,
    /// they are called.
    fn word(&mut self, fun: &Func, ret: Ty, base: usize, gv: u32) -> Option<E> {
        let what = fun.intr;
        if fun.np == 0 || fun.self_ty == Ty::NONE || self.args.len() != base + if what >= intr::WORDADD { 2 } else { 1 }
        {
            return None;
        }
        let t = self.sh(self.ltl[gv as usize]);
        if self.is_var(t) {
            return None;
        }
        let ptr = self.ptr_to(t, CPTR);
        let ret = self.sh(ret);
        if self.cls(ptr) != Cls::Scalar || what <= intr::WORDAT && !matches!(self.cls(ret), Cls::Scalar | Cls::Agg) {
            return None;
        }
        if self.dead {
            return None;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let (a, b) = (self.args[base], self.args[self.args.len() - 1]);
        for (r, t0) in [a, b] {
            if t0 < ARGT {
                self.hz(r, t0);
            }
        }
        self.args.truncate(base);
        // The struct itself lies in memory; a pointer or a reference is a value.
        let v = if a.1 >= ARGT || what == intr::WORDAT || what == intr::WORDEQ {
            self.load(ptr, a.0, 0)
        } else {
            a.0
        };
        let v = match what {
            intr::WORDEQ => {
                let w = self.load(ptr, b.0, 0);
                return Some(E::new(ret, S(self.bin(op::EQ, ptr, v, w))));
            }
            intr::WORDADD => self.e2(op::ELEM, t, v, b.0),
            _ => v,
        };
        if self.cls(ret) == Cls::Scalar {
            return Some(E::new(ret, S(v)));
        }
        let d = self.memlocal(ret);
        self.store(ptr, d.p, 0, v);
        Some(E::new(ret, M(d.p, 0)))
    }
    /// Arithmetic that wraps, also where rustc says it may not, that of pointers, and reading a value.
    fn simple(&mut self, fun: &Func, ret: Ty, base: usize, gv: u32) -> Option<E> {
        let what = fun.intr;
        if fun.np != 1 + (what == intr::OFFSET) as u16 || fun.params.len() != 1 + (what != intr::READ) as u32 {
            return None;
        }
        let ty = self.sh(self.ltl[gv as usize]);
        let args = [self.args[base], self.args[(base + 1).min(self.args.len() - 1)]];
        let num = what <= intr::UMUL;
        if num && !(self.conc(ty) && mods(ty) == 0 && is_int(ty)) {
            return None;
        }
        let inner = match what {
            intr::OFFSET => {
                let (kd, i) = self.der(ty);
                let n = self.sh(self.ltl[gv as usize + 1]);
                if kd <= MUTREF || self.cls(ty) != Cls::Scalar || !matches!(n, t::USIZE | t::ISIZE) {
                    return None;
                }
                self.sh(i)
            }
            _ => ty,
        };
        if self.is_var(inner) {
            return None;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        for (r, t0) in args {
            if t0 < ARGT {
                self.hz(r, t0);
            }
        }
        self.args.truncate(base);
        let (a, b) = (args[0].0, args[1].0);
        if num {
            let o = [op::WADD, op::WSUB, op::WMUL][(what - intr::WADD) as usize % 3];
            if is_wide(ty) {
                let (x, y) = (self.wread(E::new(ty, L(a, 0))), self.wread(E::new(ty, L(b, 0))));
                return Some(self.warith(o, x, y));
            }
            return Some(E::new(ty, S(self.bin(o, ty, a, b))));
        }
        if what == intr::OFFSET && (self.cmode || self.cread) {
            self.u(a);
            self.u(b);
            self.raw(op::NOP, Note::Within.into(), inner, a, b);
        }
        if what != intr::READ {
            return Some(E::new(ret, S(self.e2(op::ELEM, inner, a, b))));
        }
        let e = self.pre0::<false>(E::new(inner, L(a, 0)));
        Some(if let M(..) = e.v() {
            let d = self.memlocal(inner);
            self.put(d, e);
            E::new(inner, M(d.p, 0))
        } else {
            e
        })
    }
    /// The lint `invalid_atomic_ordering`: a call that has just been read, with an ordering written out that makes it
    /// panic. Can be allowed; where is not looked at.
    fn ord_lint(&self, what: u8) {
        let g = self.g;
        // The start of its arguments.
        let (mut q, mut d) = (self.p - 1, 0);
        loop {
            match g.tok(q) & 63 {
                k::RP | k::RB | k::RC | k::NTC => d += 1,
                k::LP | k::LB | k::LC | k::NTO => {
                    d -= 1;
                    if d == 0 {
                        break;
                    }
                }
                _ => {}
            }
            q -= 1;
        }
        let end = self.p - 1;
        q += 1;
        if what != intr::OFENCE {
            let mut s = q - 2;
            if g.tok(s) == k::GT {
                return;
            }
            if g.tok(s) & 63 == k::IDENT {
                s -= 1;
            }
            if g.tok(s) != k::DOT {
                return;
            }
        }
        for _ in 0..match what {
            intr::OLOAD | intr::OFENCE => 0,
            intr::OSTORE | intr::OUPDATE => 1,
            _ => 3,
        } {
            while q < end && g.tok(q) != k::COMMA {
                q += if opens(g.tok(q)) { (g.tok(q) >> 6) + 1 } else { 1 };
            }
            q += 1;
        }
        // A path, whose last name is that of a variant; of what enum is clear from the type.
        while q + 2 < end && g.tok(q + 1) == k::PATH {
            q += 2;
        }
        if q >= end || g.tok(q) & 63 != k::IDENT || q + 1 != end && g.tok(q + 1) != k::COMMA {
            return;
        }
        let bad: &[&str] = match what {
            intr::OSTORE => &["Acquire", "AcqRel"],
            intr::OFENCE => &["Relaxed"],
            _ => &["Release", "AcqRel"],
        };
        if !bad.contains(&g.name(g.tok(q) >> 6)) {
            return;
        }
        denied::found(
            g,
            q,
            crate::lint::l::invalid_atomic_ordering,
            match what {
                intr::OLOAD => "atomic loads cannot have `Release` or `AcqRel` ordering",
                intr::OSTORE => "atomic stores cannot have `Acquire` or `AcqRel` ordering",
                intr::OFENCE => "memory fences cannot have `Relaxed` ordering",
                _ => {
                    "the ordering of a failed `compare_exchange` or `fetch_update` may not be `Release` or `AcqRel`, \
                since it does not write"
                }
            },
        );
    }
    /// The ordering that type argument `gv` stands for, a `core::intrinsics::AtomicOrdering`; the strongest if it is
    /// not known here.
    fn order(&self, gv: u32) -> u32 {
        let t = self.sh(self.ltl[gv as usize]);
        match if !t.is_local() && mods(t) == 0 {
            self.g.tys[t]
        } else {
            Tk::Prim
        } {
            Tk::Val(_, o, _) if o < SEQ_CST => o,
            _ => SEQ_CST,
        }
    }
    #[cold]
    fn not_atomic(&self, name: u32, ty: Ty) -> ! {
        let (_, start) = self.called();
        let msg = format!(
            "invalid monomorphization of `{}` intrinsic: expected basic integer or pointer type, found `{}`",
            self.g.name(name),
            self.tn(ty)
        );
        CompileError::new(start, msg).with_code(511).raise()
    }
    /// wasm has no threads: there core says what they do, as also where a loop is needed.
    fn atomic(&mut self, fun: &Func, ty: Ty, base: usize, ord: u32) -> Option<E> {
        let what = fun.intr;
        if !self.of_lib()
            && (ty == t::BOOL
                || ty == t::CHAR
                || mods(ty) != 0 && self.is_fat(ty)
                || mods(ty) == 0
                    && !ty.is_local()
                    && !self.is_param(ty)
                    && matches!(
                        self.g.itself(ty),
                        Some(
                            Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) | Tk::Array(..) | Tk::Tuple(..) | Tk::Closure(..)
                        )
                    ))
        {
            self.not_atomic(fun.name, ty);
        }
        let arch = self.g.target.arch;
        if !self.g.in_core(self.module)
            && self.conc(ty)
            && !(is_int(ty) || mods(ty) != 0 && matches!(self.g.deref(ty).0, CPTR | MPTR))
        {
            self.not_atomic(fun.name, ty);
        }
        if arch == Arch::Wasm32
            || arch == Arch::X64 && (intr::AAND..=intr::AUMIN).contains(&what)
            || !self.conc(ty)
            || self.cls(ty) != Cls::Scalar
        {
            return None;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let mut a = [NOREF; 3];
        for i in base..self.args.len() {
            let (r, t0) = self.args[i];
            if t0 < ARGT {
                self.hz(r, t0);
            }
            a[i - base] = r;
        }
        self.args.truncate(base);
        let v = match what {
            // Never a `LOAD`: a loop that waits for another thread has to look each time.
            intr::ALOAD => self.e1(op::ALOAD, ty, a[0], (arch == Arch::X64 || self.order(ord) == RELAXED) as u32),
            intr::ASTORE => {
                let o = self.order(ord);
                if o == RELAXED || arch == Arch::X64 && o != SEQ_CST {
                    self.store(ty, a[0], 0, a[1]);
                } else {
                    self.e2(op::ASTORE, ty, a[0], a[1]);
                    self.last_side = self.pos();
                }
                return Some(Self::unit());
            }
            intr::ACAS | intr::ACASW => {
                let x = self.b.extra.len() as u32;
                self.b.extra.extend([a[1], a[2]]);
                for r in a {
                    self.u(r);
                }
                let r = self.raw(op::ACAS, Mode::NONE, ty, a[0], x);
                self.last_side = self.pos();
                let c = self.bin(op::EQ, ty, r, a[1]);
                return Some(self.with_flag(ty, r, c));
            }
            _ => {
                const KINDS: [Op; 7] = [op::AXCHG, op::AADD, op::AAND, op::AOR, op::AXOR, op::AMAX, op::AMIN];
                let w = if what >= intr::AUMAX { what - 2 } else { what };
                self.e2(KINDS[(w - intr::AXCHG) as usize], ty, a[0], a[1])
            }
        };
        self.last_side = self.pos();
        Some(E::new(ty, S(v)))
    }
    /// The same bits as a value of another type.
    pub(super) fn retype(&mut self, a: Ref, from: Ty, to: Ty) -> Ref {
        let (f, t) = (self.kind(from), self.kind(to));
        if (f ^ t) & FL != 0 {
            return match self.b.cval(a) {
                Some(v) => self.imm(if t == KF32 { v as u32 as i64 } else { wrap(v, t) }),
                _ => self.e1(op::BITS, to, a, 0),
            };
        }
        if f == t {
            return a;
        }
        match self.b.cval(a) {
            Some(v) => self.imm(wrap(v, t)),
            _ => self.e1(op::CAST, to, a, from.bits()),
        }
    }
    pub(super) fn k1(&mut self, o: Op, ty: Ty, a: Ref, v: i64) -> Ref {
        let v = self.imm(v);
        self.bin(o, ty, a, v)
    }
    fn recast(&mut self, a: Ref, from: Ty, to: Ty) -> Ref {
        if self.kind(from) == self.kind(to) {
            return a;
        }
        match self.b.cval(a) {
            Some(v) => {
                let k = self.kind(to);
                self.imm(wrap(v, k))
            }
            _ => self.e1(op::CAST, to, a, from.bits()),
        }
    }
    fn un(&mut self, w: u32, ty: Ty, a: Ref) -> Ref {
        if let Some(v) = self.b.cval(a) {
            let k = self.kind(ty);
            return self.imm(fold_un(w, v, k));
        }
        self.e1(op::UN, ty, a, w)
    }
    /// Counts and reversals of bits. Of 8 and 16 bits: made of those of 32.
    fn unary_bits(&mut self, w: u8, ty: Ty, a: Ref) -> Ref {
        let bits = 8 * self.g.layout(ty).size as i64;
        let u = if bits == 64 { t::U64 } else { t::U32 };
        // Unsigned first, so that there is nothing above.
        let own = match bits {
            8 => t::U8,
            16 => t::U16,
            _ => u,
        };
        let a = self.recast(a, ty, own);
        let a = self.recast(a, own, u);
        let w = w as u32;
        let r = match w {
            un::CTZ if bits < 32 => {
                let a = self.k1(op::OR, u, a, 1 << bits);
                self.un(w, u, a)
            }
            un::BSWAP if bits == 8 => a,
            un::BSWAP if self.g.target.arch == Arch::Wasm32 && self.b.cval(a).is_none() => self.swapped(u, a, 8),
            un::BITREV if self.g.target.arch != Arch::Arm64 && self.b.cval(a).is_none() => {
                if self.g.target.arch == Arch::Wasm32 {
                    self.swapped(u, a, 1)
                } else {
                    let a = self.un(un::BSWAP, u, a);
                    self.swap_groups(u, a, 1, 4)
                }
            }
            _ => self.un(w, u, a),
        };
        match w {
            un::CLZ if bits < 32 => self.k1(op::WSUB, u, r, 32 - bits),
            un::BSWAP | un::BITREV => {
                let r = if bits < 32 && (w == un::BITREV || bits != 8) {
                    self.k1(op::SHR, u, r, 32 - bits)
                } else {
                    r
                };
                let r = self.recast(r, u, own);
                self.recast(r, own, ty)
            }
            _ => self.recast(r, u, t::U32),
        }
    }
    /// Swaps neighbouring groups of `from`, 2 `from`, .. below `to` bits.
    fn swap_groups(&mut self, u: Ty, mut a: Ref, from: u32, to: u32) -> Ref {
        let k = self.kind(u);
        let mut n = from;
        while n <= to {
            let m = wrap((u64::MAX / (1u64 << (2 * n - 1) << 1).wrapping_sub(1) * ((1 << n) - 1)) as i64, k);
            let h = self.k1(op::SHR, u, a, n as i64);
            let h = self.k1(op::AND, u, h, m);
            let l = self.k1(op::AND, u, a, m);
            let l = self.k1(op::SHL, u, l, n as i64);
            a = self.bin(op::OR, u, h, l);
            n *= 2;
        }
        a
    }
    /// All groups of `n` bits in the opposite order.
    fn swapped(&mut self, u: Ty, a: Ref, n: u32) -> Ref {
        let half = if u == t::U64 { 32 } else { 16 };
        let a = self.swap_groups(u, a, n, half / 2);
        let n = self.imm(half as i64);
        self.ror(u, a, n)
    }
    pub(super) fn ror(&mut self, u: Ty, a: Ref, n: Ref) -> Ref {
        if let Some(c) = self.b.cval(n) {
            let k = self.kind(u);
            if let Some(v) = self.b.cval(a) {
                return self.imm(fold_ror(v, c, k));
            }
            let c = c & if k & 3 == 3 { 63 } else { 31 };
            if c == 0 {
                return a;
            }
            let n = self.imm(c);
            return self.e2(op::ROR, u, a, n);
        }
        self.e2(op::ROR, u, a, n)
    }
    /// The amount is a `u32`; only its low bits count.
    fn rotate(&mut self, ty: Ty, a: Ref, n: Ref, left: bool) -> Ref {
        let bits = 8 * self.g.layout(ty).size as i64;
        let u = if bits == 64 { t::U64 } else { t::U32 };
        let own = match bits {
            8 => t::U8,
            16 => t::U16,
            _ => u,
        };
        let mut a = self.recast(a, ty, own);
        a = self.recast(a, own, u);
        let n = if left {
            let z = self.imm(0);
            self.bin(op::WSUB, t::U32, z, n)
        } else {
            n
        };
        let n = self.recast(n, t::U32, u);
        // Repeated until it fills 32 bits.
        if bits < 32 {
            a = self.k1(op::WMUL, u, a, if bits == 8 { 0x0101_0101 } else { 0x1_0001 });
        }
        let r = self.ror(u, a, n);
        let r = self.recast(r, u, own);
        self.recast(r, own, ty)
    }
    pub(super) fn funary(&mut self, w: u8, ty: Ty, a: Ref) -> Ref {
        let w = w as u32;
        if ty == t::F16 {
            return self.half_un(w, a);
        }
        // `sqrt` and `abs` everywhere; SSE2 does not round, wasm not away from zero.
        let rt = match (self.g.target.arch, w) {
            (_, un::SQRT | un::ABS) | (Arch::Arm64, _) => NONE,
            (Arch::Wasm32, w) if w != un::ROUND => NONE,
            (_, un::FLOOR) => crate::routines::FLOOR,
            (_, un::CEIL) => crate::routines::CEIL,
            (_, un::TRUNC) => crate::routines::TRUNC,
            (_, un::RINT) => crate::routines::RINT,
            _ => crate::routines::ROUND,
        };
        if rt == NONE {
            return self.un(w, ty, a);
        }
        let x = if ty == t::F64 {
            a
        } else {
            self.e1(op::CAST, t::F64, a, ty.bits())
        };
        let r = self.rt(rt, &[E::new(t::F64, S(x))], t::F64);
        let r = self.s(r);
        if ty == t::F64 {
            r
        } else {
            self.e1(op::CAST, ty, r, t::F64.bits())
        }
    }
    /// `(T, bool)`: the wrapped result, and whether it is wrong.
    fn overflowing(&mut self, what: u8, ty: Ty, a: Ref, b: Ref) -> E {
        let (k, sg) = (self.kind(ty), is_signed(ty));
        let (r, c);
        if what == intr::ADD {
            r = self.bin(op::WADD, ty, a, b);
            c = if sg {
                let x = self.bin(op::XOR, ty, a, r);
                let y = self.bin(op::XOR, ty, b, r);
                let x = self.bin(op::AND, ty, x, y);
                self.k1(op::LT, ty, x, 0)
            } else {
                self.bin(op::LT, ty, r, a)
            };
        } else if what == intr::SUB {
            r = self.bin(op::WSUB, ty, a, b);
            c = if sg {
                let x = self.bin(op::XOR, ty, a, b);
                let y = self.bin(op::XOR, ty, a, r);
                let x = self.bin(op::AND, ty, x, y);
                self.k1(op::LT, ty, x, 0)
            } else {
                self.bin(op::LT, ty, a, b)
            };
        } else if k & 3 != 3 {
            // Exact in 64 bits.
            let w = if sg { t::I64 } else { t::U64 };
            let (x, y) = (self.recast(a, ty, w), self.recast(b, ty, w));
            let p = self.bin(op::WMUL, w, x, y);
            r = self.recast(p, w, ty);
            let q = self.recast(r, ty, w);
            c = self.bin(op::NE, w, p, q);
        } else {
            r = self.bin(op::WMUL, ty, a, b);
            let mut h = self.umulh(a, b);
            if sg {
                // Of negative numbers the other one counts too often.
                for (x, y) in [(a, b), (b, a)] {
                    let s = self.k1(op::SHR, t::I64, x, 63);
                    let s = self.bin(op::AND, wide::W, s, y);
                    h = self.bin(op::WSUB, wide::W, h, s);
                }
                let s = self.k1(op::SHR, t::I64, r, 63);
                c = self.bin(op::NE, wide::W, h, s);
            } else {
                c = self.k1(op::NE, wide::W, h, 0);
            }
        }
        self.with_flag(ty, r, c)
    }
    fn with_flag(&mut self, ty: Ty, r: Ref, c: Ref) -> E {
        let ret = self.intern_tuple(&[ty, t::BOOL]);
        let d = self.memlocal(ret);
        self.store(ty, d.p, self.g.field_off(ret, 0) as u32, r);
        self.store(t::BOOL, d.p, self.g.field_off(ret, 1) as u32, c);
        E::new(ret, M(d.p, 0))
    }
}

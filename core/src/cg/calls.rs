//! Parameters and calls.
use super::*;

/// How a call finds the code that it calls.
#[derive(Clone, Copy)]
enum Way {
    Code(CodeRef),
    /// A fn pointer, or one that is so many loads away.
    Pointer {
        pointer: Ref,
        loads: u32,
    },
    /// A method of a `dyn`: its slot in the vtable, whose address is in this word, as in `Cg::fl`.
    Method {
        vtable: (Ref, i32, u8),
        slot: u32,
    },
    /// The same, with the vtable in the struct that the first argument points to.
    Object {
        slot: u32,
    },
}

impl Way {
    /// What is still to be read when the arguments are in their places.
    fn pointer(self) -> Ref {
        match self {
            Way::Pointer { pointer, .. } | Way::Method { vtable: (pointer, ..), .. } => pointer,
            Way::Code(_) | Way::Object { .. } => NOREF,
        }
    }
}

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// Incoming register `r` of a parameter whose class was unknown in the generic body: spill to its local.
    pub fn param_mem(&mut self, g: &G, b: &Ir, p: u32, r: u32) {
        let l = (p & 0x3fff_ffff) as usize;
        if self.home[l].is_nowhere() {
            return;
        }
        let at = self.home[l].in_frame();
        match p >> 30 {
            PM_LO => {
                let t = g.inner(res(g, b.ltres, b.locals[l].ty));
                let k = if g.is_fat(t) { KPTR } else { g.layout(t).kind };
                self.mem(true, k, r, Self::SP, at);
            }
            PM_HI => self.mem(true, KPTR, r, Self::SP, at + 8),
            _ => {
                let n = g.layout(res(g, b.ltres, b.locals[l].ty)).size;
                if r == Self::B {
                    self.mov(Self::A, Self::B);
                    self.copy(Self::SP, at, Self::A, 0, n);
                } else {
                    self.copy(Self::SP, at, r, 0, n);
                }
            }
        }
    }
    pub fn params(&mut self, g: &G, b: &Ir) {
        if b.sret != NOREF {
            self.to_home(ri(b.sret), KPTR, Self::SRET);
        }
        // Register parameters first: homes never alias another incoming argument register.
        for (i, &p) in b.params.iter().enumerate().take(Self::NARG) {
            let r = Self::arg(i);
            if p >> 30 != 0 {
                self.param_mem(g, b, p, r);
                continue;
            }
            self.to_home(p as usize, self.kinds[p as usize], r);
        }
        for (i, &p) in b.params.iter().enumerate().skip(Self::NARG) {
            let (up, off) = self.stack_param(i);
            if p >> 30 != 0 {
                self.mem(false, KPTR, Self::B, up, off);
                self.param_mem(g, b, p, Self::B);
                continue;
            }
            match self.home[p as usize].get() {
                Lives::Nowhere => {}
                Lives::Register(r) => self.mem(false, KPTR, r, up, off),
                Lives::Frame(at) => {
                    self.mem(false, KPTR, Self::A, up, off);
                    self.mem(true, self.kinds[p as usize], Self::A, Self::SP, at);
                }
            }
        }
    }
    /// The instructions of a call with `SIMDC` use registers of arguments as they like: its operands at `x` go
    /// elsewhere.
    #[cold]
    pub(super) fn clear_extra(&mut self, b: &Ir, x: usize) {
        for j in 1..2 + (b.extra[x] & NARGS) as usize {
            let r = b.extra[x + j];
            if r == NOREF || rk(r) != TMP {
                continue;
            }
            let l = self.loc[ri(r)];
            if !l.own || !matches!(l.k, Lk::Reg | Lk::Addr) || 1 << l.r & self.extra & Self::EXTRA == 0 {
                continue;
            }
            let d = self.take(self.temps(), ri(r) as u32);
            self.mov(d, l.r as u32);
            self.release(l.r as u32);
            self.loc[ri(r)].r = d as u8;
        }
    }
    pub fn call(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let x = ins.b as usize;
        let is_generic = ins.a & GENF != 0;
        if is_generic {
            let f = b.gcalls[(ins.a & !GENF) as usize].0;
            if routine_of(f).is_some_and(|r| self.short_routine(b, i, r)) {
                return;
            }
        }
        let mut n = (b.extra[x] & NARGS) as usize;
        let mut sret = b.extra[x + 1];
        let typed = ins.op() == op::CALLG;
        let (mut code, mut pointer, mut vtable, mut more, mut c) = (None, None, None, 0, None);
        if typed {
            self.flatten_typed(g, b, x);
            if is_generic && is_value_call(b.gcalls[(ins.a & !GENF) as usize].0) {
                let (of_value, (word, loads), of_first) = self.call_val(g, b, ins.a);
                // It may be a method of a `dyn`, too.
                code = Some(of_value).filter(|code| *code != CodeRef::NONE);
                pointer = Some(Way::Pointer { pointer: word, loads }).filter(|_| word != NOREF);
                more = of_first;
            } else if b.extra[x] & CCALL != 0 {
                vtable = self.c_callee(g, b, ins.a);
            }
            if let Some(s) = self.csig.take() {
                c = Some(self.c_args(g, b, &s, &mut sret));
            } else {
                // The second words of fat pointers.
                for j in 1..self.fl.len() {
                    if self.fl[j].1 != 0 {
                        self.read_again(self.fl[j].0);
                    }
                }
            }
        }
        let way = pointer.filter(|_| code.is_none()).unwrap_or_else(|| {
            let target = match code {
                Some(code) => code,
                None if is_generic => self.gcallee(g, b, ins.a),
                None => g.called(FnId::at(ins.a)),
            };
            if !target.is_virtual() && vtable.is_none() {
                return Way::Code(target);
            }
            if !typed {
                self.flatten(b, x);
            }
            let slot = target.slot_number();
            if vtable.is_none() && target.in_struct() {
                return Way::Object { slot };
            }
            // The receiver arrives as an address. The other word of it says where the vtable is.
            Way::Method { vtable: vtable.unwrap_or_else(|| self.fl.remove(1)), slot }
        });
        let flat = typed || matches!(way, Way::Method { .. } | Way::Object { .. });
        if flat {
            n = self.fl.len();
        }
        self.place(b, if flat { NONE } else { x as u32 + 2 }, n, way.pointer(), sret);
        for _ in 0..more {
            self.mem(false, KPTR, Self::arg(0), Self::arg(0), 0);
        }
        let target = self.find_callee(b, way);
        if sret != NOREF {
            let (n, off) = self.base(b, sret, Self::SRET);
            self.addi(Self::SRET, n, off as i64);
        }
        if c.is_some() {
            for (d, s) in std::mem::take(&mut self.then) {
                self.mov(d, s);
            }
        }
        // System V wants to know, in `al`.
        if let Some(n) = self.vregs.take() {
            if g.target.arch == crate::target::Arch::X64 {
                self.movi(Self::R0, n as i64);
            }
        }
        let was = if g.lines && is_generic {
            let n = self.code.n as u32;
            self.lines.shim(g, b, n, ins.a)
        } else {
            None
        };
        match target {
            None => self.call_reg(Self::B),
            Some(target) => self.call_to(g, target),
        }
        if was.is_some() {
            let n = self.code.n as u32;
            self.lines.back(n, was);
        }
        if self.nat < b.at.len() {
            self.called(g, b, i as u32, target.unwrap_or(CodeRef::NONE));
        }
        self.free |= Self::ARGS;
        match c {
            Some(Some(r)) => self.c_result(r),
            _ => self.take_result(g, b, i, sret, c.is_some(), target.is_some()),
        }
    }

    /// The arguments of the call at `x` of `Ir::extra`, one word each, for `place`.
    fn flatten(&mut self, b: &Ir, x: usize) {
        let n = (b.extra[x] & NARGS) as usize;
        self.fl.clear();
        self.fl.extend(b.extra[x + 2..x + 2 + n].iter().map(|a| (*a, 0, 0)));
    }

    /// The same where their types are only known now: a fat pointer is two words, and a small value goes in a register.
    fn flatten_typed(&mut self, g: &G, b: &Ir, x: usize) {
        let n = (b.extra[x] & NARGS) as usize;
        self.fl.clear();
        for j in 0..n {
            let (a, t) = (b.extra[x + 2 + j], b.extra[x + 2 + n + j]);
            if t == NONE {
                self.fl.push((a, 0, 0));
                continue;
            }
            let t = g.inner(res(g, b.ltres, Ty::of_bits(t)));
            if mods(t) != 0 && g.is_fat(t) {
                self.fl.push((a, 0, KPTR));
                self.fl.push((a, 8, KPTR));
            } else {
                let k = g.layout(t).kind;
                if k != 0 || !g.is_unit(t) {
                    self.fl.push((a, 0, k));
                }
            }
        }
    }

    /// Finds the signature of a C fn, for `csig`. If it is a method of a `dyn`, gives where its vtable is.
    fn c_callee(&mut self, g: &G, b: &Ir, callee: u32) -> Option<(Ref, i32, u8)> {
        let mut s = crate::cabi::callee(g, b, callee);
        let t = if callee & GENF != 0 {
            self.gcallee(g, b, callee)
        } else {
            CodeRef::NONE
        };
        let vtable = t.is_virtual().then(|| {
            // The method that is called has a thin pointer there, or a struct of one, which is the same.
            s.0[0] = t::USIZE;
            let a = self.fl[0].0;
            let vtable = if !t.in_struct() {
                self.fl.remove(1)
            } else {
                self.fl[0].2 = KPTR;
                (a, 8, KPTR)
            };
            if vtable.0 == a {
                self.read_again(a);
            }
            vtable
        });
        self.csig = Some(s);
        vtable
    }

    /// The code to call, or `None` if its address is in `B` now. A fn pointer is found last, so that it needs no
    /// register of its own while the arguments are placed.
    fn find_callee(&mut self, b: &Ir, way: Way) -> Option<CodeRef> {
        match way {
            Way::Code(target) => return Some(target),
            Way::Method { vtable: (word, at, kind), slot } => {
                let r = if kind == 0 {
                    self.reg(b, word, Self::B)
                } else {
                    let (n, off) = self.base(b, word, Self::B);
                    self.mem(false, KPTR, Self::B, n, off + at);
                    Self::B
                };
                self.mem(false, KPTR, Self::B, r, (slot * 8) as i32);
            }
            Way::Object { slot } => {
                self.mem(false, KPTR, Self::B, Self::arg(0), 8);
                self.mem(false, KPTR, Self::B, Self::B, (slot * 8) as i32);
            }
            Way::Pointer { pointer, loads: 0 } => {
                let r = self.reg(b, pointer, Self::B);
                self.mov(Self::B, r);
            }
            Way::Pointer { pointer, loads } => {
                let (n, off) = self.base(b, pointer, Self::B);
                self.mem(false, KPTR, Self::B, n, off);
                for _ in 1..loads {
                    self.mem(false, KPTR, Self::B, Self::B, 0);
                }
            }
        }
        None
    }

    /// Puts the result of call `i` where it belongs. `is_c`: of a fn with C's convention; `known`: which code that was.
    fn take_result(&mut self, g: &G, b: &Ir, i: usize, sret: Ref, is_c: bool, known: bool) {
        let ins = b.insts[i];
        let rt = if ins.op() == op::CALLG {
            g.inner(res(g, b.ltres, ins.ty))
        } else {
            t::UNIT
        };
        // Else its class was unknown to the body, which expects it in memory.
        let expected = b.extra[ins.b as usize] & GRET == 0;
        let fl = is_c && rt != t::NEVER && g.layout(rt).kind & FL != 0; // it is in the first vector register
        if fl && expected {
            if ins.crosses() {
                self.ffin(b, i, 32);
            } else if ins.uses != 0 {
                let d = self.fdst(b, i);
                self.mov(d, 32);
            }
            return;
        }
        if is_c && !known && !fl {
            let k = if rt == t::NEVER { 0 } else { g.layout(rt).kind };
            if k != 0 {
                self.small(Self::R0, k);
            }
        }
        if expected {
            if ins.uses != 0 || (i + 1 < b.insts.len() && b.insts[i + 1].op() == op::RET2) {
                self.result(b, i);
            }
            return;
        }
        // It is in memory already if a C fn got the address.
        if sret == NOREF {
            return;
        }
        let fat = mods(rt) != 0 && g.is_fat(rt);
        let k = if fat { KPTR } else { g.layout(rt).kind };
        // In memory, where the call has put it. That may be any address: only of a local there is a `home`.
        if k == 0 {
            return;
        }
        let at = self.home[ri(sret)].in_frame();
        self.mem(true, k, if fl { 32 } else { Self::R0 }, Self::SP, at);
        if fat {
            self.mem(true, KPTR, Self::R1, Self::SP, at + 8);
        }
    }

    /// Call of a value: replaces the first of the flattened arguments. Returns the code to call or a fn pointer with
    /// the number of loads to get at it, and how many more loads the first argument needs.
    #[inline(never)]
    pub fn call_val(&mut self, g: &G, b: &Ir, c: u32) -> (CodeRef, (Ref, u32), u32) {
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
                    self.fl[0].2 = KPTR;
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
                        g.called(f)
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
    /// What call target `c` of a body, one with `GENF`, stands for.
    pub fn gcallee(&mut self, g: &G, b: &Ir, c: u32) -> CodeRef {
        let (f, s, n) = b.gcalls[(c & !GENF) as usize];
        let t = if n == TUPLE {
            res(g, b.ltres, Ty::of_bits(s))
        } else {
            g.intern_tuple(&b.gargs[s as usize..(s + n) as usize])
        };
        self.callee(g, f, t)
    }
    /// What a call of generic fn `f` applied to the tuple `t` refers to.
    pub fn callee(&mut self, g: &G, f: CallableBits, t: Ty) -> CodeRef {
        let c = (f.bits().wrapping_mul(0x9E37_79B1) ^ t.bits().wrapping_mul(0x85EB_CA77)) as usize >> 13 & 1023;
        let e = self.icache[c];
        if e.2 != CodeRef::NONE && (e.0, e.1) == (f, t.bits()) {
            return e.2;
        }
        let r = match f.get() {
            Callable::Closure(_) => g.instance_code(f, t, self.depth + 1),
            Callable::Fn(h) if !g.fns[h].is_generic() => g.called(h),
            Callable::Fn(h) if g.fns[h].vari && g.own_args(h, t) != t => return self.callee(g, f, g.own_args(h, t)),
            Callable::Fn(h) if g.fns[h].of_trait().is_none() => g.instance_code(f, t, self.depth + 1),
            Callable::Fn(h) if g.fn_virt(h.into(), t) => CodeRef::slot(g.slot_of(h, t)),
            Callable::Fn(h) => g.resolve(h.into(), t, self.depth + 1),
        };
        self.icache[c] = (f, t.bits(), r);
        r
    }
}

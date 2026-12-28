//! Registers of temporaries, and operands in them.
use super::*;

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    pub fn alloc(&mut self, id: u32) -> u32 {
        let mut ts = self.temps();
        if self.free & ts == 0 {
            let x = self.free & self.extra;
            if x != 0 {
                ts = if x & !Self::LAST != 0 { x & !Self::LAST } else { x };
            }
        }
        self.take(ts, id)
    }
    /// One of the registers `ts` for temporary `id`.
    #[inline]
    pub fn take(&mut self, ts: u64, id: u32) -> u32 {
        if self.free & ts != 0 {
            let r = (self.free & ts).trailing_zeros();
            self.free &= !(1 << r);
            self.owner[r as usize] = id;
            return r;
        }
        // Evict the oldest temporary.
        let mut best = (u32::MAX, 0);
        let mut m = ts;
        while m != 0 {
            let r = m.trailing_zeros() as usize;
            m &= m - 1;
            if self.owner[r] != u32::MAX && self.owner[r] < best.0 {
                best = (self.owner[r], r as u32);
            }
        }
        let (t, r) = best;
        let l = self.loc[t as usize];
        if l.k == Lk::Addr {
            self.addi(r, l.r as u32, l.off as i64);
        }
        let s = self.slot();
        self.mem(true, KPTR, r, Self::SP, s);
        // The instruction being made may have asked for this register and the offset already.
        if l.k == Lk::Addr && l.off != 0 {
            self.addi(r, l.r as u32, -(l.off as i64));
        }
        self.stats.spills += 1;
        self.loc[t as usize] = Loc { k: Lk::Slot, own: false, r: 0, off: s };
        self.owner[r as usize] = id;
        r
    }
    pub fn slot(&mut self) -> i32 {
        let n = self.slots_free.pop().unwrap_or_else(|| {
            self.nspill += 1;
            self.nspill - 1
        });
        if n >= self.spill_cap {
            self.overflow = true;
        }
        (self.spill_base + n * 8) as i32
    }
    #[inline]
    pub fn release(&mut self, r: u32) {
        if 1 << r & (self.temps() | Self::FTEMPS | Self::ARGS | self.extra) != 0 {
            self.free |= 1 << r;
        }
    }
    /// Consumes one use of temporary `t`.
    #[inline]
    pub fn done(&mut self, t: usize) {
        let u = &mut self.uses[t];
        if *u == 255 {
            return;
        }
        if *u == 0 {
            used_up(t);
        }
        *u -= 1;
        if *u == 0 {
            let l = self.loc[t];
            match l.k {
                Lk::Reg | Lk::Addr => {
                    if l.own {
                        self.release(l.r as u32)
                    }
                }
                Lk::Slot => self.slots_free.push((l.off as u32 - self.spill_base) / 8),
                _ => {}
            }
            self.loc[t].k = Lk::Dead;
        }
    }
    /// Operand `r` is read once more than the instructions say: they name an address once, from which several words are
    /// loaded.
    pub fn read_again(&mut self, r: Ref) {
        if rk(r) == TMP && self.uses[ri(r)] != 255 {
            self.uses[ri(r)] += 1;
        }
    }
    /// Register holding operand `r`; memory operands and constants go to scratch `s`.
    pub fn reg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        match rk(r) {
            TMP => {
                let t = ri(r);
                if b.insts[t].crosses() {
                    let l = cross(b, t);
                    return self.lreg(l, s);
                }
                let l = self.loc[t];
                let out = match l.k {
                    Lk::Reg => l.r as u32,
                    Lk::Slot => {
                        self.mem(false, KPTR, s, Self::SP, l.off);
                        s
                    }
                    Lk::Addr => {
                        self.addi(s, l.r as u32, l.off as i64);
                        s
                    }
                    Lk::Dead => {
                        if Self::HAS_ZR {
                            Self::ZR
                        } else {
                            s
                        }
                    }
                };
                self.done(t);
                out
            }
            LOC => self.lreg(ri(r), s),
            IMM | BIG => {
                let v = b.cval(r).unwrap();
                if v == 0 && Self::HAS_ZR {
                    Self::ZR
                } else {
                    self.movi(s, v);
                    s
                }
            }
            ADDR => {
                let o = self.home[ri(r)].in_frame();
                self.addi(s, Self::SP, o as i64);
                s
            }
            _ => {
                self.objaddr(s, ri(r) as u32);
                s
            }
        }
    }
    /// The same as `reg` for an operand that has to be in a vector register, or must not.
    pub fn freg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        let n = self.reg(b, r, s);
        if n < 32 {
            self.mov(s, n);
            s
        } else {
            n
        }
    }
    pub fn ireg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        let n = self.reg(b, r, s);
        if n >= 32 {
            self.mov(s, n);
            s
        } else {
            n
        }
    }
    /// `dst` and `fin` for a float.
    pub fn fdst(&mut self, b: &Ir, i: usize) -> u32 {
        let home = b.insts[i].goes();
        if b.insts[i].crosses() {
            return match self.home[cross(b, i)].get() {
                Lives::Register(r) if r >= 32 => r,
                _ => Self::FA,
            };
        }
        if let Goes::Near(l) = home {
            if let Lives::Register(r @ 32..) = self.home[l as usize].get() {
                self.loc[i] = Loc { k: Lk::Reg, own: false, r: r as u8, off: 0 };
                return r;
            }
        }
        let r = self.take(Self::FTEMPS, i as u32);
        self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
        r
    }
    pub fn ffin(&mut self, b: &Ir, i: usize, r: u32) {
        if b.insts[i].crosses() {
            self.to_home(cross(b, i), KPTR, r);
        }
    }
    #[inline]
    pub fn lreg(&mut self, l: usize, s: u32) -> u32 {
        match self.home[l].get() {
            Lives::Register(r) => r,
            Lives::Nowhere if Self::HAS_ZR => Self::ZR,
            Lives::Nowhere => s,
            Lives::Frame(at) => {
                self.mem(false, self.kinds[l], s, Self::SP, at);
                s
            }
        }
    }
    /// Puts what is in register `r` where local `l` lives; `kind` is that of a store.
    #[inline]
    pub fn to_home(&mut self, l: usize, kind: u8, r: u32) {
        match self.home[l].get() {
            Lives::Frame(at) => self.mem(true, kind, r, Self::SP, at),
            Lives::Register(h) => self.mov(h, r),
            Lives::Nowhere => {}
        }
    }
    /// Base register and offset for a pointer operand, consuming it.
    pub fn base(&mut self, b: &Ir, r: Ref, s: u32) -> (u32, i32) {
        match rk(r) {
            ADDR => (Self::SP, self.home[ri(r)].in_frame()),
            TMP if !b.insts[ri(r)].crosses() && self.loc[ri(r)].k == Lk::Addr => {
                let l = self.loc[ri(r)];
                self.done(ri(r));
                (l.r as u32, l.off)
            }
            _ => {
                let x = self.reg(b, r, s);
                (
                    if Self::HAS_ZR && x == Self::ZR {
                        self.movi(s, 0);
                        s
                    } else {
                        x
                    },
                    0,
                )
            }
        }
    }
    /// Element address `i`, of elements of size `sz`: if the next instruction reads or writes there, that computes it.
    /// `same`: only by its own size and without an offset.
    pub fn scaled(&mut self, g: &G, b: &Ir, i: usize, sz: u32, same: bool) -> bool {
        let ins = b.insts[i];
        if ins.uses != 1 || ins.crosses() || !matches!(sz, 1 | 2 | 4 | 8) {
            return false;
        }
        let Some(&n) = b.insts.get(i + 1) else { return false };
        if n.a != mk(TMP, i as u32) || !self.modes {
            return false;
        }
        let off = match n.op() {
            op::LOAD if n.uses != 0 => n.b,
            // The value has to be there already.
            op::STORE
                if match rk(n.b) {
                    TMP if !b.insts[ri(n.b)].crosses() => ri(n.b) != i && self.loc[ri(n.b)].k == Lk::Reg,
                    TMP => self.home[cross(b, ri(n.b))].is_register(),
                    LOC => self.home[ri(n.b)].is_register(),
                    IMM => Self::HAS_ZR && b.cval(n.b) == Some(0) || !Self::HAS_ZR,
                    _ => false,
                } =>
            {
                n.offset()
            }
            _ => return false,
        };
        let small = |s: &Self, r: Ref| match rk(r) {
            LOC => s.home[ri(r)].is_register(),
            TMP if !b.insts[ri(r)].crosses() => s.loc[ri(r)].k != Lk::Slot,
            TMP => s.home[cross(b, ri(r))].is_register(),
            ADDR => true,
            _ => false,
        };
        if !small(self, ins.a)
            || !small(self, ins.b)
            || rk(ins.b) == ADDR
            || rk(ins.b) == TMP && !b.insts[ri(ins.b)].crosses() && self.loc[ri(ins.b)].k != Lk::Reg
        {
            return false;
        }
        if same
            && (g.layout(res(g, b.ltres, n.ty)).size != sz
                || off != 0
                || match rk(ins.a) {
                    ADDR => true,
                    TMP if !b.insts[ri(ins.a)].crosses() => {
                        let l = self.loc[ri(ins.a)];
                        l.k == Lk::Addr && l.off != 0
                    }
                    _ => false,
                })
        {
            return false;
        }
        let x = self.reg(b, ins.b, Self::B);
        let (r, off) = self.base(b, ins.a, Self::A);
        self.ix = Some((x, sz.trailing_zeros()));
        self.loc[i] = Loc { k: Lk::Addr, own: false, r: r as u8, off };
        true
    }
    /// Picks the register for the result of instruction `i`.
    #[inline]
    pub fn dst(&mut self, b: &Ir, i: usize) -> u32 {
        let home = b.insts[i].goes();
        if b.insts[i].crosses() {
            let Lives::Register(r) = self.home[cross(b, i)].get() else {
                return Self::A;
            };
            self.clob(i, r);
            return r;
        }
        if let Goes::Near(l) = home {
            if let Lives::Register(r) = self.home[l as usize].get() {
                self.clob(i, r);
                self.loc[i] = Loc { k: Lk::Reg, own: false, r: r as u8, off: 0 };
                return r;
            }
        } else if let Goes::Arg(n) = home {
            let r = Self::arg(n as usize);
            if self.free & 1 << r != 0 {
                self.free &= !(1 << r);
                self.owner[r as usize] = i as u32;
                self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
                return r;
            }
        }
        let r = self.alloc(i as u32);
        self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
        r
    }
    /// Completes a result: stores values whose home is in the frame.
    #[inline]
    pub fn fin(&mut self, b: &Ir, i: usize, r: u32) {
        if b.insts[i].crosses() {
            if let Lives::Frame(at) = self.home[cross(b, i)].get() {
                self.mem(true, KPTR, r, Self::SP, at);
            }
        }
    }
    /// The instruction's operands are not needed after all.
    pub fn drop_ops(&mut self, b: &Ir, i: usize) {
        let ins = b.insts[i];
        self.drop1(b, ins.a);
        if ins.op().reads_b() {
            self.drop1(b, ins.b);
        }
    }
    pub fn drop1(&mut self, b: &Ir, r: Ref) {
        if rk(r) == TMP && !b.insts[ri(r)].crosses() && self.uses[ri(r)] > 0 {
            self.done(ri(r));
        }
    }
    #[inline]
    pub fn clob(&mut self, i: usize, h: u32) {
        if self.lazy >> h & 1 != 0 {
            self.unlazy(i, h);
        }
    }
    /// Local register `h` is about to change: compute addresses that still refer to it. Into the frame, since a
    /// register that is free may hold an operand that the instruction being made has yet to read.
    #[cold]
    pub fn unlazy(&mut self, upto: usize, h: u32) {
        let mut waiting = std::mem::take(&mut self.live_lazy);
        // In the order of the instructions, as they came.
        for t in waiting.iter().map(|t| *t as usize).filter(|t| *t < upto) {
            let l = self.loc[t];
            if l.k == Lk::Addr && !l.own && l.r as u32 == h {
                let s = self.slot();
                self.addi(h, h, l.off as i64);
                self.mem(true, KPTR, h, Self::SP, s);
                self.addi(h, h, -(l.off as i64));
                self.loc[t] = Loc { k: Lk::Slot, own: false, r: 0, off: s };
            }
        }
        // Those that refer to other registers still wait.
        waiting.retain(|&t| self.loc[t as usize].k == Lk::Addr);
        self.live_lazy = waiting;
        self.lazy &= !(1 << h);
    }

    /// Result `i` = pointer `x` + `off`, kept lazy when possible.
    pub fn address(&mut self, b: &Ir, i: usize, x: Ref, off: i32) {
        let ins = b.insts[i];
        let owned = rk(x) == TMP
            && !b.insts[ri(x)].crosses()
            && self.uses[ri(x)] == 1
            && matches!(self.loc[ri(x)].k, Lk::Reg | Lk::Addr)
            && {
                let l = self.loc[ri(x)];
                l.own && self.temps() >> l.r & 1 != 0
            };
        let (n, o) = self.base(b, x, Self::A);
        if matches!(ins.goes(), Goes::Open | Goes::Branch | Goes::Arg(_)) {
            if n == Self::SP {
                self.loc[i] = Loc { k: Lk::Addr, own: false, r: Self::SP as u8, off: o + off };
                return;
            }
            if owned {
                self.free &= !(1 << n);
                self.owner[n as usize] = i as u32;
                self.loc[i] = Loc { k: Lk::Addr, own: true, r: n as u8, off: o + off };
                return;
            }
            if rk(x) == LOC && n != Self::A {
                self.loc[i] = Loc { k: Lk::Addr, own: false, r: n as u8, off: o + off };
                if self.lazy == 0 {
                    self.live_lazy.clear();
                }
                self.lazy |= 1 << n;
                self.live_lazy.push(i as u32);
                return;
            }
        }
        let d = self.dst(b, i);
        self.addi(d, n, (o + off) as i64);
        self.fin(b, i, d);
    }
    /// Is the vector at `r` what the call just before the one at `i` made, with nothing in between? Then the first
    /// vector register has it.
    pub fn just(&self, g: &G, b: &Ir, i: usize, r: Ref, t: Ty) -> bool {
        let (j, n, l) = self.vlast;
        n == self.code.n
            && l == r
            && r != NOREF
            && rk(r) == ADDR
            && j < i
            && b.insts[j + 1..i].iter().all(|x| x.op() == op::NOP)
            && g.layout(t).size <= 16
            && {
                let c = b.insts[j];
                matches!(c.op(), op::CALL | op::CALLG)
                    && b.extra[c.b as usize + 1] == r
                    && g.layout(crate::cabi::callee(g, b, c.a).1).size == g.layout(t).size
            }
    }
}

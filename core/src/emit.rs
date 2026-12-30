//! The code of a body: locals, loads and stores, branches, and where a value lies. What types these have is decided
//! elsewhere.
use super::*;

impl<'g> Fx<'g> {
    #[inline(never)]
    fn cls_ptr(&self, t: Ty) -> Cls {
        if self.is_open_ptr(t) {
            return Cls::Agg;
        }
        if !t.is_local() && self.g.hasj(t) {
            self.note_open(t);
        }
        Cls::Scalar
    }
    pub(super) fn cls(&self, t: Ty) -> Cls {
        let t = self.sh(t);
        if mods(t) != 0 {
            return if self.is_fat(t) {
                Cls::Fat
            } else if self.gener {
                self.cls_ptr(t)
            } else {
                Cls::Scalar
            };
        }
        if t.is_local() {
            return match self.lt.at(t.local_number() as usize) {
                Lt::IntVar | Lt::FloatVar => Cls::Scalar,
                Lt::Var => {
                    if self.opent.get() == 0 {
                        self.opent.set(self.p);
                    }
                    Cls::Agg
                }
                Lt::FnPtr(_, _) => Cls::Scalar,
                _ => Cls::Agg,
            };
        }
        if t.is_prim() {
            return if t <= t::NEVER {
                Cls::Unit
            } else if is_wide(t) {
                Cls::Agg
            } else {
                Cls::Scalar
            };
        }
        match self.g.tys[t] {
            Tk::Enum(_) if self.g.is_cenum(t) => Cls::Scalar,
            Tk::FnPtr(_, _) => Cls::Scalar,
            _ => Cls::Agg,
        }
    }
    pub(crate) fn kind(&self, t: Ty) -> u8 {
        let t = self.sh(t);
        // A pointer to a fn is one, whatever the fn takes.
        if mods(t) != 0 || !t.is_local() && matches!(self.g.itself(t), Some(Tk::FnPtr(..))) {
            self.g.pk
        } else if t.is_local() || !self.g.plain(t) {
            0
        } else {
            self.g.layout(t).kind
        }
    }

    // ------------------------------------------------------------ IR building
    #[inline]
    pub fn pos(&self) -> u32 {
        self.b.insts.len() as u32
    }
    pub fn imm(&mut self, v: i64) -> Ref {
        if (-(1 << 28)..1 << 28).contains(&v) {
            mk(IMM, v as u32 & 0x1fff_ffff)
        } else {
            self.b.bigs.push(v);
            mk(BIG, self.b.bigs.len() as u32 - 1)
        }
    }
    pub(super) fn newlocal(&mut self, ty: Ty, flags: u8) -> u32 {
        let l = self.b.locals.len() as u32;
        let p = self.pos();
        self.room.b.locals.push(Local {
            ty,
            start: p,
            end: 0,
            weight: 0,
            call_s: self.room.b.ncalls,
            call_e: self.room.b.ncalls,
            last_mod: 0,
            loopid: 0,
            depth: self.room.loopstack.len() as u8,
            flags,
            starts: Starts::UNASKED,
            gap: [0],
        });
        l
    }
    #[inline]
    pub(super) fn use_local(&mut self, l: usize) {
        let p = self.pos();
        let depth = self.loopstack.len();
        let nc = self.b.ncalls;
        let x = &mut self.room.b.locals[l];
        x.end = p;
        x.call_e = nc;
        x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
        if depth > x.depth as usize {
            x.loopid = self.room.loopstack[x.depth as usize];
        }
    }
    /// Registers an operand use at the current position.
    #[inline]
    pub(super) fn u(&mut self, r: Ref) {
        match rk(r) {
            TMP => {
                let i = ri(r) as u32;
                let e = &mut self.b.insts[i as usize];
                e.uses = e.uses.saturating_add(1);
                if e.crosses() {
                    let l = self.cross_local(i);
                    self.use_local(l as usize);
                } else if i < self.block_start || i < self.last_call {
                    self.make_cross(i);
                }
            }
            LOC => self.use_local(ri(r)),
            ADDR => {
                let x = &mut self.b.locals[ri(r)];
                x.flags |= MEM;
                x.end = TO_THE_END;
            }
            _ => {}
        }
    }
    fn cross_local(&self, i: u32) -> u32 {
        let l = self.b.insts[i as usize].crossing_local(i as usize, &self.b.bigcross);
        l.expect("a value that lives in a local")
    }
    /// What is at `p` or behind it has to be found from here if a panic comes up: in the frame or in a register that
    /// calls keep.
    #[cold]
    pub(crate) fn findable(&mut self, p: Ref) -> Option<u32> {
        let l = match rk(p) {
            ADDR => {
                let x = &mut self.b.locals[ri(p)];
                x.flags |= MEM;
                x.end = TO_THE_END;
                return None;
            }
            LOC => ri(p) as u32,
            TMP => {
                let i = ri(p);
                if !self.b.insts[i].crosses() {
                    self.make_cross(i as u32);
                }
                self.b.insts[i].uses = 255;
                self.cross_local(i as u32)
            }
            _ => return None,
        };
        self.stays(l);
        Some(l)
    }
    /// A panic here reads local `l`.
    pub(crate) fn stays(&mut self, l: u32) {
        self.use_local(l as usize);
        self.b.locals[l as usize].call_s = u32::MAX;
    }
    #[cold]
    fn make_cross(&mut self, i: u32) {
        let n = self.b.insts[i as usize];
        let l = self.newlocal(
            if n.ty != Ty::NONE
                && self.g.opt.has(crate::opt::FLOATS)
                && n.op().is_typed()
                // These two are kept as integers.
                && !matches!(n.op(), op::ACONST | op::CALLG)
                && self.is_flo(n.ty)
            {
                n.ty
            } else {
                Ty::NONE
            },
            0,
        );
        let depth = self
            .loopstack
            .iter()
            .take_while(|&&x| self.b.loops[x as usize].start <= i)
            .count();
        let x = &mut self.b.locals[l as usize];
        x.start = i;
        x.call_s = u32::MAX;
        x.depth = depth as u8;
        x.weight = 1 << (3 * depth.min(5));
        self.b.unsorted = true;
        let b = &mut self.room.b;
        b.insts[i as usize].cross(i, l, &mut b.bigcross);
        self.use_local(l as usize);
    }
    #[inline]
    pub(super) fn raw(&mut self, op: Op, x: Mode, ty: Ty, a: u32, b: u32) -> Ref {
        self.b.insts.push(Inst { op: op.into(), uses: 0, x, ty, a, b });
        if self.unw {
            self.may_unwind(op);
        }
        self.pos() - 1
    }
    #[inline]
    pub(super) fn e1(&mut self, op: Op, ty: Ty, a: Ref, b: u32) -> Ref {
        self.u(a);
        self.raw(op, Mode::NONE, ty, a, b)
    }
    pub(super) fn store(&mut self, ty: Ty, p: Ref, off: u32, v: Ref) {
        let (p, off) = if off > Inst::FAR {
            (self.e1(op::PADD, t::UNIT, p, off), 0)
        } else {
            (p, off)
        };
        self.u(p);
        self.u(v);
        self.raw(op::STORE, Mode::at_offset(off), ty, p, v);
        self.last_side = self.pos();
    }
    /// The address of a place. Of what a variable points to at offset 0, it is the variable, which may change before
    /// the address is used.
    pub(super) fn addr(&mut self, p: Ref, off: u32) -> Ref {
        if off == 0 && (rk(p) != LOC || !self.safe) {
            p
        } else {
            self.e1(op::PADD, t::UNIT, p, off)
        }
    }

    // ------------------------------------------------------------ values

    // ------------------------------------------------------------ operators
}

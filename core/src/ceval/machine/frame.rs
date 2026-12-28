//! A body that is running: its registers, and what each instruction does.
use super::{code::Home, memory::Allocated, *};

pub struct Frame<'c> {
    pub code: &'c Code<'c>,
    pub b: Ir<'c>,
    /// Where its locals begin in `Machine::memory`.
    base: usize,
    /// The locals that are in no memory.
    vars: Vec<Value>,
    /// What each instruction has given.
    results: Vec<Value>,
    /// The instruction that is running.
    pub pc: usize,
    /// The second register of the last call.
    pub second: Value,
    /// The result of the body in registers, unless it is where the caller wants it.
    returned: [Value; 2],
    /// Operators of integers do not check for overflow.
    pub wraps: bool,
}
/// How it goes on after an instruction.
pub enum Next {
    /// With the next one.
    On,
    Jump(usize),
    /// The body ends, with what is in `Frame::returned`.
    Return,
}
impl<'c> Frame<'c> {
    /// `t`, if that is a type which was inferred, or depends on parameters.
    #[inline(always)]
    pub fn ty(&self, g: &G, t: Ty) -> Ty {
        if t != Ty::NONE && t.is_local() {
            res(g, self.b.ltres, t)
        } else {
            t
        }
    }
    pub fn ty_of(&self, g: &G, bits: u32) -> Ty {
        self.ty(g, Ty::of_bits(bits))
    }
    /// The running instruction has the value `v`.
    #[inline(always)]
    pub fn give(&mut self, v: Value) -> Next {
        self.results[self.pc] = v;
        Next::On
    }
    /// The address of a local in memory.
    pub fn address(&self, local: usize) -> Value {
        Value::start_of(Target::own(self.base + local))
    }
    /// A drop flag.
    pub fn flag(&self, local: u32) -> bool {
        self.vars[local as usize].bits() != 0
    }
    /// What is noted of the instruction for a panic there.
    pub fn at(&self) -> Option<At> {
        let i = self.b.at.binary_search_by_key(&(self.pc as u32), |a| a.i).ok()?;
        Some(self.b.at[i])
    }
}

impl Machine<'_> {
    /// Runs a body with these registers for arguments; `into`: where its result goes unless it is in registers, which
    /// are returned.
    pub fn exec(&mut self, code: &Code, args: &[Value], into: Value) -> [Value; 2] {
        let mut f = self.enter(code, args, into);
        loop {
            let Some(&(mut i)) = f.b.insts.get(f.pc) else {
                break;
            };
            if self.depth == 0 {
                self.at = f.pc as u32;
            }
            let ty = f.ty(self.g, i.ty);
            if f.wraps && self.g.layout(ty).kind & FL == 0 {
                i.op = i.op().wraps().into();
            }
            match self.run_inst(&mut f, &i, ty) {
                Next::On => f.pc += 1,
                Next::Jump(to) => f.pc = to,
                Next::Return => break,
            }
        }
        self.leave(f.base);
        f.returned
    }
    fn enter<'c>(&mut self, code: &'c Code, args: &[Value], into: Value) -> Frame<'c> {
        let g = self.g;
        let b = code.ir();
        let mut f = Frame {
            code,
            b,
            base: self.memory.len(),
            vars: vec![Value::default(); b.locals.len()],
            results: vec![Value::default(); b.insts.len()],
            pc: 0,
            second: Value::default(),
            returned: [Value::default(); 2],
            wraps: self.wraps(&b),
        };
        for l in b.locals {
            self.memory.push(if l.flags & MEM == 0 {
                Block::default()
            } else {
                let layout = g.layout(f.ty(g, l.ty));
                let size = if l.flags & PAIR != 0 { 2 * g.pw } else { layout.size };
                Block::new(size as usize, layout.align())
            });
        }
        if b.ndrops != 0 {
            for (l, var) in b.locals.iter().zip(&mut f.vars) {
                if l.flags & DFLAG != 0 {
                    *var = Value::number((l.starts == Starts::ON) as i64);
                }
            }
        }
        if b.sret != NOREF {
            self.set(&mut f, ri(b.sret), into);
        }
        self.take_params(&mut f, args);
        f
    }
    /// The body of a constant always has the checks, a fn that it calls those of its crate. What does as the program
    /// does in the library checks here.
    fn wraps(&self, b: &Ir) -> bool {
        use crate::pre::{CHECKED, DEPENDS, NOCHK};
        let is_unchecked = if self.depth == 0 {
            self.start.is_promoted
        } else {
            b.lib & DEPENDS == 0
        };
        b.lib & NOCHK != 0 || self.g.opt.has(crate::opt::WRAP) && b.lib & CHECKED == 0 && is_unchecked
    }
    fn take_params(&mut self, f: &mut Frame, args: &[Value]) {
        let g = self.g;
        let b = f.b;
        let mut args = args.iter().copied();
        for &p in b.params {
            let (l, how) = ((p & 0x3fff_ffff) as usize, p >> 30);
            let ty = f.ty(g, b.locals[l].ty);
            let place = f.address(l);
            let in_memory = b.locals[l].flags & MEM != 0;
            // Here a transparent struct goes by address, as others do: parts of it may be unset.
            let is_whole = how != PM_REG && g.by_addr(ty);
            if is_whole && how == PM_HI && !b.cabi || b.win && g.is_unit(ty) {
                continue;
            }
            let Some(a) = args.next() else { break };
            match how {
                PM_HI if b.cabi && in_memory => {
                    self.store(place, 0, 8, a);
                    self.store(place, 8, 8, Value::default());
                }
                PM_HI if b.cabi => self.set(f, l, a),
                PM_LO if is_whole => self.copy(place, a, ty, 1),
                PM_REG if b.cabi && f.code.homes[l].is_none() && in_memory => self.copy(place, a, ty, 1),
                PM_REG => self.set(f, l, a),
                PM_LO => self.store(place, 0, if g.is_fat(ty) { g.pw } else { g.layout(ty).size }, a),
                PM_HI => self.store(place, g.pw, g.pw, a),
                _ => self.copy(place, a, ty, 1),
            }
        }
    }
    /// The locals from `base` on are gone. What was allocated stays, and keeps its place.
    fn leave(&mut self, base: usize) {
        if base == 0 {
            return;
        }
        let lives = |m: &Block| matches!(m.allocated, Allocated::Yes | Allocated::Global);
        if self.allocations == 0 || !self.memory[base..].iter().any(lives) {
            return self.memory.truncate(base);
        }
        for m in &mut self.memory[base..] {
            if m.allocated == Allocated::No {
                *m = Block::gone();
            }
        }
    }

    #[inline]
    pub fn get(&self, f: &Frame, r: Ref) -> Value {
        match rk(r) {
            TMP => f.results[ri(r)],
            LOC => match f.code.homes[ri(r)] {
                None => f.vars[ri(r)],
                Some(Home { local, off, size, is_signed }) => {
                    self.load(f.address(local as usize), off, size, is_signed)
                }
            },
            ADDR => f.address(ri(r)),
            OBJ => Value::object(ri(r) as u32),
            _ => Value::number(f.b.cval(r).expect("all others are numbers")),
        }
    }
    /// For what needs all of it.
    #[inline]
    pub fn whole(&self, f: &Frame, r: Ref) -> Value {
        let v = self.get(f, r);
        if !v.is_whole() {
            self.not_whole(v);
        }
        v
    }
    /// The number in `r`. Of a pointer that is only how far into its target it leads.
    #[inline]
    pub fn number(&self, f: &Frame, r: Ref) -> i64 {
        self.whole(f, r).bits()
    }
    /// The same for an index or an offset, which has the size of a pointer.
    fn index(&self, f: &Frame, r: Ref) -> i64 {
        let n = self.number(f, r);
        if self.g.pw == 4 {
            n as i32 as i64
        } else {
            n
        }
    }
    pub fn condition(&self, f: &Frame, r: Ref) -> bool {
        let v = self.number(f, r);
        if v & !1 != 0 {
            self.bad(format!("interpreting an invalid 8-bit value as a bool: {v:#04x}"));
        }
        v != 0
    }
    fn set(&mut self, f: &mut Frame, local: usize, v: Value) {
        match f.code.homes[local] {
            None => f.vars[local] = v,
            Some(home) => self.store(f.address(home.local as usize), home.off, home.size, v),
        }
    }

    fn run_inst(&mut self, f: &mut Frame, i: &Inst, ty: Ty) -> Next {
        let g = self.g;
        let kind = |ty: Ty| g.layout(ty).kind;
        let v = match i.op() {
            op::binary!() => {
                let (x, y) = (self.get(f, i.a), self.get(f, i.b));
                self.binary(i.op(), x, y, ty, f.wraps)
            }
            op::NEG | op::WNEG | op::NOT | op::CAST | op::BITS | op::UN | op::ROR | op::UMULH => self.compute(f, i, ty),
            op::FCONST => self.get(f, if kind(ty) == KF32 { i.b } else { i.a }),
            op::SET => {
                let v = self.get(f, i.b);
                self.set(f, i.a as usize, v);
                return Next::On;
            }
            op::LOAD => self.load_scalar(self.get(f, i.a), i.b, ty, kind(ty)),
            op::STORE => {
                let (p, v) = (self.get(f, i.a), self.get(f, i.b));
                self.store(p, i.offset(), 1 << (kind(ty) & 3), v);
                return Next::On;
            }
            op::PADD => self.get(f, i.a).moved(i.b as i64),
            op::FIELD => self.get(f, i.a).moved(g.field_off(ty, i.b) as i64),
            op::ELEM => {
                let p = self.get(f, i.a);
                p.moved(self.index(f, i.b) * g.layout(ty).size as i64)
            }
            op::COPY | op::FILL => {
                self.fill(f, i, ty);
                return Next::On;
            }
            op::CHKIDX | op::CHKLE | op::CHKNE => {
                self.check(f, i);
                return Next::On;
            }
            op::ISVAR => Value::number((self.variant(self.get(f, i.a), ty).bits() == i.b) as i64),
            op::DISC if g.no_enum(ty) => Value::number(0),
            op::DISC => Value::number(g.disc(self.variant(self.get(f, i.a), ty))),
            op::SETVAR => {
                if let Some((off, kind, v, high)) = g.says(ty, VariantId::at(i.b)) {
                    let (p, off) = (self.get(f, i.a), i.offset() + off);
                    self.store(p, off, 1 << (kind & 3), Value::number(v));
                    if let Some(high) = high {
                        self.store(p, off + 8, 8, Value::number(high));
                    }
                }
                return Next::On;
            }
            op::SIZEOF => Value::number(self.about(i.a, ty)),
            op::ACONST | op::ACADDR | op::PICK => self.constant(f, i),
            op::FNADDR => {
                let of = f.ty_of(g, i.b);
                Value::object(if i.a != 0 {
                    g.data_of(i.a, of, 0)
                } else {
                    g.for_data(|| g.fn_obj(g.code_of(of, 0)))
                })
            }
            op::NOP => {
                self.note(f, i, ty);
                return Next::On;
            }
            op::LABEL | op::HIDE | op::INITP | op::MOVEP | op::VARP => return Next::On,
            op::DSET => {
                let one = [i.a];
                let flags = if i.b == 0 {
                    &one
                } else {
                    &f.b.extra[i.a as usize..(i.a + i.b) as usize]
                };
                for &flag in flags {
                    f.vars[flag as usize] = Value::number(i.flag_value() as i64);
                }
                return Next::On;
            }
            op::DROP => {
                self.drop_value(f, i, ty);
                return Next::On;
            }
            op::JMP => return self.jump(f, i.a),
            op::BRT | op::BRF if self.condition(f, i.a) == (i.op() == op::BRT) => return self.jump(f, i.b),
            op::BRT | op::BRF => return Next::On,
            op::RET => {
                let given = |r: Ref| if r != NOREF { self.get(f, r) } else { Value::default() };
                f.returned = [given(i.a), given(i.b)];
                return Next::Return;
            }
            op::RETG => {
                f.returned = self.return_from(f, i, ty);
                return Next::Return;
            }
            op::CALL | op::CALLG => return self.call(f, i, ty),
            op::RET2 => f.second,
            op::TRAP if i.trap() == Trap::NoValue => {
                self.bad("constructing invalid value: encountered a value of an uninhabited type")
            }
            op::TRAP => self.panicked(f.at().and_then(|at| self.message_of(i, at))),
            _ => self.bad("unsupported operation in constant"),
        };
        f.give(v)
    }

    fn jump(&mut self, f: &Frame, label: u32) -> Next {
        let to = f.code.labels[label as usize] as usize;
        if to <= f.pc {
            if self.depth == 0 {
                self.at = to as u32;
            }
            self.step();
        }
        Next::Jump(to)
    }
    /// The result is of type `ty`, at address `a`.
    fn return_from(&mut self, f: &Frame, i: &Inst, ty: Ty) -> [Value; 2] {
        let g = self.g;
        let p = self.get(f, i.a);
        let layout = g.layout(ty);
        let is_pair = mods(ty) != 0 && g.is_fat(ty);
        let in_memory = !is_pair && layout.kind == 0 && layout.size != 0;
        if in_memory || f.b.cabi && g.is_fat(ty) {
            self.copy(self.get(f, i.b), p, ty, 1);
        }
        if is_pair {
            [self.load_word(p, 0), self.load_word(p, g.pw)]
        } else if layout.kind != 0 {
            [self.load_scalar(p, 0, ty, layout.kind), Value::default()]
        } else {
            [Value::default(); 2]
        }
    }
    /// `COPY` and `FILL`.
    fn fill(&mut self, f: &Frame, i: &Inst, ty: Ty) {
        let g = self.g;
        let &[to, to_off, from, n] = &f.b.extra[i.a as usize..][..4] else {
            unreachable!()
        };
        let to = self.get(f, to).moved(to_off as i64);
        let from = self.get(f, from);
        if i.op() == op::COPY {
            return self.copy(to, from.moved(n as i64), ty, 1);
        }
        let layout = g.layout(ty);
        let n = g.flen(f.b.ltres, Len::of_bits(n), layout.size);
        if layout.kind == 0 || i.is_from_address() {
            self.copy(to, from, ty, n);
        } else if from.as_number() != Some(0) {
            for k in 0..n as i64 {
                self.store(to.moved(k * layout.size as i64), 0, layout.size, from);
            }
        } else if n != 0 {
            self.zero(to, n as usize * layout.size as usize);
        }
    }
    fn check(&mut self, f: &Frame, i: &Inst) {
        match i.op() {
            op::CHKIDX => {
                let (at, len) = (self.number(f, i.a) as u64, self.number(f, i.b) as u64);
                if at >= len {
                    self.bad(format!("index out of bounds: the length is {len} but the index is {at}"));
                }
                if at >> 31 != 0 {
                    self.check_place(f, at);
                }
            }
            op::CHKLE => {
                if self.number(f, i.a) as u64 > self.number(f, i.b) as u64 {
                    self.overflow(|| "slice out of bounds, or overflow, in constant".into());
                }
            }
            // A pointer is not null.
            op::CHKNE if f.b.cval(i.b) == Some(0) && self.get(f, i.a).as_pointer().is_some() => {}
            op::CHKNE => {
                if self.number(f, i.a) == self.number(f, i.b) {
                    self.panicked(None);
                }
            }
            op => unreachable!("{op:?} checks nothing"),
        }
    }
    /// The large index `at` was checked here: the place of the element must still be a number.
    #[cold]
    fn check_place(&self, f: &Frame, at: u64) {
        let of = f.b.insts[f.pc].a;
        let mut behind = f.b.insts[f.pc + 1..].iter();
        let Some(i) = behind.find(|i| i.op() == op::ELEM && i.b == of) else {
            return;
        };
        let size = self.g.layout(f.ty(self.g, i.ty)).size;
        if at as u128 * size as u128 >= 1 << (8 * self.g.pw - 1) {
            self.offset_overflows();
        }
    }
    /// What a `NOP` says.
    fn note(&mut self, f: &mut Frame, i: &Inst, ty: Ty) {
        match i.note() {
            Note::Within => {
                let p = self.whole(f, i.a);
                self.check_offset(p, self.index(f, i.b), self.g.layout(ty).size as i64);
            }
            Note::Unwritable => {
                if let Value::Pointer(p) | Value::Piece(p, _) = &mut f.results[ri(i.a)] {
                    p.is_fixed = true;
                }
            }
            Note::Nothing | Note::DeadBranch | Note::DeadDrop => {}
        }
    }
    /// The size of `ty`, or what else `what` asks about it.
    fn about(&self, what: u32, ty: Ty) -> i64 {
        let g = self.g;
        if what == intr::CONSTS as u32 || what == intr::OFLOW as u32 {
            return 1;
        }
        if what == intr::UB as u32 {
            return g.ub as i64;
        }
        // A pointer to an associated type may be a fat one.
        if g.hasp(ty) && (what == intr::NEEDS_DROP as u32 || g.hasj(ty)) {
            fail(0, "constant expression depends on a generic parameter");
        }
        g.about(what, ty)
    }
    /// The value of another constant, or its address, or for `PICK` that of a copy if somebody could change it.
    fn constant(&self, f: &Frame, i: &Inst) -> Value {
        let g = self.g;
        let named = |i: &Inst| inst(g, ConstId::at(i.a), f.ty_of(g, i.b));
        match i.op() {
            op::ACONST => Value::number(g.kinsts[named(i)].val),
            op::ACADDR => {
                let k = named(i);
                if g.kinsts[k].over {
                    self.bad(panics::OVERFLOWS);
                }
                Value::object(obj(g, k))
            }
            _ => {
                let is_shared = g.kinsts[named(&f.b.insts[ri(i.a)])].holds == Holds::NOTHING;
                self.get(f, if is_shared { i.a } else { i.b })
            }
        }
    }
}

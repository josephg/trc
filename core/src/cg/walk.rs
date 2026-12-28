//! The walk over the instructions of a fn.
use super::*;

/// How the walk goes on behind an instruction.
enum Next {
    /// With the next one, once the vectors that it needed elsewhere are back in their registers.
    Step,
    /// With the next one: they are there.
    Done,
    /// At this one: what is in front of it is done.
    At(usize),
    /// At the next label.
    Unreachable,
    /// There, too. The fn returns here, and if more comes, jumps to its end.
    Returned,
}

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    pub fn label(b: &Ir, mut l: u32) -> u32 {
        while b.labels[l as usize].alias != 0 {
            l = b.labels[l as usize].alias;
        }
        l
    }
    pub fn go(&mut self, g: &G, b: &Ir, is_main: bool) {
        self.begin_fn(g, b);
        self.enter();
        if b.win {
            self.win_regs(true);
        }
        if b.cabi {
            self.c_params(g, b);
        } else {
            self.params(g, b);
        }
        if self.too_large {
            self.halt();
        }
        if b.ndrops != 0 {
            self.flags(b);
        }
        let returns = self.body(g, b, is_main);
        // Epilogue.
        let end = self.code.n as u32;
        for j in 0..self.rets.len() {
            let at = self.rets[j] as usize;
            self.patch(at, end);
        }
        if returns {
            self.leave();
        }
        self.cold_traps(g, b);
        self.patch_jumps();
    }
    /// Decides what lives where, and forgets the last fn.
    fn begin_fn(&mut self, g: &G, b: &Ir) {
        self.isa_bits = if self.any { 0 } else { g.isa };
        self.uses.clear();
        self.uses.extend(b.insts.iter().map(|i| i.uses));
        self.too_large = false;
        let mem = self.homes(g, b);
        self.spill_base = mem;
        self.nspill = 0;
        self.slots_free.clear();
        self.frame = (mem + self.spill_cap * 8 + 15) & !15;
        if self.too_large {
            self.frame = LARGEST_FRAME;
        }
        self.win = b.win;
        if b.win {
            self.frame += crate::cabi::WIN_ROOM;
        }
        self.plan_vecs(g, b);
        self.modes = b.lib & crate::pre::OPT != 0 || self.opt(g).has(crate::opt::MODES);
        self.nudge.on = b.lib & crate::pre::OPT != 0 || self.opt(g).has(crate::opt::PLACE);
        self.nudge.backs.clear();
        self.nudge.done = 0;
        self.extra = if !self.modes || b.cabi {
            0
        } else if self.leaf {
            Self::EXTRA & !self.busy
        } else {
            Self::EXTRA
        };
        for _ in 0..self.more {
            let m = Self::CALLEE & !self.saved & !self.busy;
            if m == 0 {
                break;
            }
            let r = 1 << m.trailing_zeros();
            self.saved |= r;
            self.extra |= r;
        }
        self.free = self.temps() | Self::FTEMPS | self.extra | if b.ncalls != 0 { Self::ARGS } else { 0 };
        self.owner = [u32::MAX; 64];
        self.lazy = 0;
        self.vex = false;
        self.fix.clear();
        self.cold.clear();
        self.rets.clear();
        self.sites.raw.clear();
        self.rows.clear();
        self.steps.clear();
        self.now = NONE;
        self.nodes.clear();
        self.nodes.resize(b.nodes.len(), NONE - 1);
        self.nat = 0;
        (self.start, self.tracks) = (self.code.n as u32, b.track);
        self.labpos.clear();
        self.labpos.resize(b.labels.len(), u32::MAX);
        if self.loc.len() < b.insts.len() {
            self.loc.resize(b.insts.len() * 2, DEADL);
        }
        if g.lines {
            let at = self.start;
            self.lines.begin(g, b, at);
        }
    }
    fn plan_vecs(&mut self, g: &G, b: &Ir) {
        self.vecs.of.clear();
        self.vecs.avx = false;
        if Self::VECS && !b.win && (b.lib & crate::pre::OPT != 0 || self.opt(g).has(crate::opt::VECTORS)) {
            let free = (Self::FLOCALS & !self.busy) >> 32;
            let certain = self.isa_bits & crate::features::isa::AVX != 0;
            self.vecs.plan(g, b, &self.home, free as u32, certain);
        }
    }
    /// All instructions. Is there one that returns?
    fn body(&mut self, g: &G, b: &Ir, is_main: bool) -> bool {
        let n = b.insts.len();
        let mut i = 0;
        let mut returns = false;
        let vecs = !self.vecs.of.is_empty();
        // Where something else is due next; the program may not want to know.
        let at = |k: usize| {
            if g.unwind {
                b.due.get(k).map_or(usize::MAX, |d| d.0 as usize)
            } else {
                usize::MAX
            }
        };
        // And where the next line begins.
        let new = |k: usize| b.notes.lines.get(k).map_or(usize::MAX, |l| l.i as usize);
        let (mut nd, mut nl) = (0, 0);
        let mut next = at(0).min(new(0));
        while i < n {
            if next <= i {
                if at(nd) <= i {
                    while at(nd) <= i {
                        nd += 1;
                    }
                    self.now = self.node(g, b, b.due[nd - 1].1);
                    self.row(self.now);
                }
                if new(nl) <= i {
                    while new(nl) <= i {
                        nl += 1;
                    }
                    let n = self.code.n as u32;
                    self.lines.row(&b.notes.lines[nl - 1], n);
                }
                next = at(nd).min(new(nl));
            }
            self.cur = i as u32;
            // Few fns have it, and only those are to pay for it.
            if self.vecs.avx {
                self.vex = self.vecs.safe(i);
                if self.vecs.clean(i) {
                    self.vec_end();
                }
            }
            let step = if vecs { self.vecs.step(i) } else { None };
            if let Some(s) = step {
                self.vec_sync(true, s.out);
            }
            let next_one = self.instruction(g, b, i, is_main);
            match next_one {
                Next::Step => {
                    if let Some(s) = step {
                        self.vec_sync(false, s.back);
                    }
                    i += 1;
                }
                Next::Done => i += 1,
                Next::At(j) => i = j,
                Next::Unreachable => i = self.skip(b, i),
                Next::Returned => {
                    returns = true;
                    i = self.skip(b, i);
                    if i < n {
                        self.jump_end();
                    }
                }
            }
        }
        // What follows does not belong to an instruction of which `vecs` knows, and the next fn may not have AVX.
        self.vex = false;
        returns
    }
    #[inline(always)]
    fn instruction(&mut self, g: &G, b: &Ir, i: usize, is_main: bool) -> Next {
        let ins = &b.insts[i];
        match ins.op() {
            op::LABEL => {
                self.lazy = 0;
                let l = Self::label(b, ins.a);
                if !self.nudge.pads.is_empty() {
                    self.pad(l);
                }
                self.labpos[l as usize] = self.code.n as u32;
            }
            op::JMP => {
                if !(i + 1 < b.insts.len()
                    && b.insts[i + 1].op() == op::LABEL
                    && Self::label(b, b.insts[i + 1].a) == Self::label(b, ins.a))
                {
                    self.jump(b, ins.a);
                }
                return Next::Unreachable;
            }
            op::TRAP => {
                self.trap_here(g, b, i);
                return Next::Unreachable;
            }
            op::RETG => {
                self.return_loaded(g, b, i);
                return Next::Returned;
            }
            op::RET => {
                self.return_value(g, b, i, is_main);
                return Next::Returned;
            }
            op::SIZEOF => {
                if ins.uses != 0 {
                    let v = g.about(ins.a, res(g, b.ltres, ins.ty));
                    let d = self.dst(b, i);
                    self.movi(d, v);
                    self.fin(b, i, d);
                }
            }
            op::ACONST | op::ACADDR => self.constant(g, b, i),
            op::PICK => self.pick(g, b, i),
            op::FNADDR => self.address_of_fn(g, b, i),
            op::THREAD => self.address_in_thread(b, i),
            op::CALL | op::CALLG => self.call_here(g, b, i),
            op::RET2 => {
                if ins.uses != 0 {
                    let r = self.dst(b, i);
                    self.mov(r, Self::R1);
                    self.fin(b, i, r);
                }
            }
            op::BRT | op::BRF => self.branch(g, b, *ins),
            op::WHEN => return Next::At(self.when(g, b, i)),
            op::SET => self.set_local(b, i),
            op::SETVAR => self.variant_op(g, b, i),
            op::STORE => self.store(g, b, i),
            op::COPY => return self.copy_here(g, b, i),
            op::FILL => self.fill_here(g, b, i),
            op::NOP | op::INITP | op::MOVEP | op::VARP => {}
            op::DROP => self.drop_here(g, b, i),
            op::DSET => self.set_flags(b, *ins),
            op::CHKIDX | op::CHKLE | op::CHKNE => self.check_here(g, b, i),
            op::FENCE => self.fence(ins.a != 0),
            op::HIDE => self.drop1(b, ins.a),
            _ => self.give_value(g, b, i),
        }
        Next::Step
    }
    /// Never goes on.
    fn trap_here(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        if (ins.a, ins.b) == (0, 1) {
            self.halt();
        } else if g.lines && !Self::HAS_ZR {
            let n = self.code.n as u32;
            let was = self.lines.fails(g, b, n, i as u32);
            self.jump_cold();
            let n = self.code.n as u32;
            self.lines.back(n, was);
        } else {
            self.jump_cold();
        }
    }
    /// `RETG`: gives what is at an address, as the type is given that it turns out to have.
    fn return_loaded(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        if self.vecs.dirty(i) {
            self.vec_end();
        }
        let t = g.inner(res(g, b.ltres, ins.ty));
        let l = g.layout(t);
        if b.cabi && l.kind == 0 && !g.is_unit(t) {
            self.c_give(g, b, *ins, t);
            return;
        }
        let (n, o) = self.base(b, ins.a, Self::A);
        if mods(t) != 0 && g.is_fat(t) {
            if Self::R0 == Self::A {
                self.mem(false, KPTR, Self::R1, n, o + 8);
                self.mem(false, KPTR, Self::R0, n, o);
            } else {
                self.mem(false, KPTR, Self::R0, n, o);
                self.mem(false, KPTR, Self::R1, n, o + 8);
            }
        } else if l.kind != 0 {
            self.mem(false, l.kind, if b.cabi && l.kind & FL != 0 { 32 } else { Self::R0 }, n, o);
        } else if !g.is_unit(t) {
            let d = self.reg(b, ins.b, Self::B);
            self.copy(d, 0, n, o, l.size);
        }
    }
    fn return_value(&mut self, g: &G, b: &Ir, i: usize, is_main: bool) {
        let ins = &b.insts[i];
        if self.vecs.dirty(i) {
            self.vec_end();
        }
        if b.cabi && ins.a != NOREF && self.k(g, b, b.ret) & FL != 0 {
            let r = self.reg(b, ins.a, 32);
            if r != 32 {
                self.mov(32, r);
            }
        } else if ins.a != NOREF {
            self.give(b, *ins);
        }
        if is_main && b.ret == t::UNIT {
            self.movi(Self::R0, 0);
        }
    }
    /// A constant for certain arguments, or its address. Evaluated even if nobody uses it: that may fail.
    fn constant(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let v = crate::ceval::inst(g, ConstId::at(ins.a), res(g, b.ltres, Ty::of_bits(ins.b)));
        if g.kinsts[v].over {
            self.jump_cold();
        }
        if ins.uses != 0 {
            let d = self.dst(b, i);
            if ins.op() == op::ACONST {
                self.movi(d, g.kinsts[v].val);
            } else {
                let o = crate::ceval::obj(g, v);
                self.objaddr(d, o);
            }
            self.fin(b, i, d);
        }
    }
    /// `PICK`: the first or the second value, by whether a constant holds something.
    fn pick(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let k = b.insts[ri(ins.a)];
        let own = g.kinsts[crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b)))].holds
            != Holds::NOTHING;
        let (x, y) = (self.reg(b, ins.a, Self::A), self.reg(b, ins.b, Self::B));
        let d = self.dst(b, i);
        self.mov(d, if own { y } else { x });
        self.fin(b, i, d);
    }
    /// The address of a fn, or of a table that has it.
    fn address_of_fn(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        if ins.uses != 0 {
            let t = res(g, b.ltres, Ty::of_bits(ins.b));
            let vt = if ins.a != 0 {
                Some(g.data_of(ins.a, t, self.depth + 1))
            } else {
                None
            };
            let d = self.dst(b, i);
            if let Some(o) = vt {
                self.objaddr(d, o);
            } else {
                let code = g.code_of(t, self.depth + 1);
                self.codeaddr(d, RelocTarget::Address(code).bits());
            }
            self.fin(b, i, d);
        }
    }
    /// The address of a static of which each thread has a copy.
    fn address_in_thread(&mut self, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let vecs = !self.vecs.of.is_empty();
        if ins.uses != 0 {
            let over = if vecs { self.vecs.over(i) } else { 0 };
            self.vec_sync(true, over);
            let d = self.dst(b, i);
            self.threadaddr(d, ri(ins.a) as u32);
            self.fin(b, i, d);
            self.vec_sync(false, over);
        }
    }
    /// `CALL` and `CALLG`, with the vectors that live in registers put where the callee leaves them alone.
    fn call_here(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let vecs = !self.vecs.of.is_empty();
        let x = ins.b as usize;
        if b.extra[x] & SIMDC != 0 {
            if self.extra != 0 {
                self.clear_extra(b, x);
            }
            let asm = vecs && self.vecs.over(i) != 0 && crate::vecs::callee_name(g, b, ins) == "asm_";
            if asm {
                self.vec_sync(true, self.vecs.over(i));
            }
            if self.simd(g, b, i) {
                if asm {
                    self.vec_sync(false, self.vecs.over(i));
                }
                return;
            }
        }
        if vecs {
            let mut out = self.vecs.over(i);
            for j in 0..(b.extra[x] & NARGS) as usize {
                out |= self.vec_set(b.extra[x + 2 + j]);
            }
            self.vec_sync(true, out);
        }
        if self.vecs.dirty(i) {
            self.vec_end();
        }
        self.call(g, b, i);
        if vecs {
            self.vec_sync(false, self.vecs.over(i) | self.vec_set(b.extra[x + 1]));
        }
    }
    fn set_local(&mut self, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let l = ins.a as usize;
        match self.home[l].get() {
            Lives::Nowhere => {
                if rk(ins.b) == TMP {
                    self.reg(b, ins.b, Self::A);
                }
            }
            Lives::Frame(at) => {
                let r = self.reg(b, ins.b, Self::A);
                self.mem(true, self.kinds[l], r, Self::SP, at);
            }
            Lives::Register(h) => {
                self.clob(i, h);
                match b.cval(ins.b) {
                    Some(v) => self.movi(h, v),
                    _ => {
                        let r = self.reg(b, ins.b, h);
                        self.mov(h, r);
                    }
                }
            }
        }
    }
    fn store(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let k = self.k(g, b, ins.ty);
        let ix = self.ix.take();
        if matches!(rk(ins.b), IMM | BIG) && k & FL == 0 && self.modes && self.fits(k, b.cval(ins.b).unwrap()) {
            let (n, off) = self.base(b, ins.a, Self::B);
            self.store_i(k, b.cval(ins.b).unwrap(), n, ix, off + ins.offset() as i32);
        } else {
            let v = self.reg(b, ins.b, Self::A);
            let (n, off) = self.base(b, ins.a, Self::B);
            self.memx(true, k, v, n, ix, off + ins.offset() as i32);
        }
    }
    fn copy_here(&mut self, g: &G, b: &Ir, i: usize) -> Next {
        let ins = &b.insts[i];
        let vecs = !self.vecs.of.is_empty();
        let x = [
            b.extra[ins.a as usize],
            b.extra[ins.a as usize + 1],
            b.extra[ins.a as usize + 2],
            b.extra[ins.a as usize + 3],
        ];
        let l = g.layout(res(g, b.ltres, ins.ty));
        let (mut from, mut to) = (None, None);
        if vecs {
            let whole = |r: Ref, off: u32| self.vecs.at(r).filter(|v| off == 0 && v.1 == l.size);
            (to, from) = (whole(x[0], x[1]), whole(x[2], x[3]));
        }
        if let (Some(d), Some(s)) = (to, from) {
            self.vec_mov(d.0, s.0, l.size);
            return Next::Done;
        }
        if let Some(s) = from {
            let (d, d0) = self.base(b, x[0], Self::A);
            self.vec_mem(true, s.0, l.size, d, d0 + x[1] as i32);
            return Next::Step;
        }
        let (s, so) = self.base(b, x[2], Self::B);
        if let Some(d) = to {
            self.vec_mem(false, d.0, l.size, s, so + x[3] as i32);
            return Next::Done;
        }
        let (d, d0) = self.base(b, x[0], Self::A);
        let whole = ins.is_whole();
        let (d0, so) = (d0 + x[1] as i32, so + x[3] as i32);
        if self.vecs.safe(i) && crate::vecs::copies_wide(whole, l) {
            for at in (0..l.size as i32).step_by(32) {
                self.vec_mem(false, 0, 32, s, so + at);
                self.vec_mem(true, 0, 32, d, d0 + at);
            }
        } else if whole && l.size == 32 && Self::VECS {
            // Both are read first: they may overlap.
            self.vec_mem(false, 0, 16, s, so);
            self.vec_mem(false, 1, 16, s, so + 16);
            self.vec_mem(true, 0, 16, d, d0);
            self.vec_mem(true, 1, 16, d, d0 + 16);
        } else if whole && l.size == 16 {
            self.copy16(d, d0, s, so);
        } else {
            self.copy(d, d0, s, so, l.size);
        }
        Next::Step
    }
    fn fill_here(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        // the same where it is a constant, `[const { MaybeUninit::uninit() }; N]`
        let v = b.extra[ins.a as usize + 2];
        if rk(v) == TMP && b.insts[ri(v)].op() == op::ACADDR && {
            let k = b.insts[ri(v)];
            let o = crate::ceval::obj(g, crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b))));
            let o = g.ob(o as usize);
            o.unset.first().is_some_and(|r| *r == (0, o.bytes.len() as u32))
        } {
            self.drop1(b, b.extra[ins.a as usize]);
            self.drop1(b, v);
        } else {
            self.fill(g, b, i);
        }
    }
    fn drop_here(&mut self, g: &G, b: &Ir, i: usize) {
        let vecs = !self.vecs.of.is_empty();
        let over = if vecs { self.vecs.over(i) } else { 0 };
        self.vec_sync(true, over);
        if self.vecs.dirty(i) {
            self.vec_end();
        }
        self.drop_value(g, b, i);
        self.vec_sync(false, over);
    }
    fn check_here(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        let k = if ins.op() == op::CHKNE {
            g.layout(res(g, b.ltres, ins.ty)).kind
        } else {
            KPTR
        };
        self.check(b, *ins, k);
        self.opnds = (Opnd::No, Opnd::No);
    }
    /// Pure or trapping value producers.
    fn give_value(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = &b.insts[i];
        if ins.uses == 0
            && ins.op().only_gives()
            && !matches!(ins.op(), op::SIZEOF | op::ACONST | op::ACADDR | op::FNADDR | op::THREAD)
        {
            self.drop_ops(b, i);
        } else if ins.goes() != Goes::Branch {
            if ins.op() == op::ISVAR || ins.op() == op::DISC {
                self.variant_op(g, b, i);
            } else {
                self.value(g, b, i);
            }
        }
    }
    /// Cold traps: one call per site, so the return address identifies it.
    fn cold_traps(&mut self, g: &G, b: &Ir) {
        let (mut k, mut was) = (0, usize::MAX);
        for j in 0..self.cold.len() {
            let s = self.cold[j];
            if g.unwind && !b.due.is_empty() {
                // Mostly in the order of the instructions.
                let i = s.i & !BY0;
                if k != 0 && b.due[k - 1].0 > i {
                    k = b.due.partition_point(|d| d.0 <= i);
                } else {
                    while k < b.due.len() && b.due[k].0 <= i {
                        k += 1;
                    }
                }
                if k != was {
                    was = k;
                    let d = self.node(g, b, if k == 0 { NONE } else { b.due[k - 1].1 });
                    self.row(d);
                }
            }
            let was = if g.lines {
                let n = self.code.n as u32;
                self.lines.far(b, s.i & !BY0, n);
                self.lines.fails(g, b, n, s.i)
            } else {
                None
            };
            let t = self.trap();
            self.patch(s.at as usize, t);
            self.site(s);
            if was.is_some() {
                let n = self.code.n as u32;
                self.lines.back(n, was);
            }
        }
    }
    /// Fills in where the labels are. A jump to one that is nowhere is in code that never runs.
    fn patch_jumps(&mut self) {
        let mut miss = u32::MAX;
        for j in 0..self.fix.len() {
            let (at, l) = self.fix[j];
            let mut t = self.labpos[l as usize];
            if t == u32::MAX {
                if miss == u32::MAX {
                    miss = self.trap();
                }
                t = miss;
            }
            self.patch(at as usize, t);
        }
    }
    /// Notes a call that ends here.
    #[inline]
    pub fn site(&mut self, s: Site) {
        self.sites.raw.push(Site { at: self.code.n as u32, ..s });
    }
    /// Call `i` ends here.
    pub(super) fn called(&mut self, g: &G, b: &Ir, i: u32, target: CodeRef) {
        while self.nat < b.at.len() && b.at[self.nat].i < i {
            self.nat += 1;
        }
        let Some(a) = b.at.get(self.nat) else { return };
        if a.i != i {
            return;
        }
        if a.what() == pn::MAY && !crate::places::is_asked(g, b, &b.insts[i as usize], target) {
            return;
        }
        self.site(Site { at: 0, i, x: Opnd::No, y: Opnd::No });
    }
    /// The jump at `at` goes to the panic routine.
    #[inline]
    pub fn cold_at(&mut self, at: u32) {
        self.cold.push(Site { at, i: self.cur, x: self.opnds.0, y: self.opnds.1 });
    }
    pub(super) fn track(&mut self, g: &G, b: &Ir) {
        g.ask_report();
        let (start, up) = (self.start, self.up());
        self.sites.end(g, b, start, up);
    }
    /// The `nop`s in front of a label.
    #[cold]
    pub(super) fn pad(&mut self, l: u32) {
        let Some(&(at, n)) = self.nudge.pads.get(self.nudge.done) else {
            return;
        };
        if at == l {
            self.nudge.done += 1;
            self.nops(n);
        }
    }
    /// A jump back to label `l` ends here.
    #[inline(always)]
    pub fn back(&mut self, l: u32) {
        if self.nudge.on {
            self.nudge
                .backs
                .push(Back { label: l, top: self.labpos[l as usize], end: self.code.n as u32 });
        }
    }
    /// Skips unreachable instructions after a jump; returns the next index to process.
    pub fn skip(&mut self, b: &Ir, i: usize) -> usize {
        self.free |= self.temps() | Self::FTEMPS | self.extra;
        self.lazy = 0;
        let mut j = i + 1;
        while j < b.insts.len() && b.insts[j].op() != op::LABEL {
            j += 1;
        }
        j
    }
    #[inline]
    pub fn k(&self, g: &G, b: &Ir, t: Ty) -> u8 {
        if mods(t) != 0 {
            return KPTR;
        }
        if t.is_local() {
            return g.layout(b.ltres[t.local_number() as usize]).kind;
        }
        g.lay.row(t).get().kind
    }
}

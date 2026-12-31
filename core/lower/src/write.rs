//! Writes instructions, and keeps what the generators want to know of them: how often a value is used, whether it has
//! to live in a local, from where to where a local is there.

use crate::ir::*;

/// Where a fn is written: its instructions, and what is known at this point.
pub struct Writer<'a> {
    pub b: &'a mut Body,
    /// Behind the last label.
    block_start: u32,
    last_call: u32,
    /// The loops around, the outermost first.
    around: &'a mut Vec<u32>,
    /// Nobody gets here.
    pub dead: bool,
    /// With unwinding: which of `Body::nodes` is due if the next instruction panics, and the locals that lead to what
    /// that drops.
    pub due: u32,
    kept: &'a mut Vec<u32>,
    /// By node, as far as somebody has asked: the next from it on, itself or one of those above it, that is not found
    /// by the address of a local, or `NONE`. There may be many above each, and most need nothing more.
    searched: &'a mut Vec<u32>,
    pub unwinds: bool,
    behind_drop: bool,
    unit: Ty,
    /// `f32` and `f64`: values of these live in other registers.
    floats: [Ty; 2],
}

/// Lists of a writer that keep their memory.
#[derive(Default)]
pub struct Room {
    around: Vec<u32>,
    kept: Vec<u32>,
    searched: Vec<u32>,
}

impl<'a> Writer<'a> {
    pub fn new(b: &'a mut Body, room: &'a mut Room, unit: Ty, floats: [Ty; 2], unwinds: bool) -> Self {
        let Room { around, kept, searched } = room;
        b.clear();
        around.clear();
        kept.clear();
        searched.clear();
        Writer {
            b,
            block_start: 0,
            last_call: 0,
            around,
            dead: false,
            due: NONE,
            kept,
            searched,
            unwinds,
            behind_drop: false,
            unit,
            floats,
        }
    }
    #[inline]
    pub fn position(&self) -> u32 {
        self.b.insts.len() as u32
    }

    // Operands.

    #[inline]
    pub fn number(&mut self, n: i64) -> Ref {
        Ref::small(n).unwrap_or_else(|| {
            self.b.bigs.push(n);
            Ref::big(self.b.bigs.len() as u32 - 1)
        })
    }
    /// The number that this is, if it is one.
    #[inline]
    pub fn known(&self, r: Ref) -> Option<i64> {
        match r.kind() {
            Kind::Small => Some(((r.0 << 3) as i32 >> 3) as i64),
            Kind::Big => Some(self.b.bigs[r.n() as usize]),
            _ => None,
        }
    }
    pub fn new_local(&mut self, ty: Ty, flags: u8) -> u32 {
        let (start, calls) = (self.position(), self.b.calls);
        let local = Local {
            ty,
            start,
            end: 0,
            weight: 0,
            call_s: calls,
            call_e: calls,
            last_mod: 0,
            loopid: 0,
            depth: depth_of(self.around.len()),
            flags,
            starts: Starts::UNASKED,
            held: 0,
        };
        self.b.locals.push(local);
        self.b.locals.len() as u32 - 1
    }
    pub fn new_memory(&mut self, ty: Ty) -> Ref {
        Ref::address(self.new_local(ty, MEM))
    }
    #[inline]
    fn use_local(&mut self, n: u32) {
        let (end, calls, depth) = (self.position(), self.b.calls, self.around.len());
        let around = &*self.around;
        self.b.change_local(n, |x| {
            // Where its address is known it stays.
            x.end = x.end.max(end);
            x.call_e = calls;
            x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
            if depth > x.depth as usize {
                x.loopid = around[x.depth as usize];
            }
        });
    }
    /// The next instruction reads this.
    #[inline]
    pub fn uses(&mut self, r: Ref) {
        match r.kind() {
            Kind::Result => {
                let n = r.n();
                let goes = self.b.change(n, |inst| {
                    inst.uses = inst.uses.saturating_add(1);
                    inst.x.bits()
                });
                if goes & goes::LOCAL != 0 {
                    let local = self.local_of(n);
                    self.use_local(local);
                } else if n < self.block_start || n < self.last_call {
                    self.to_local(n);
                }
            }
            Kind::Local => self.use_local(r.n()),
            Kind::Address => {
                self.b.change_local(r.n(), |x| {
                    x.flags |= MEM;
                    x.end = TO_THE_END;
                });
            }
            _ => {}
        }
    }
    /// The local that the value of instruction `n` lives in.
    fn local_of(&self, n: u32) -> u32 {
        let near = self.b.inst(n).x.bits() & goes::MOST;
        if near != goes::MOST {
            return near as u32;
        }
        let at = self.b.far.binary_search_by_key(&n, |far| far.0).expect("it was noted");
        self.b.far[at].1
    }
    /// The value of instruction `n` is needed after its register is: it gets a local.
    #[cold]
    fn to_local(&mut self, n: u32) {
        let Inst { op, ty, .. } = self.b.inst(n);
        // Its type only matters for a float.
        let is_float = self.floats.contains(&ty) && gives_its_type(op.get());
        let local = self.new_local(if is_float { ty } else { Ty::NONE }, 0);
        let depth = self.around.iter().take_while(|l| self.b.loops[**l as usize].start <= n).count();
        self.b.change_local(local, |x| {
            (x.start, x.call_s) = (n, u32::MAX);
            (x.depth, x.weight) = (depth_of(depth), 1 << (3 * depth.min(5)));
        });
        self.b.unsorted = true;
        let near = u16::try_from(local).ok().filter(|near| *near < goes::MOST);
        self.b
            .change(n, |inst| inst.x = Mode::of_bits(goes::LOCAL | near.unwrap_or(goes::MOST)));
        if near.is_none() {
            let at = self.b.far.partition_point(|far| far.0 < n);
            self.b.far.insert(at, (n, local));
        }
        self.use_local(local);
    }
    /// A panic from here on drops what `node` and those above it say.
    pub fn keep_all_of(&mut self, node: u32) {
        self.kept.clear();
        // Those above a node come before it.
        for n in self.searched.len()..self.b.nodes.len() {
            let Node { p: at, up, .. } = self.b.nodes[n];
            let next = if Ref(at).kind() == Kind::Address {
                self.findable(Ref(at));
                self.searched_from(up)
            } else {
                n as u32
            };
            self.searched.push(next);
        }
        let mut next = self.searched_from(node);
        while next != NONE {
            let Node { p: at, up, .. } = self.b.nodes[next as usize];
            if let Some(local) = self.findable(Ref(at)) {
                self.kept.push(local);
            }
            next = self.searched_from(up);
        }
    }
    fn searched_from(&self, node: u32) -> u32 {
        if node == NONE { NONE } else { self.searched[node as usize] }
    }
    /// A panic from here on needs this address: a local that leads there has to be kept over calls.
    fn findable(&mut self, r: Ref) -> Option<u32> {
        let local = match r.kind() {
            Kind::Address => {
                self.b.change_local(r.n(), |x| {
                    x.flags |= MEM;
                    x.end = TO_THE_END;
                });
                return None;
            }
            Kind::Local => r.n(),
            Kind::Result => {
                let n = r.n();
                if self.b.inst(n).x.bits() & goes::LOCAL == 0 {
                    self.to_local(n);
                }
                self.b.change(n, |inst| inst.uses = 255);
                self.local_of(n)
            }
            _ => return None,
        };
        self.stays(local);
        Some(local)
    }
    fn stays(&mut self, local: u32) {
        self.use_local(local);
        self.b.change_local(local, |x| x.call_s = u32::MAX);
    }

    // Instructions.

    #[inline]
    pub fn raw(&mut self, op: Op, x: u16, ty: Ty, a: u32, b: u32) -> Ref {
        self.b.insts.push(Inst { op: op.into(), uses: 0, x: Mode::of_bits(x), ty, a, b });
        Ref::result(self.b.insts.len() as u32 - 1)
    }
    /// One that may panic.
    #[inline]
    pub fn raw_panics(&mut self, op: Op, x: u16, ty: Ty, a: u32, b: u32) -> Ref {
        let r = self.raw(op, x, ty, a, b);
        if self.unwinds {
            self.note_due(op == Op::DROP);
        }
        r
    }
    fn note_due(&mut self, is_drop: bool) {
        let inst = self.position() - 1;
        for i in 0..self.kept.len() {
            self.stays(self.kept[i]);
        }
        // Behind a drop it is said again: one of a value in parts leaves the table at its last part.
        let behind = std::mem::replace(&mut self.behind_drop, is_drop);
        let last = self.b.due.last().map_or(NONE, |due| due.1);
        if last != self.due || behind && self.due != NONE {
            self.b.due.push((inst, self.due));
        }
    }
    #[inline]
    pub fn one(&mut self, op: Op, ty: Ty, a: Ref, b: u32) -> Ref {
        self.uses(a);
        self.raw(op, 0, ty, a.0, b)
    }
    #[inline]
    pub fn two(&mut self, op: Op, ty: Ty, a: Ref, b: Ref) -> Ref {
        self.uses(a);
        self.uses(b);
        if matches!(op, op::checked!()) || matches!(op, Op::CHKIDX | Op::CHKLE | Op::CHKNE) {
            self.raw_panics(op, 0, ty, a.0, b.0)
        } else {
            self.raw(op, 0, ty, a.0, b.0)
        }
    }
    /// For the interpreter: `at.offset(by)`, in steps of `ty`, must not leave what `at` leads into.
    pub fn stays_within(&mut self, ty: Ty, at: Ref, by: Ref) {
        self.uses(at);
        self.uses(by);
        self.raw(Op::NOP, Mode::from(Note::Within).bits(), ty, at.0, by.0);
    }
    /// For the interpreter: this address, through which nobody may write. It is a value of its own, as others may write
    /// through what it was made of.
    pub fn unwritable(&mut self, word: Ty, at: Ref) -> Ref {
        let zero = self.number(0);
        let own = self.two(Op::WADD, word, at, zero);
        self.uses(own);
        self.raw(Op::NOP, Mode::from(Note::Unwritable).bits(), word, own.0, 0);
        own
    }
    /// The last instruction may panic, with this kind of message.
    pub fn tell(&mut self, token: u32, kind: u32) {
        self.b.told.push(At { i: self.position() - 1, tok: token, kind });
    }
    /// The same for one of the last instructions.
    pub fn tell_at(&mut self, inst: u32, token: u32, kind: u32) {
        let at = self.b.told.iter().rposition(|told| told.i < inst).map_or(0, |n| n + 1);
        self.b.told.insert(at, At { i: inst, tok: token, kind });
    }
    pub fn load(&mut self, ty: Ty, at: Ref, offset: u32) -> Ref {
        self.one(Op::LOAD, ty, at, offset)
    }
    pub fn store(&mut self, ty: Ty, at: Ref, offset: u32, value: Ref) {
        let (at, offset) = if offset > Inst::FAR {
            (self.one(Op::PADD, self.unit, at, offset), 0)
        } else {
            (at, offset)
        };
        self.uses(at);
        self.uses(value);
        self.raw(Op::STORE, Mode::at_offset(offset).bits(), ty, at.0, value.0);
    }
    pub fn copy(&mut self, ty: Ty, to: Ref, to_offset: u32, from: Ref, offset: u32) {
        if (to, to_offset) == (from, offset) {
            return;
        }
        self.uses(to);
        self.uses(from);
        let at = self.b.extra.len() as u32;
        self.b.extra.extend([to.0, to_offset, from.0, offset]);
        self.raw(Op::COPY, 0, ty, at, 0);
    }
    pub fn fill(&mut self, ty: Ty, to: Ref, value: Ref, from_address: bool, count: u32) {
        self.uses(to);
        self.uses(value);
        let at = self.b.extra.len() as u32;
        self.b.extra.extend([to.0, 0, value.0, count]);
        self.raw(Op::FILL, if from_address { Mode::FROM_ADDRESS.bits() } else { 0 }, ty, at, 0);
    }
    pub fn address(&mut self, at: Ref, offset: u32) -> Ref {
        if offset == 0 {
            at
        } else {
            self.one(Op::PADD, self.unit, at, offset)
        }
    }
    /// A value was read from this local, and is used later.
    pub fn hold(&mut self, n: u32) {
        self.b.change_local(n, |x| x.held = x.held.saturating_add(1));
    }
    pub fn release(&mut self, n: u32) {
        self.b.change_local(n, |x| x.held = x.held.saturating_sub(1));
    }
    /// The value of a local in registers changes. True if somebody still waits to use the old one.
    /// What this local has been set to, if that was done once so far.
    pub fn only_value_of(&self, n: u32) -> Option<Ref> {
        let insts = self.b.insts.iter();
        let mut set = insts.filter(|inst| inst.op() == Op::SET && inst.a == n);
        let first = set.next()?;
        set.next().is_none().then_some(Ref(first.b))
    }
    pub fn set(&mut self, n: u32, value: Ref) -> bool {
        let near = u16::try_from(n).ok().filter(|near| *near < goes::MOST - goes::NEAR);
        if let (Kind::Result, Some(near)) = (value.kind(), near)
            && value.n() + 1 == self.position()
        {
            self.b.change(value.n(), |inst| {
                if inst.uses == 0 && inst.x.bits() < goes::BRANCH && inst.op() != Op::RET2 {
                    inst.x = Mode::of_bits(goes::NEAR + near);
                }
            });
        }
        self.uses(value);
        self.use_local(n);
        self.raw(Op::SET, 0, self.unit, n, value.0);
        let end = self.position();
        self.b.change_local(n, |local| {
            local.last_mod = end;
            local.held != 0
        })
    }
    /// The value is passed as this argument: best in its register.
    pub fn goes_to_argument(&mut self, value: Ref, n: u16) {
        if value.kind() == Kind::Result {
            self.b.change(value.n(), |inst| {
                if inst.uses == 0 && inst.x.bits() == 0 {
                    inst.x = Mode::of_bits(goes::ARG + n);
                }
            });
        }
    }
    /// Turns the comparison around that gave this, if it is the last instruction and nobody has used it.
    pub fn negate(&mut self, value: Ref, floats: [Ty; 2]) -> bool {
        if value.kind() != Kind::Result || value.n() + 1 != self.position() {
            return false;
        }
        let inst = self.b.inst(value.n());
        // What is not less may be no number.
        let op = inst.op.get();
        let is_order = !matches!(op, Op::EQ | Op::NE);
        if inst.uses != 0 || !op.is_comparison() || is_order && floats.contains(&inst.ty) {
            return false;
        }
        self.b.change(value.n(), |inst| inst.op = op.negated().into());
        true
    }

    // Labels.

    pub fn new_label(&mut self) -> u32 {
        self.b.labels.push(Lab { refs: 0 });
        self.b.labels.len() as u32 - 1
    }
    /// Puts the label here, if anybody jumps to it.
    pub fn bind(&mut self, label: u32) {
        if self.b.labels[label as usize].refs > 0 {
            self.dead = false;
            self.raw(Op::LABEL, 0, self.unit, label, 0);
            self.block_start = self.position();
        }
    }
    pub fn jump(&mut self, label: u32) {
        self.b.labels[label as usize].refs += 1;
        self.raw(Op::JMP, 0, self.unit, label, 0);
        self.dead = true;
    }
    /// Goes to `label` if `condition` is `sense`.
    pub fn branch(&mut self, sense: bool, condition: Ref, label: u32) {
        if let Some(n) = self.known(condition) {
            if (n != 0) == sense {
                self.jump(label);
            }
            return;
        }
        self.b.labels[label as usize].refs += 1;
        if condition.kind() == Kind::Result && condition.n() + 1 == self.position() {
            self.b.change(condition.n(), |inst| {
                if inst.uses == 0 && (inst.op.get().is_comparison() || inst.op() == Op::ISVAR) {
                    inst.x = Mode::of_bits(goes::BRANCH);
                }
            });
        }
        self.uses(condition);
        self.raw(if sense { Op::BRT } else { Op::BRF }, 0, self.unit, condition.0, label);
    }
    /// `inner`: the label for jumps back. They come later, so it counts as used from now on.
    pub fn begin_loop(&mut self, inner: u32) {
        let start = self.position();
        self.b.loops.push(LoopRange { start, end: 0, calls: 0 });
        self.around.push(self.b.loops.len() as u32 - 1);
        self.b.labels[inner as usize].refs += 1;
        self.bind(inner);
    }
    pub fn end_loop(&mut self, inner: u32) {
        self.b.labels[inner as usize].refs -= 1;
        let (end, calls) = (self.position(), self.b.calls);
        if let Some(n) = self.around.pop() {
            let x = &mut self.b.loops[n as usize];
            (x.end, x.calls) = (end, calls);
        }
    }

    // Calls.

    /// A call or a drop was written: values from before it have to live in a local.
    pub fn called(&mut self, inst: Ref) {
        self.last_call = inst.n();
    }
    pub fn trap_never(&mut self) {
        self.raw(Op::TRAP, Mode::from(Trap::Never).bits(), self.unit, 0, 0);
        self.dead = true;
    }
    /// Drops the value of type `ty` at this address. `x` and `b`: what is left of it.
    pub fn drop_at(&mut self, ty: Ty, at: Ref, offset: u32, x: u16, b: u32) {
        let at = self.address(at, offset);
        self.b.calls += 1;
        self.b.drops += 1;
        self.uses(at);
        let inst = self.raw_panics(Op::DROP, x, ty, at.0, b);
        self.called(inst);
    }
}
/// Of so many loops around a local it knows these. If there are more, it stays to the end of a larger one than it has to.
fn depth_of(loops: usize) -> u8 {
    u8::try_from(loops).unwrap_or(u8::MAX)
}

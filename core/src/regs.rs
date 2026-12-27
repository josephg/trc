//! Which register each value is in, at each instruction, with the optimisation `regs` (only `max`). Without it a local
//! has one register for its whole life or none, and on x86-64 only the six that calls keep if the fn calls anything.
//! Here regalloc2 decides (live ranges are split, moves go away, values that no call sees live in any register).
//! `cg.rs` makes the same instructions as ever and asks for operands as ever: before each one `Regs` puts in `home` and
//! `loc` where the operands are just now, and behind it come the moves that the plan has there. A body becomes a list
//! of steps for that: mostly one for each instruction, and some more where ways meet. Locals become values that are set
//! once, so `SET` of a value is no step at all. Whatever this cannot deal with makes `plan` give nothing, and the fn is
//! compiled as without it.
use crate::{
    cg::{cross, wraps, Cg, Emit, Lk, Loc},
    glob::*,
    inline::reads,
    ir::*,
};
use regalloc2::{
    Algorithm, Allocation, Block, Edit, Function, Inst as Step, InstRange, MachineEnv, Operand, OperandConstraint,
    OperandKind, OperandPos, PReg, PRegSet, ProgPoint, RegClass, RegallocOptions, VReg,
};

/// Fns with more instructions are left alone.
const LONGEST: usize = 30_000;
const NEVER: u32 = u32::MAX;

/// What the place of an operand is told to.
#[derive(Clone, Copy, Debug)]
enum Told {
    /// `home` of a local.
    Local(u32),
    /// `loc` of a temporary.
    Temp(u32),
    /// The same, with an offset to add.
    Address(u32, i32),
    /// The index register for the load or store that comes: its shift.
    Index(u32),
    /// The register for the result.
    Result,
}
/// What a temporary stands for, if it is no value of its own.
#[derive(Clone, Copy)]
enum Alias {
    No,
    /// The value plus a number.
    Plus(u32, i32),
    /// A place in the frame: local, offset.
    Frame(u32, i32),
    /// `ELEM` that the next instruction computes: the instruction.
    Scaled,
}

#[derive(Default)]
struct Flow {
    operands: Vec<Operand>,
    /// By step: where its operands end, and what it destroys.
    ends: Vec<u32>,
    clobbers: Vec<PRegSet>,
    /// 1: a jump, 2: the end.
    kinds: Vec<u8>,
    blocks: Vec<InstRange>,
    succs: Vec<Vec<Block>>,
    preds: Vec<Vec<Block>>,
    params: Vec<Vec<VReg>>,
    /// Of a block that ends with a jump: the values for the parameters of the next one.
    gives: Vec<Vec<VReg>>,
    values: usize,
}
impl Function for Flow {
    fn num_insts(&self) -> usize {
        self.ends.len()
    }
    fn num_blocks(&self) -> usize {
        self.blocks.len()
    }
    fn entry_block(&self) -> Block {
        Block::new(0)
    }
    fn block_insns(&self, b: Block) -> InstRange {
        self.blocks[b.index()]
    }
    fn block_succs(&self, b: Block) -> &[Block] {
        &self.succs[b.index()]
    }
    fn block_preds(&self, b: Block) -> &[Block] {
        &self.preds[b.index()]
    }
    fn block_params(&self, b: Block) -> &[VReg] {
        &self.params[b.index()]
    }
    fn is_ret(&self, i: Step) -> bool {
        self.kinds[i.index()] == 2
    }
    fn is_branch(&self, i: Step) -> bool {
        self.kinds[i.index()] == 1
    }
    fn branch_blockparams(&self, b: Block, _: Step, _: usize) -> &[VReg] {
        &self.gives[b.index()]
    }
    fn inst_operands(&self, i: Step) -> &[Operand] {
        &self.operands[self.range(i.index())]
    }
    fn inst_clobbers(&self, i: Step) -> PRegSet {
        self.clobbers[i.index()]
    }
    fn num_vregs(&self) -> usize {
        self.values
    }
    fn spillslot_size(&self, _: RegClass) -> usize {
        1
    }
}
impl Flow {
    fn range(&self, i: usize) -> std::ops::Range<usize> {
        (if i == 0 { 0 } else { self.ends[i - 1] as usize })..self.ends[i] as usize
    }
}

/// Where a value is: a register (from 32 on those for floats), or a place in the frame that is still to be numbered.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    Reg(u32),
    Slot(u32),
}
fn at(a: Allocation) -> At {
    match a.as_reg() {
        Some(r) => At::Reg(r.hw_enc() as u32 + if r.class() == RegClass::Int { 0 } else { 32 }),
        None => At::Slot(a.as_stack().map_or(0, |s| s.index() as u32)),
    }
}

#[derive(Default)]
pub struct Plan {
    /// By instruction: its step; the one that jumps from above into this label; the one that takes the result of this
    /// call; that on the way of a branch that is taken, and on the other: or `NEVER`.
    main: Vec<u32>,
    fall: Vec<u32>,
    result: Vec<u32>,
    taken: Vec<u32>,
    other: Vec<u32>,
    /// Nothing gets to this label.
    dead: Vec<bool>,
    /// By step.
    told: Vec<Vec<(Told, At)>>,
    lost: Vec<u64>,
    moves: Vec<(ProgPoint, At, At)>,
    pub slots: u32,
    /// All registers that are written.
    pub used: u64,
    /// Temporaries that are places in the frame: temporary, local, offset.
    frame: Vec<(u32, u32, i32)>,
}

/// In `Cg`: the plan of the fn that is made, and what of it holds for the present instruction.
#[derive(Default)]
pub struct Regs {
    pub plan: Option<Box<Plan>>,
    /// Shall there be one?
    pub wanted: bool,
    /// Is there one? Then nothing is asked of the old allocator.
    pub on: bool,
    /// Where a call has left its result.
    pub from: u32,
    /// Where the result goes.
    pub to: u32,
    /// Registers that hold nothing that somebody needs behind this instruction.
    pub lost: u64,
    /// Where the slots begin in the frame.
    pub base: u32,
}

struct Making<'a, I> {
    c: &'a mut Cg<I>,
    g: &'a G,
    b: &'a Ir<'a>,
    f: Flow,
    p: Plan,
    /// By local: its value now, or `NEVER`.
    now: Vec<u32>,
    /// By temporary: its value; what it stands for.
    temp: Vec<u32>,
    alias: Vec<Alias>,
    class: Vec<RegClass>,
    /// The first operand of the step that is made, and what the operands of all steps are told to: step, operand.
    from: usize,
    told: Vec<(u32, u32, Told)>,
    /// The same for operands without a value.
    loose: Vec<(u32, Told, At)>,
    /// Values that stand for what nobody has set, by class.
    unset: [u32; 2],
    caller: PRegSet,
    failed: bool,
}

/// Instructions `from..to` that run one after the other, and which come next: the target of a jump first.
struct Part {
    from: usize,
    to: usize,
    next: Vec<usize>,
    preds: Vec<usize>,
    /// Locals that somebody reads later, at its start.
    live: Vec<u64>,
    /// The values at its end of the locals that live on.
    out: Vec<(u32, u32)>,
    /// Local and value: where several ways meet, or the way here is not known yet.
    params: Vec<(u32, u32)>,
    done: bool,
    block: usize,
}

fn preg(r: u32) -> PReg {
    if r < 32 {
        PReg::new(r as usize, RegClass::Int)
    } else {
        PReg::new(r as usize - 32, RegClass::Float)
    }
}
fn registers(mut m: u64) -> PRegSet {
    let mut s = PRegSet::empty();
    while m != 0 {
        s.add(preg(m.trailing_zeros()));
        m &= m - 1;
    }
    s
}
/// What `Cg::go` makes nothing of if nobody uses the result.
fn idle(i: &Inst) -> bool {
    i.uses == 0
        && matches!(i.op, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::CAST | op::FCONST | op::UMULH | op::ISVAR
            | op::DISC | op::PICK | op::UN | op::ROR | op::BITS | op::WMUL..=op::GE | op::AND..=op::OR | op::NOT
            | op::WNEG | op::SIZEOF | op::ACONST | op::ACADDR | op::FNADDR | op::THREAD | op::RET2)
}
/// Has it a result? Only then are `CROSS` and `FUSED` in its `x`. (A call: if somebody uses it.)
fn gives(i: &Inst) -> bool {
    matches!(i.op, op::MUL..=op::WNEG | op::CAST | op::LOAD | op::PADD | op::FIELD | op::ELEM | op::ISVAR | op::DISC
        | op::SIZEOF | op::ACONST | op::ACADDR | op::FNADDR | op::FCONST | op::UMULH | op::PICK | op::UN | op::ROR
        | op::BITS | op::ALOAD | op::AXCHG..=op::AMIN | op::ACAS | op::THREAD | op::RET2)
}
fn label(b: &Ir, mut l: u32) -> usize {
    while b.labels[l as usize].alias != 0 {
        l = b.labels[l as usize].alias;
    }
    l as usize
}
/// Calls `f` with each operand that instruction `i` reads.
fn each(b: &Ir, i: usize, mut f: impl FnMut(Ref)) {
    let ins = b.insts[i];
    let m = reads(ins.op);
    if m & 1 != 0 && ins.a != NOREF {
        f(ins.a);
    }
    if m & 2 != 0 && ins.b != NOREF {
        f(ins.b);
    }
    if m & 4 != 0 {
        match ins.op {
            op::COPY | op::FILL => {
                f(b.extra[ins.a as usize]);
                f(b.extra[ins.a as usize + 2]);
            }
            op::ACAS => {
                f(b.extra[ins.b as usize]);
                f(b.extra[ins.b as usize + 1]);
            }
            _ => {
                let e = &b.extra[ins.b as usize..];
                for r in e[1..2 + (e[0] & NARGS) as usize].iter().filter(|r| **r != NOREF) {
                    f(*r);
                }
            }
        }
    }
}
/// The local that `r` is read from.
pub fn local_of(b: &Ir, r: Ref) -> Option<usize> {
    match rk(r) {
        LOC => Some(ri(r)),
        TMP if b.insts[ri(r)].x & CROSS != 0 => Some(cross(b, ri(r))),
        _ => None,
    }
}

/// Cuts the body into parts; nothing if it ends in a way that is not foreseen.
fn parts(b: &Ir) -> Option<Vec<Part>> {
    let n = b.insts.len();
    let mut l: Vec<Part> = vec![];
    let mut of_label = vec![usize::MAX; b.labels.len()];
    let mut i = 0;
    while i < n {
        let from = i;
        if b.insts[i].op == op::LABEL {
            of_label[b.insts[i].a as usize] = l.len();
            i += 1;
        }
        let mut over = false;
        while i < n && b.insts[i].op != op::LABEL {
            let o = b.insts[i].op;
            i += 1;
            if matches!(o, op::BRT | op::BRF) {
                break;
            }
            if matches!(o, op::JMP | op::RET | op::RETG | op::TRAP) {
                over = true;
                break;
            }
        }
        l.push(Part {
            from,
            to: i,
            next: vec![],
            preds: vec![],
            live: vec![],
            out: vec![],
            params: vec![],
            done: false,
            block: usize::MAX,
        });
        while over && i < n && b.insts[i].op != op::LABEL {
            i += 1;
        }
    }
    for p in 0..l.len() {
        let ins = b.insts[l[p].to - 1];
        let to = |r: u32| of_label[label(b, r)];
        let next = match ins.op {
            op::JMP => vec![to(ins.a)],
            op::BRT | op::BRF => vec![to(ins.b), p + 1],
            op::RET | op::RETG | op::TRAP => vec![],
            _ if p + 1 < l.len() => vec![p + 1],
            _ => vec![],
        };
        if next.iter().any(|x| *x >= l.len()) {
            return None;
        }
        l[p].next = next;
    }
    // Only what is reached.
    let mut wait = vec![0];
    let mut seen = vec![false; l.len()];
    while let Some(p) = wait.pop() {
        if !std::mem::replace(&mut seen[p], true) {
            for q in l[p].next.clone() {
                l[q].preds.push(p);
                wait.push(q);
            }
        }
    }
    for (p, seen) in l.iter_mut().zip(&seen) {
        p.done = !seen; // for now: leave it out
    }
    Some(l)
}

impl<I> Making<'_, I>
where
    Cg<I>: Emit,
{
    fn value(&mut self, class: RegClass) -> u32 {
        self.class.push(class);
        self.class.len() as u32 - 1
    }
    fn local_class(&self, l: usize) -> RegClass {
        if self.c.kinds[l] & FL != 0 {
            RegClass::Float
        } else {
            RegClass::Int
        }
    }
    /// The class of the result of instruction `i`.
    fn class_of(&self, i: usize) -> RegClass {
        let ins = self.b.insts[i];
        let float = match ins.op {
            op::EQ..=op::GE
            | op::ISVAR
            | op::DISC
            | op::RET2
            | op::PADD
            | op::FIELD
            | op::ELEM
            | op::THREAD
            | op::SIZEOF
            | op::FNADDR
            | op::ACADDR
            | op::UMULH
            | op::PICK => false,
            op::CALL | op::CALLG => {
                ins.ty != NONE && {
                    let t = self.g.inner(res(self.g, self.b.ltres, ins.ty));
                    mods(t) == 0 && self.g.layout(t).kind & FL != 0
                }
            }
            _ => ins.ty != NONE && self.c.k(self.g, self.b, ins.ty) & FL != 0,
        };
        if float {
            RegClass::Float
        } else {
            RegClass::Int
        }
    }
    fn step(&self) -> u32 {
        self.f.ends.len() as u32
    }
    /// Another operand of the step that is made.
    fn push(&mut self, v: u32, c: OperandConstraint, kind: OperandKind, pos: OperandPos, told: Option<Told>) -> usize {
        let step = self.step();
        let n = self.f.operands.len();
        self.f
            .operands
            .push(Operand::new(VReg::new(v as usize, self.class[v as usize]), c, kind, pos));
        if let Some(t) = told {
            self.told.push((step, n as u32, t));
        }
        n - self.from
    }
    /// The value `v` is read. One that is named twice in a step is one operand, with the stricter of the wishes.
    fn reads(&mut self, v: u32, c: OperandConstraint, pos: OperandPos, told: Told) {
        if v == NEVER {
            // Nobody has set it, as with the payload of what is always `None`: any register will do.
            let float = matches!(told, Told::Local(l) if self.local_class(l as usize) == RegClass::Float);
            let any = At::Reg(if float { Cg::<I>::FA } else { Cg::<I>::A });
            self.loose.push((self.step(), told, any));
            return;
        }
        let step = self.step();
        for n in self.from..self.f.operands.len() {
            let o = self.f.operands[n];
            if o.vreg().vreg() != v as usize || o.kind() != OperandKind::Use {
                continue;
            }
            let c = match (o.constraint(), c) {
                (OperandConstraint::Any, c) => c,
                (c, OperandConstraint::Any | OperandConstraint::Reg) => c,
                (OperandConstraint::Reg, c) => c,
                (a, b) if a == b => a,
                _ => {
                    self.failed = true;
                    c
                }
            };
            let pos = if pos == OperandPos::Late { pos } else { o.pos() };
            self.f.operands[n] = Operand::new(o.vreg(), c, OperandKind::Use, pos);
            self.told.push((step, n as u32, told));
            return;
        }
        self.push(v, c, OperandKind::Use, pos, Some(told));
    }
    /// The step is complete: it destroys `clobbers`.
    fn end(&mut self, kind: u8, clobbers: PRegSet) -> u32 {
        self.f.ends.push(self.f.operands.len() as u32);
        self.f.clobbers.push(clobbers);
        self.f.kinds.push(kind);
        self.from = self.f.operands.len();
        self.step() - 1
    }
    /// The step reads the operand `r`.
    fn uses(&mut self, r: Ref, c: OperandConstraint, pos: OperandPos) {
        let any = |c| {
            if c == OperandConstraint::Any {
                OperandConstraint::Reg
            } else {
                c
            }
        };
        if let Some(l) = local_of(self.b, r) {
            // Also a temporary that waits in a local.
            return self.reads(self.now[l], c, pos, Told::Local(l as u32));
        }
        if rk(r) != TMP {
            return;
        }
        let t = ri(r);
        match self.alias[t] {
            Alias::No => self.reads(self.temp[t], c, pos, Told::Temp(t as u32)),
            Alias::Plus(v, off) => self.reads(v, any(c), pos, Told::Address(t as u32, off)),
            Alias::Frame(..) => {}
            Alias::Scaled => {
                let ins = self.b.insts[t];
                let size = self.g.layout(res(self.g, self.b.ltres, ins.ty)).size;
                match self.address(ins.a) {
                    Some(Alias::Plus(v, off)) => {
                        self.reads(v, OperandConstraint::Reg, pos, Told::Address(t as u32, off))
                    }
                    Some(Alias::Frame(l, off)) => self.p.frame.push((t as u32, l, off)),
                    _ => self.failed = true,
                }
                let v = match local_of(self.b, ins.b) {
                    Some(l) => self.now[l],
                    None => self.temp[ri(ins.b)],
                };
                self.reads(v, OperandConstraint::Reg, pos, Told::Index(size.trailing_zeros()));
            }
        }
    }
    /// What the address `r` is made of, if it needs no instruction.
    fn address(&self, r: Ref) -> Option<Alias> {
        if rk(r) == ADDR {
            return Some(Alias::Frame(ri(r) as u32, 0));
        }
        let v = match local_of(self.b, r) {
            Some(l) => self.now[l],
            None if rk(r) == TMP => match self.alias[ri(r)] {
                Alias::No => self.temp[ri(r)],
                Alias::Scaled => return None,
                a => return Some(a),
            },
            None => return None,
        };
        (v != NEVER && self.class[v as usize] == RegClass::Int).then_some(Alias::Plus(v, 0))
    }
    /// The result of instruction `i` is a new value, of the local that it waits in if there is one.
    fn makes(&mut self, i: usize, c: OperandConstraint) {
        let v = self.value(self.class_of(i));
        self.push(v, c, OperandKind::Def, OperandPos::Late, Some(Told::Result));
        self.gets(i, v);
    }
    fn gets(&mut self, i: usize, v: u32) {
        if self.b.insts[i].x & CROSS != 0 {
            let l = cross(self.b, i);
            if self.local_class(l) != self.class[v as usize] {
                self.failed = true;
            }
            self.now[l] = v;
        } else {
            self.temp[i] = v;
        }
    }
    fn sets(&mut self, l: usize, r: Ref) {
        let v = match local_of(self.b, r) {
            Some(m) => self.now[m],
            None if rk(r) == TMP && matches!(self.alias[ri(r)], Alias::No) => self.temp[ri(r)],
            None => NEVER,
        };
        if v != NEVER && self.class[v as usize] == self.local_class(l) {
            self.now[l] = v;
            return;
        }
        if v == NEVER && local_of(self.b, r).is_some() {
            self.now[l] = NEVER;
            return;
        }
        self.uses(r, OperandConstraint::Reg, OperandPos::Early);
        let v = self.value(self.local_class(l));
        self.push(v, OperandConstraint::Reg, OperandKind::Def, OperandPos::Late, Some(Told::Result));
        self.now[l] = v;
    }

    fn calls(&mut self, i: usize) {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let x = ins.b as usize;
        let how = b.extra[x];
        // What is read after the arguments are where they belong must not be in a register of theirs.
        let late = how & (SIMDC | CCALL) != 0
            || if ins.a & GENF == 0 {
                let t = g.called(ins.a);
                t.is_virtual() || t.in_struct()
            } else if b.gcalls[(ins.a & !GENF) as usize].0.wrapping_sub(FCALL) <= FPTR - FCALL {
                true
            } else {
                let t = self.c.gcallee(g, b, ins.a);
                t.is_virtual() || t.in_struct()
            };
        let n = (how & NARGS) as usize;
        if b.extra[x + 1] != NOREF {
            self.uses(b.extra[x + 1], OperandConstraint::Any, OperandPos::Late);
        }
        for r in &b.extra[x + 2..][..n] {
            self.uses(*r, OperandConstraint::Any, if late { OperandPos::Late } else { OperandPos::Early });
        }
    }

    /// The conditional `SET`s from `i` on, a `WHEN`: the instruction behind them.
    fn chooses(&mut self, i: usize) -> usize {
        let b = self.b;
        let mut j = i + 1;
        while b.insts.get(j).is_some_and(|x| x.op == op::SET && x.x != 0) {
            j += 1;
        }
        let mut set: Vec<usize> = b.insts[i + 1..j].iter().map(|x| x.a as usize).collect();
        set.sort_unstable();
        set.dedup();
        // In the register of the result is the old value until it is set, so who names one of these reads it there.
        let here = |r: Ref| local_of(b, r).is_some_and(|l| set.contains(&l));
        self.tested(b.insts[i].a, OperandPos::Early, &here);
        let pos = if j == i + 2 {
            OperandPos::Early
        } else {
            OperandPos::Late
        };
        for x in &b.insts[i + 1..j] {
            if !here(x.b) {
                self.uses(x.b, OperandConstraint::Reg, pos);
            }
        }
        let mut made = vec![];
        for &l in &set {
            if self.local_class(l) == RegClass::Float {
                self.failed = true;
            }
            let old = self.now[l];
            let v = self.value(self.local_class(l));
            let c = if old == NEVER || self.class[old as usize] != self.class[v as usize] {
                OperandConstraint::Reg
            } else {
                OperandConstraint::Reuse(self.push(
                    old,
                    OperandConstraint::Reg,
                    OperandKind::Use,
                    OperandPos::Early,
                    None,
                ))
            };
            made.push((l, v, c));
        }
        for (l, v, c) in made {
            self.push(v, c, OperandKind::Def, OperandPos::Late, Some(Told::Local(l as u32)));
            self.now[l] = v;
        }
        j
    }
    /// A condition is read: what is compared, if that happens only here.
    fn tested(&mut self, a: Ref, pos: OperandPos, not: &dyn Fn(Ref) -> bool) {
        let b = self.b;
        if rk(a) == TMP && b.insts[ri(a)].x == FUSED {
            let mut l = vec![];
            each(b, ri(a), |r| l.push(r));
            for r in l.into_iter().filter(|r| !not(*r)) {
                self.uses(r, OperandConstraint::Reg, pos);
            }
        } else if !not(a) {
            self.uses(a, OperandConstraint::Reg, pos);
        }
    }

    /// Makes the step of instruction `i`; the next one to look at.
    fn instruction(&mut self, i: usize) -> usize {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let none = PRegSet::empty();
        // Of a store the same bits are its offset.
        let valued = gives(&ins) || matches!(ins.op, op::CALL | op::CALLG);
        if ins.x == FUSED && valued || idle(&ins) {
            return i + 1;
        }
        let plain = ins.x & CROSS == 0 || !valued;
        match ins.op {
            op::NOP | op::INITP | op::MOVEP | op::VARP => return i + 1,
            op::SET => {
                self.sets(ins.a as usize, ins.b);
                if self.f.operands.len() != self.from {
                    self.p.main[i] = self.end(0, none);
                }
                return i + 1;
            }
            op::WHEN => {
                let j = self.chooses(i);
                self.p.main[i] = self.end(0, none);
                return j;
            }
            op::PADD | op::FIELD | op::ELEM if plain => {
                let size = |g: &G| g.layout(res(g, b.ltres, ins.ty)).size;
                let off = match ins.op {
                    op::PADD => Some(ins.b as i32 as i64),
                    op::FIELD => Some(g.field_off(res(g, b.ltres, ins.ty), ins.b) as i64),
                    _ => b
                        .cval(ins.b)
                        .map(|c| c.wrapping_mul(size(g) as i64))
                        .filter(|o| (0..1 << 30).contains(o)),
                };
                if let Some(off) = off {
                    let sum = |o: i32| i32::try_from(o as i64 + off).ok();
                    self.alias[i] = match self.address(ins.a) {
                        Some(Alias::Plus(v, o)) => sum(o).map_or(Alias::No, |o| Alias::Plus(v, o)),
                        Some(Alias::Frame(l, o)) => sum(o).map_or(Alias::No, |o| {
                            self.p.frame.push((i as u32, l, o));
                            Alias::Frame(l, o)
                        }),
                        _ => Alias::No,
                    };
                    if !matches!(self.alias[i], Alias::No) {
                        return i + 1;
                    }
                } else if ins.uses == 1
                    && matches!(size(g), 1 | 2 | 4 | 8)
                    && self.c.modes
                    && b.insts.get(i + 1).is_some_and(|n| {
                        n.a == mk(TMP, i as u32) && matches!(n.op, op::LOAD if n.uses != 0)
                            || n.op == op::STORE && n.a == mk(TMP, i as u32) && n.b != n.a
                    })
                    && self.address(ins.a).is_some()
                    && match local_of(b, ins.b) {
                        Some(l) => self.now[l] != NEVER,
                        None => rk(ins.b) == TMP && matches!(self.alias[ri(ins.b)], Alias::No),
                    }
                {
                    self.alias[i] = Alias::Scaled;
                    return i + 1;
                }
            }
            _ => {}
        }
        match ins.op {
            op::CALL | op::CALLG => {
                self.calls(i);
                self.p.main[i] = self.end(0, self.caller);
                let used = ins.uses != 0 || !plain;
                if used && b.extra[ins.b as usize] & GRET == 0 {
                    self.makes(i, OperandConstraint::Reg);
                    self.p.result[i] = self.end(0, none);
                }
                return i + 1;
            }
            op::DROP => {
                each(b, i, |r| {
                    if rk(r) != ADDR {
                        self.uses(r, OperandConstraint::Any, OperandPos::Late)
                    }
                });
                self.p.main[i] = self.end(0, self.caller);
                return i + 1;
            }
            op::BRT | op::BRF => {
                self.tested(ins.a, OperandPos::Early, &|_| false);
                self.p.main[i] = self.end(1, none);
                return i + 1;
            }
            op::YIELD => self.failed = true,
            _ => {}
        }
        let o = if b.nochk(g) { wraps(ins.op) } else { ins.op };
        let two = self.c.two_address(o, self.class_of(i) == RegClass::Float);
        let shift = matches!(ins.op, op::SHL | op::SHR) && b.cval(ins.b).is_none();
        let kind = match ins.op {
            op::JMP => 1,
            op::RET | op::RETG | op::TRAP => 2,
            _ => 0,
        };
        let reg = if ins.op == op::RET {
            OperandConstraint::Any
        } else {
            OperandConstraint::Reg
        };
        let mut l = vec![];
        each(b, i, |r| l.push(r));
        for (n, r) in l.into_iter().enumerate() {
            let c = match self.c.shift_register() {
                Some(cl) if shift && n == 1 => OperandConstraint::FixedReg(preg(cl)),
                _ => reg,
            };
            self.uses(r, c, OperandPos::Early);
        }
        if gives(&ins) && !(ins.uses == 0 && plain && ins.op == op::RET2) {
            // The first operand is overwritten, if it is a value of its own.
            let own = self.from < self.f.operands.len() && {
                let o = self.f.operands[self.from];
                let first = match local_of(b, ins.a) {
                    Some(l) => self.now[l],
                    None if rk(ins.a) == TMP && matches!(self.alias[ri(ins.a)], Alias::No) => self.temp[ri(ins.a)],
                    None => NEVER,
                };
                first != NEVER
                    && o.vreg().vreg() == first as usize
                    && o.constraint() == OperandConstraint::Reg
                    && self.class[first as usize] == self.class_of(i)
            };
            let c = if two && own {
                OperandConstraint::Reuse(0)
            } else {
                OperandConstraint::Reg
            };
            self.makes(i, c);
        }
        let lost = self.c.destroys(o);
        self.p.main[i] = self.end(kind, registers(lost));
        i + 1
    }

    /// The step before all: the registers and places that parameters come in.
    fn entry(&mut self, live: &dyn Fn(usize) -> bool) {
        let b = self.b;
        for (i, _) in b.params.iter().enumerate().take(Cg::<I>::NARG) {
            // An integer in this register, though a float may come in it.
            let p = b.params[i];
            let own = p >> 30 == PM_REG && self.local_class(p as usize) == RegClass::Int && live(p as usize);
            let v = self.value(RegClass::Int);
            let told = own.then_some(Told::Local(p));
            let at = OperandConstraint::FixedReg(preg(Cg::<I>::arg(i)));
            self.push(v, at, OperandKind::Def, OperandPos::Late, told);
            if own {
                self.now[p as usize] = v;
            }
        }
        let own = |n: usize| (n >= Cg::<I>::NARG) as usize;
        let mut others: Vec<usize> = vec![];
        for (i, &p) in b.params.iter().enumerate() {
            let l = p as usize;
            if p >> 30 == PM_REG && live(l) && (own(i) == 1 || self.local_class(l) == RegClass::Float) {
                others.push(l);
            }
        }
        if b.sret != NOREF && rk(b.sret) == LOC && live(ri(b.sret)) {
            others.push(ri(b.sret));
        }
        for l in others {
            let v = self.value(self.local_class(l));
            self.push(v, OperandConstraint::Reg, OperandKind::Def, OperandPos::Late, Some(Told::Local(l as u32)));
            self.now[l] = v;
        }
        for (n, class) in [RegClass::Int, RegClass::Float].into_iter().enumerate() {
            self.unset[n] = self.value(class);
            self.push(self.unset[n], OperandConstraint::Any, OperandKind::Def, OperandPos::Late, None);
        }
        self.end(0, PRegSet::empty());
    }
}

/// `REGS_SAY` in the environment: says how many fns have no plan, and why.
static SAY: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("REGS_SAY").is_some());
fn no(why: u32) -> Option<Box<Plan>> {
    if *SAY {
        eprintln!("regs: no plan, {why}");
    }
    None
}
/// The plan for `b`, whose memory `homes` has laid out. `free`: registers that may be used; `keep`: those of them that
/// calls leave alone.
pub fn plan<I>(c: &mut Cg<I>, g: &G, b: &Ir, free: u64, keep: u64) -> Option<Box<Plan>>
where
    Cg<I>: Emit,
{
    let n = b.insts.len();
    let named = |r: Ref| r != NOREF && matches!(rk(r), LOC | TMP);
    if n > LONGEST || b.cabi || b.win || b.stop != 0 || !b.hops.is_empty() || b.nodes.iter().any(|n| named(n.p)) {
        return no(1);
    }
    let Some(mut l) = parts(b) else { return no(0) };
    // Locals in registers.
    let nl = b.locals.len();
    let own: Vec<bool> = c.home.iter().map(|h| *h == i32::MAX).collect();
    let words = nl.div_ceil(64);
    let mut m = Making {
        g,
        b,
        f: Flow::default(),
        p: Plan {
            main: vec![NEVER; n],
            fall: vec![NEVER; n + 1],
            result: vec![NEVER; n],
            taken: vec![NEVER; n],
            other: vec![NEVER; n],
            dead: vec![false; n],
            ..Default::default()
        },
        now: vec![NEVER; nl],
        temp: vec![NEVER; n],
        alias: vec![Alias::No; n],
        class: vec![],
        from: 0,
        told: vec![],
        loose: vec![],
        unset: [NEVER; 2],
        caller: registers(free & !keep),
        failed: false,
        c,
    };
    // Who is read later: per part what is read before it is set, and what is set.
    let mut first = vec![vec![0u64; words]; l.len()];
    let mut set = vec![vec![0u64; words]; l.len()];
    for (k, p) in l.iter().enumerate().filter(|p| !p.1.done) {
        for i in p.from..p.to {
            let ins = b.insts[i];
            let mut read = |r: usize, set: &[u64]| {
                if set[r / 64] >> (r % 64) & 1 == 0 {
                    first[k][r / 64] |= 1 << (r % 64);
                }
            };
            each(b, i, |r| {
                if let Some(x) = local_of(b, r) {
                    read(x, &set[k]);
                }
            });
            let to = if ins.op == op::SET {
                if ins.x != 0 {
                    // Perhaps not set.
                    read(ins.a as usize, &set[k]);
                }
                Some(ins.a as usize)
            } else if ins.x & CROSS != 0 && (gives(&ins) || matches!(ins.op, op::CALL | op::CALLG)) {
                Some(cross(b, i))
            } else {
                None
            };
            if let Some(x) = to {
                set[k][x / 64] |= 1 << (x % 64);
            }
        }
    }
    for (p, f) in l.iter_mut().zip(&first) {
        p.live = f.clone();
    }
    loop {
        let mut changed = false;
        for k in (0..l.len()).rev().filter(|k| !l[*k].done).collect::<Vec<_>>() {
            for q in l[k].next.clone() {
                for w in 0..words {
                    let new = l[q].live[w] & !set[k][w] & !l[k].live[w];
                    changed |= new != 0;
                    l[k].live[w] |= new;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let has = |s: &[u64], x: usize| s[x / 64] >> (x % 64) & 1 != 0;
    let bits = |s: &[u64]| -> Vec<usize> { (0..nl).filter(|x| has(s, *x)).collect() };

    // The steps, part by part.
    let mut goes: Vec<(usize, usize, usize)> = vec![]; // block that only jumps, from part, to part
    let left: Vec<bool> = l.iter().map(|p| p.done).collect();
    for p in &mut l {
        p.done = false;
    }
    let mut begin = 0;
    for k in 0..l.len() {
        if left[k] {
            m.p.dead[l[k].from] = true;
            continue;
        }
        l[k].block = m.f.blocks.len();
        if k == 0 {
            let live = l[0].live.clone();
            m.entry(&|x| has(&live, x));
            if b.insts[0].op == op::LABEL {
                // Ways lead back here: the entry is a block of its own.
                m.p.fall[0] = m.end(1, PRegSet::empty());
                m.f.blocks.push(InstRange::new(Step::new(begin), Step::new(m.step() as usize)));
                begin = m.step() as usize;
                l[0].block = 1;
                if !l[0].preds.is_empty() {
                    return no(2);
                }
            }
        } else {
            for x in &mut m.now {
                *x = NEVER;
            }
            if let [q] = l[k].preds[..] {
                if l[q].done {
                    for &(x, v) in &l[q].out {
                        m.now[x as usize] = v;
                    }
                }
            }
            if l[k].preds.len() != 1 || !l[l[k].preds[0]].done {
                for x in bits(&l[k].live).into_iter().filter(|x| own[*x]) {
                    let v = m.value(m.local_class(x));
                    m.now[x] = v;
                    l[k].params.push((x as u32, v));
                }
            }
        }
        let mut i = l[k].from;
        if b.insts[i].op == op::LABEL {
            m.p.main[i] = m.end(0, PRegSet::empty());
            i += 1;
        }
        while i < l[k].to {
            i = m.instruction(i);
            if m.failed {
                return no(3);
            }
        }
        let last = b.insts[l[k].to - 1].op;
        if !matches!(last, op::JMP | op::BRT | op::BRF | op::RET | op::RETG | op::TRAP) {
            let end = l[k].next.is_empty();
            m.p.fall[l[k].to] = m.end(if end { 2 } else { 1 }, PRegSet::empty());
        }
        m.f.blocks.push(InstRange::new(Step::new(begin), Step::new(m.step() as usize)));
        begin = m.step() as usize;
        if matches!(last, op::BRT | op::BRF) {
            for (n, q) in l[k].next.clone().into_iter().enumerate() {
                let s = m.end(1, PRegSet::empty());
                *(if n == 0 {
                    &mut m.p.taken[l[k].to - 1]
                } else {
                    &mut m.p.other[l[k].to - 1]
                }) = s;
                goes.push((m.f.blocks.len(), k, q));
                m.f.blocks.push(InstRange::new(Step::new(begin), Step::new(m.step() as usize)));
                begin = m.step() as usize;
            }
        }
        let mut out: Vec<usize> = l[k].next.iter().flat_map(|q| bits(&l[*q].live)).collect();
        out.sort_unstable();
        out.dedup();
        l[k].out = out.into_iter().filter(|x| own[*x]).map(|x| (x as u32, m.now[x])).collect();
        l[k].done = true;
    }

    // Parameters that are the same on all ways are no parameters.
    let mut same: Vec<u32> = (0..m.class.len() as u32).collect();
    fn find(same: &mut [u32], mut v: u32) -> u32 {
        while same[v as usize] != v {
            same[v as usize] = same[same[v as usize] as usize];
            v = same[v as usize];
        }
        v
    }
    let given = |l: &[Part], q: usize, x: u32| l[q].out.iter().find(|o| o.0 == x).map_or(NEVER, |o| o.1);
    loop {
        let mut changed = false;
        for k in 0..l.len() {
            let mut params = std::mem::take(&mut l[k].params);
            params.retain(|&(x, v)| {
                let mut one = NEVER;
                for &q in &l[k].preds {
                    let mut w = given(&l, q, x);
                    if w == NEVER {
                        // Not set on this way, so nobody reads it who came by it.
                        continue;
                    }
                    w = find(&mut same, w);
                    if w == v || w == one {
                        continue;
                    }
                    if one != NEVER {
                        return true;
                    }
                    one = w;
                }
                if one == NEVER || m.class[one as usize] != m.class[v as usize] {
                    return true;
                }
                // It may only take the place of one that is set before on every way; a way without it is none.
                if l[k].preds.iter().any(|&q| given(&l, q, x) == NEVER) {
                    return true;
                }
                same[v as usize] = one;
                changed = true;
                false
            });
            l[k].params = params;
        }
        if !changed {
            break;
        }
    }
    for o in &mut m.f.operands {
        let v = find(&mut same, o.vreg().vreg() as u32);
        *o = Operand::new(VReg::new(v as usize, o.class()), o.constraint(), o.kind(), o.pos());
    }

    let blocks = m.f.blocks.len();
    m.f.succs = vec![vec![]; blocks];
    m.f.preds = vec![vec![]; blocks];
    m.f.params = vec![vec![]; blocks];
    m.f.gives = vec![vec![]; blocks];
    let link = |m: &mut Making<I>, same: &mut [u32], from: usize, k: usize, q: usize, l: &[Part]| {
        let to = l[q].block;
        m.f.succs[from].push(Block::new(to));
        m.f.preds[to].push(Block::new(from));
        for &(x, v) in &l[q].params {
            let w = given(l, k, x);
            if w == NEVER {
                let class = m.class[v as usize];
                m.f.gives[from].push(VReg::new(m.unset[(class == RegClass::Float) as usize] as usize, class));
            } else {
                let w = find(same, w);
                m.f.gives[from].push(VReg::new(w as usize, m.class[w as usize]));
            }
        }
    };
    if l[0].block == 1 {
        m.f.succs[0].push(Block::new(1));
        m.f.preds[1].push(Block::new(0));
    }
    for k in 0..l.len() {
        if l[k].block == usize::MAX {
            continue;
        }
        let last = b.insts[l[k].to - 1].op;
        if matches!(last, op::BRT | op::BRF) {
            continue;
        }
        for q in l[k].next.clone() {
            link(&mut m, &mut same, l[k].block, k, q, &l);
        }
    }
    for &(block, k, q) in &goes {
        m.f.succs[l[k].block].push(Block::new(block));
        m.f.preds[block].push(Block::new(l[k].block));
        link(&mut m, &mut same, block, k, q, &l);
    }
    for p in l.iter().filter(|p| p.block != usize::MAX) {
        m.f.params[p.block] = p
            .params
            .iter()
            .map(|x| VReg::new(x.1 as usize, m.class[x.1 as usize]))
            .collect();
    }
    m.f.values = m.class.len();

    let int = |m: u64| registers(m & 0xffff_ffff);
    let float = |m: u64| registers(m & !0xffff_ffff);
    let env = MachineEnv {
        preferred_regs_by_class: [int(free & !keep), float(free & !keep), PRegSet::empty()],
        non_preferred_regs_by_class: [int(free & keep), float(free & keep), PRegSet::empty()],
        scratch_by_class: [Some(preg(Cg::<I>::B)), Some(preg(Cg::<I>::FB)), None],
        fixed_stack_slots: vec![],
    };
    let options = RegallocOptions { verbose_log: false, validate_ssa: *crate::verify::ON, algorithm: Algorithm::Ion };
    let out = match regalloc2::run(&m.f, &env, &options) {
        Ok(out) => out,
        Err(e) => {
            if *crate::verify::ON {
                panic!("regs: {e:?}");
            }
            return no(4);
        }
    };
    let mut p = m.p;
    p.told = vec![vec![]; m.f.ends.len()];
    for (step, operand, told) in m.told {
        p.told[step as usize].push((told, at(out.allocs[operand as usize])));
    }
    for (step, told, at) in m.loose {
        p.told[step as usize].push((told, at));
    }
    p.lost =
        m.f.clobbers
            .iter()
            .map(|c| {
                c.into_iter()
                    .fold(0, |s, r| s | 1u64 << (r.hw_enc() + if r.class() == RegClass::Int { 0 } else { 32 }))
            })
            .collect();
    p.moves = out
        .edits
        .iter()
        .map(|(at_, e)| {
            let Edit::Move { from, to } = e;
            (*at_, at(*from), at(*to))
        })
        .collect();
    p.slots = out.num_spillslots as u32;
    p.used = out
        .allocs
        .iter()
        .map(|a| at(*a))
        .chain(p.moves.iter().flat_map(|m| [m.1, m.2]))
        .fold(0, |s, a| if let At::Reg(r) = a { s | 1 << r } else { s });
    if *SAY {
        eprintln!(
            "regs: {} instructions, {} moves, {} slots, {} values",
            b.insts.len(),
            p.moves.len(),
            p.slots,
            m.f.values
        );
    }
    Some(Box::new(p))
}

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    fn move_value(&mut self, from: At, to: At) {
        let slot = |s: &Self, n: u32| (s.regs.base + 8 * n) as i32;
        match (from, to) {
            (At::Reg(s), At::Reg(d)) => self.mov(d, s),
            (At::Reg(s), At::Slot(n)) => {
                let off = slot(self, n);
                self.mem(true, KPTR, s, Self::SP, off);
            }
            (At::Slot(n), At::Reg(d)) => {
                let off = slot(self, n);
                self.mem(false, KPTR, d, Self::SP, off);
            }
            (At::Slot(_), At::Slot(_)) => unreachable!("regalloc2 has a register for that"),
        }
    }
    fn has_moves(&self, p: ProgPoint) -> bool {
        let l = &self.regs.plan.as_ref().unwrap().moves;
        l.binary_search_by(|m| m.0.cmp(&p)).is_ok()
    }
    fn moves_at(&mut self, p: ProgPoint) {
        let l = &self.regs.plan.as_ref().unwrap().moves;
        let mut n = l.partition_point(|m| m.0 < p);
        while let Some(&(at, from, to)) = self.regs.plan.as_ref().unwrap().moves.get(n).filter(|m| m.0 == p) {
            let _ = at;
            self.move_value(from, to);
            n += 1;
        }
    }
    /// Before step `s`: the moves, and where its operands are.
    fn begin_step(&mut self, s: u32) {
        self.moves_at(ProgPoint::before(Step::new(s as usize)));
        let plan = self.regs.plan.take().unwrap();
        let base = self.regs.base;
        self.regs.lost = plan.lost[s as usize];
        self.free = self.regs.lost;
        for &(told, at) in &plan.told[s as usize] {
            let slot = |n: u32| (base + 8 * n) as i32;
            match (told, at) {
                (Told::Local(l), At::Reg(r)) => self.home[l as usize] = r as i32,
                (Told::Local(l), At::Slot(n)) => self.home[l as usize] = !slot(n),
                (Told::Temp(t), At::Reg(r)) => {
                    self.loc[t as usize] = Loc { k: Lk::Reg, own: false, r: r as u8, off: 0 };
                }
                (Told::Temp(t), At::Slot(n)) => {
                    self.loc[t as usize] = Loc { k: Lk::Slot, own: false, r: 0, off: slot(n) };
                }
                (Told::Address(t, off), At::Reg(r)) => {
                    self.loc[t as usize] = Loc { k: Lk::Addr, own: false, r: r as u8, off };
                }
                (Told::Index(shift), At::Reg(r)) => self.ix = Some((r, shift)),
                (Told::Result, At::Reg(r)) => self.regs.to = r,
                _ => unreachable!("asked for a register"),
            }
        }
        self.regs.plan = Some(plan);
    }
    fn end_step(&mut self, s: u32) {
        self.moves_at(ProgPoint::after(Step::new(s as usize)));
    }
    /// Addresses in the frame are the same all the time.
    pub fn frame_addresses(&mut self) {
        let plan = self.regs.plan.take().unwrap();
        for &(t, l, off) in &plan.frame {
            self.loc[t as usize] =
                Loc { k: Lk::Addr, own: false, r: Self::SP as u8, off: !self.home[l as usize] + off };
        }
        self.regs.plan = Some(plan);
    }
    /// Before the code of the fn: the parameters.
    pub fn first_step(&mut self, g: &G, b: &Ir) {
        self.begin_step(0);
        self.params(g, b);
        self.end_step(0);
    }
    fn the(&self, of: impl Fn(&Plan) -> u32) -> Option<u32> {
        Some(of(self.regs.plan.as_ref()?)).filter(|s| *s != NEVER)
    }
    /// Before the label at `i`; false: nothing gets there.
    pub fn into_label(&mut self, i: usize) -> bool {
        if self.regs.plan.as_ref().unwrap().dead[i] {
            return false;
        }
        self.fall(i);
        true
    }
    /// The way from above into the label at `i`, or out at the end.
    pub fn fall(&mut self, i: usize) {
        if let Some(s) = self.the(|p| p.fall[i]) {
            self.begin_step(s);
        }
    }
    pub fn before(&mut self, i: usize) -> bool {
        let s = self.the(|p| p.main[i]);
        if let Some(s) = s {
            self.begin_step(s);
        }
        s.is_some()
    }
    /// Behind instruction `i`, and where it is a call: its result is taken from register `from`.
    pub fn behind(&mut self, i: usize, from: u32) {
        if let Some(s) = self.the(|p| p.main[i]) {
            self.end_step(s);
        }
        if let Some(s) = self.the(|p| p.result[i]) {
            self.begin_step(s);
            let to = self.regs.to;
            self.mov(to, from);
            self.end_step(s);
        }
    }
    /// The branch at `i`, with what has to move on either way.
    pub fn branch_both(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let (taken, other) = (self.the(|p| p.taken[i]).unwrap(), self.the(|p| p.other[i]).unwrap());
        if self.has_moves(ProgPoint::before(Step::new(taken as usize))) {
            // The other way round, over the moves and a jump.
            let over = self.labpos.len() as u32;
            self.labpos.push(u32::MAX);
            let not = if ins.op == op::BRT { op::BRF } else { op::BRT };
            self.branch(g, b, Inst { op: not, b: over, ..ins });
            self.moves_at(ProgPoint::before(Step::new(taken as usize)));
            self.jump(b, ins.b);
            self.labpos[over as usize] = self.code.n as u32;
        } else {
            self.branch(g, b, ins);
        }
        self.moves_at(ProgPoint::before(Step::new(other as usize)));
    }
}

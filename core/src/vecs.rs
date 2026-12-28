//! Values of vector types in registers, with the optimisation `vectors`.
//!  To all passes a vector is an aggregate: its local has a place in the frame, and an operation (a call with `SIMDC`)
//! gets addresses. Here, just before code is made of a fn, those locals whose address goes nowhere else get a register
//! besides that place. Operations and whole copies then use the register. What needs the value in memory, a load of a
//! part or a call that code is made of after all, finds it there: it is written before (`Step::out`), and read again
//! after a write (`Step::back`). So any instruction may stay as it is.
use crate::{
    cg::{Cg, Emit},
    glob::*,
    ir::*,
};

/// More than the first 64 of a fn, by how often they are used, stay in memory.
const MOST: usize = 64;

/// What instruction `at` asks of memory: sets of candidates.
#[derive(Clone, Copy)]
pub struct Step {
    pub at: u32,
    pub out: u64,
    pub back: u64,
}

#[derive(Default)]
pub struct Vecs {
    /// By local: its register, or `NONE`; empty if none has one.
    pub of: Vec<u32>,
    /// By candidate: local, register, bytes.
    pub all: Vec<(u32, u32, u32)>,
    pub steps: Vec<Step>,
    /// Instructions that are calls, or may turn out to be, and what lives on behind them.
    pub calls: Vec<(u32, u64)>,
    /// The fn has calls of AVX, and these say where; else they are empty.
    pub avx: bool,
    /// By instruction: `SAFE`, `DIRTY` and `CLEAN`.
    pub points: Vec<u8>,
}
/// Here the processor surely has AVX: on each way to this place it was used already, or it will be whatever comes. The
/// fn itself need not say that it needs AVX. It may have taken in the body of one that does, behind a question whether
/// the processor has it; before that nothing of ours may be AVX.
pub const SAFE: u8 = 1;
/// The high halves of its registers may be in use: then it is `SAFE` as well.
pub const DIRTY: u8 = 2;
/// They have to be tidied up before this instruction, or on the way from the one above into this label: behind the next
/// label nobody knows whether there is AVX.
pub const CLEAN: u8 = 4;
/// May the program end or go elsewhere at this instruction?
fn may_leave(o: Op) -> bool {
    match o.row().does {
        op::Does::Checks | op::Does::Calls | op::Does::Returns | op::Does::Stops => true,
        // These don't, but were never taken for harmless.
        op::Does::Evaluates | op::Does::Copies | op::Does::Syncs | op::Does::Early => true,
        op::Does::Computes => o == op::THREAD,
        op::Does::Writes => o == op::DSET,
        op::Does::Little | op::Does::Loads | op::Does::Sets | op::Does::Leads | op::Does::Says => false,
    }
}
fn is_op(b: &Ir, i: &Inst) -> bool {
    matches!(i.op(), op::CALL | op::CALLG) && b.extra[i.b as usize] & SIMDC != 0
}
/// Which instructions of a body are AVX.
struct Uses<'a> {
    /// The program is only for processors that have it.
    certain: bool,
    /// Is this one that needs it, so that the processor has it where the program comes here?
    needs: &'a dyn Fn(&Inst) -> bool,
    /// Is this one made with registers of 32 bytes, if the processor surely has them?
    takes: &'a dyn Fn(&Inst) -> bool,
}
/// `Vecs::points` for `b`.
///  What holds behind it: the high halves are in use only where AVX is certain, and there all that has to do with
/// vectors is in the form of AVX (`Cg::vex`). So the old form never meets them, for which a processor may take 100
/// cycles: docs/research/cpu-costs.md. tests/forms.py looks for it in finished code.
fn points(b: &Ir, uses: &Uses, out: &mut Vec<u8>) {
    out.clear();
    out.resize(b.insts.len(), 0);
    certain_before(b, uses, out);
    certain_later(b, uses, out);
    in_use(b, uses, out);
}
/// Forwards: where it was used already on all ways. A label has that until a way without it is found.
fn certain_before(b: &Ir, uses: &Uses, out: &mut [u8]) {
    let mut at = vec![true; b.labels.len()];
    loop {
        let mut changed = false;
        // Is there a way here from above, and was it used on it?
        let mut now = Some(uses.certain);
        let mut go = |l: usize, now: bool| {
            changed |= at[l] && !now;
            at[l] &= now;
            at[l]
        };
        for (ins, out) in b.insts.iter().zip(&mut *out) {
            if ins.op() == op::LABEL {
                now = Some(go(label(b, ins.a), now.unwrap_or(true)));
            }
            let Some(used) = &mut now else { continue };
            *out = if *used { SAFE } else { 0 };
            match ins.op() {
                op::JMP => {
                    go(label(b, ins.a), *used);
                    now = None;
                }
                op::BRT | op::BRF => {
                    go(label(b, ins.b), *used);
                }
                op::RET | op::RETG | op::TRAP => now = None,
                _ => *used |= (uses.needs)(ins),
            }
        }
        if !changed {
            break;
        }
    }
}
/// Backwards: will it be used, whatever comes? A label has it as soon as that is shown.
fn certain_later(b: &Ir, uses: &Uses, out: &mut [u8]) {
    let mut at = vec![false; b.labels.len()];
    loop {
        let (mut will, mut changed) = (false, false);
        for (ins, out) in b.insts.iter().zip(&mut *out).rev() {
            match ins.op() {
                op::JMP => will = at[label(b, ins.a)],
                op::BRT | op::BRF => will &= at[label(b, ins.b)],
                _ if (uses.needs)(ins) => will = true,
                op::LABEL => {
                    let l = label(b, ins.a);
                    changed |= will && !at[l];
                    at[l] |= will;
                }
                o if may_leave(o) => will = false,
                _ => {}
            }
            if will {
                *out |= SAFE;
            }
        }
        if !changed {
            break;
        }
    }
}
/// Where the high halves may be in use. Who comes with that to a label where AVX is not certain tidies up first.
fn in_use(b: &Ir, uses: &Uses, out: &mut [u8]) {
    let mut certain = vec![false; b.labels.len()];
    for (ins, out) in b.insts.iter().zip(&*out).filter(|x| x.0.op() == op::LABEL) {
        certain[label(b, ins.a)] = out & SAFE != 0;
    }
    let mut dirty = vec![false; b.labels.len()];
    loop {
        let (mut now, mut changed) = (Some(false), false);
        for (ins, out) in b.insts.iter().zip(&mut *out) {
            let to = match ins.op() {
                op::LABEL | op::JMP => Some(label(b, ins.a)),
                op::BRT | op::BRF => Some(label(b, ins.b)),
                _ => None,
            };
            if let (Some(l), Some(d)) = (to, &mut now) {
                if !certain[l] && *d {
                    *out |= CLEAN;
                    *d = false;
                }
                changed |= *d && !dirty[l];
                dirty[l] |= *d;
            }
            if ins.op() == op::LABEL {
                now = Some(dirty[label(b, ins.a)]);
            }
            let Some(d) = &mut now else { continue };
            if *d {
                *out |= DIRTY;
            }
            match ins.op() {
                o if o.ends() => now = None,
                // It is tidied up before a call.
                op::CALL | op::CALLG | op::DROP if !is_op(b, ins) => *d = false,
                _ => *d |= (uses.needs)(ins) || *out & SAFE != 0 && (uses.takes)(ins),
            }
        }
        if !changed {
            break;
        }
    }
}
/// Up to so many bytes of vectors are copied without a loop.
const WIDE_COPY: u32 = 256;
/// Is a copy of something with layout `l`, of which `whole` says that it is all of a vector, made 32 bytes at a time if
/// there is AVX? What consists of vectors of 32 bytes is read as such, and after writes of 16 the processor waits long
/// for both halves.
pub fn copies_wide(whole: bool, l: crate::layouts::Layout) -> bool {
    whole && l.size == 32 || l.align() >= 32 && l.size != 0 && l.size % 32 == 0 && l.size <= WIDE_COPY
}

/// What an instruction does with the candidates.
#[derive(Clone, Copy, Default)]
struct Does {
    reads: u64,
    writes: u64,
    /// As `Step`.
    out: u64,
    back: u64,
}

/// Has a call of an intrinsic with these flags AVX? See `G::level`.
pub fn has_avx(how: u32) -> bool {
    how & SIMDC != 0 && (how >> LEVEL & 7 >= 4 || how >> LEVEL & 8 != 0)
}

/// The name of the intrinsic that `ins`, a call with `SIMDC`, calls.
pub fn callee_name<'g>(g: &'g G, b: &Ir, ins: &Inst) -> &'g str {
    let f = if ins.a & GENF == 0 {
        FnId::at(ins.a)
    } else {
        b.gcalls[(ins.a & !GENF) as usize].0.expect_fn()
    };
    g.name(g.fns[f].name)
}

struct Plan<'a> {
    g: &'a G,
    b: &'a Ir<'a>,
    /// By local: its candidate, or `NONE`.
    number: Vec<u32>,
    size: Vec<u32>,
    leaks: u64,
}
impl Plan<'_> {
    fn bit(&self, r: Ref) -> u64 {
        if r == NOREF || rk(r) != ADDR || self.number[ri(r)] == NONE {
            0
        } else {
            1 << self.number[ri(r)]
        }
    }
    fn whole(&self, r: Ref, size: u32) -> bool {
        self.size[self.number[ri(r)] as usize] == size
    }
    fn does(&mut self, i: usize) -> Does {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let mut d = Does::default();
        match ins.op() {
            op::COPY => {
                let x = &b.extra[ins.a as usize..][..4];
                let size = g.layout(res(g, b.ltres, ins.ty)).size;
                let (to, from) = (self.bit(x[0]), self.bit(x[2]));
                if from != 0 {
                    d.reads |= from;
                    if x[3] != 0 || !self.whole(x[2], size) {
                        d.out |= from;
                    }
                }
                if to != 0 {
                    d.writes |= to;
                    if x[1] != 0 || !self.whole(x[0], size) {
                        d.reads |= to;
                        d.out |= to;
                        d.back |= to;
                    }
                }
            }
            op::CALL | op::CALLG if b.extra[ins.b as usize] & SIMDC != 0 && callee_name(g, b, &ins) != "asm_" => {
                let x = ins.b as usize;
                let to = self.bit(b.extra[x + 1]);
                let n = (b.extra[x] & NARGS) as usize;
                let args = &b.extra[x + 2..][..n];
                if to == 0 && args.iter().all(|r| self.bit(*r) == 0) {
                    return d;
                }
                let (types, ret, ..) = crate::cabi::callee(g, b, ins.a);
                for (j, &r) in args.iter().enumerate() {
                    if self.bit(r) == 0 {
                        continue;
                    }
                    let layout = types.get(j).map(|t| g.layout(g.inner(*t)));
                    let by_address = ins.op() == op::CALLG && b.extra[x + 2 + n + j] != NONE;
                    match layout {
                        // The address itself is the operand.
                        Some(l) if l.kind != 0 && !by_address => self.leaks |= self.bit(r),
                        Some(l) if self.whole(r, l.size) && l.kind == 0 => d.reads |= self.bit(r),
                        Some(_) => {
                            d.reads |= self.bit(r);
                            d.out |= self.bit(r);
                        }
                        None => self.leaks |= self.bit(r),
                    }
                }
                if to != 0 {
                    d.writes |= to;
                    if !self.whole(b.extra[x + 1], g.layout(ret).size) {
                        d.reads |= to;
                        d.out |= to;
                        d.back |= to;
                    }
                }
            }
            op::LOAD => {
                d.reads = self.bit(ins.a);
                d.out = d.reads;
            }
            op::STORE => {
                self.leaks |= self.bit(ins.b);
                d.writes = self.bit(ins.a);
                (d.reads, d.out, d.back) = (d.writes, d.writes, d.writes);
            }
            op::FILL => {
                let x = &b.extra[ins.a as usize..][..4];
                self.leaks |= self.bit(x[2]) | self.bit(x[3]);
                d.writes = self.bit(x[0]);
                (d.reads, d.out, d.back) = (d.writes, d.writes, d.writes);
            }
            op::NOP => {}
            _ => {
                let mut leaks = 0;
                // It gives each reference to be changed; none is.
                let mut extra = vec![];
                let mut copy = ins;
                if matches!(ins.op(), op::CALL | op::CALLG | op::ACAS | op::DROP | op::DSET) {
                    extra = b.extra.to_vec();
                }
                copy.each_ref(&mut extra, |r| leaks |= self.bit(*r));
                // The address of what is dropped, and where a result of a type that is open goes.
                leaks |= if matches!(ins.op(), op::DROP | op::RETG | op::ISVAR | op::DISC | op::SETVAR) {
                    self.bit(ins.a)
                } else {
                    0
                };
                self.leaks |= leaks;
            }
        }
        d
    }
}

impl Vecs {
    /// `free`: registers that nobody else in this fn uses. `certain`: the program is only for processors with AVX.
    pub fn plan(&mut self, g: &G, b: &Ir, home: &[i32], free: u32, certain: bool) {
        self.of.clear();
        self.all.clear();
        self.steps.clear();
        self.calls.clear();
        self.avx = false;
        self.points.clear();
        let is_x86 = g.target.arch == crate::target::Arch::X64;
        let ops = || b.insts.iter().filter(|i| is_op(b, i));
        if ops().next().is_none() {
            return;
        }
        // Their registers are twice as wide and as many: not here.
        if ops().any(|i| b.extra[i.b as usize] >> LEVEL & 7 >= 6) {
            return;
        }
        let needs = |i: &Inst| is_op(b, i) && has_avx(b.extra[i.b as usize]);
        let takes = |i: &Inst| {
            if i.op() == op::COPY {
                return copies_wide(i.is_whole(), g.layout(res(g, b.ltres, i.ty)));
            }
            is_op(b, i) && {
                let (params, ret, ..) = crate::cabi::callee(g, b, i.a);
                params.into_iter().chain([ret]).any(|t| g.layout(t).size >= 32)
            }
        };
        self.avx = is_x86 && ops().any(|i| needs(i) || certain && takes(i));
        if self.avx {
            points(b, &Uses { certain, needs: &needs, takes: &takes }, &mut self.points);
        }
        if free == 0 {
            return;
        }
        let mut candidates = vec![];
        for (l, x) in b.locals.iter().enumerate() {
            let pair = x.flags & PAIR != 0 || l != 0 && b.locals[l - 1].flags & PAIR != 0;
            if x.flags & MEM == 0 || x.flags & DFLAG != 0 || pair || x.ty == Ty::NONE || home[l] >= 0 {
                continue;
            }
            let layout = g.layout(res(g, b.ltres, x.ty));
            if layout.kind == 0
                && (layout.size == 16 || layout.size == 32 && self.avx && g.target.arch == crate::target::Arch::X64)
            {
                candidates.push((l as u32, layout.size));
            }
        }
        if candidates.len() > MOST {
            let mut uses = vec![0u32; b.locals.len()];
            for i in b.insts.iter().filter(|i| is_op(b, i) || i.op() == op::COPY) {
                let (x, n) = if i.op() == op::COPY {
                    (i.a as usize, 3)
                } else {
                    (i.b as usize + 1, 1 + (b.extra[i.b as usize] & NARGS) as usize)
                };
                for r in b.extra[x..x + n].iter().filter(|r| **r != NOREF && rk(**r) == ADDR) {
                    uses[ri(*r)] += 1;
                }
            }
            candidates.sort_by_key(|c| std::cmp::Reverse(uses[c.0 as usize]));
            candidates.truncate(MOST);
        }
        if candidates.is_empty() {
            return;
        }
        let mut plan = Plan {
            g,
            b,
            number: vec![NONE; b.locals.len()],
            size: candidates.iter().map(|c| c.1).collect(),
            leaks: 0,
        };
        for (n, c) in candidates.iter().enumerate() {
            plan.number[c.0 as usize] = n as u32;
        }
        for p in b.params {
            let l = (p & !PARAMT) as usize;
            for l in [l, l + 1] {
                plan.leaks |= plan.number.get(l).filter(|n| **n != NONE).map_or(0, |n| 1 << n);
            }
        }
        for n in b.nodes {
            plan.leaks |= plan.bit(n.p);
        }
        plan.leaks |= plan.bit(b.sret);
        let does: Vec<Does> = (0..b.insts.len()).map(|i| plan.does(i)).collect();
        let wide = candidates
            .iter()
            .enumerate()
            .fold(0u64, |s, (n, c)| s | ((c.1 == 32) as u64) << n);
        if wide != 0 {
            for (d, p) in does.iter().zip(&self.points) {
                if p & SAFE == 0 {
                    plan.leaks |= (d.reads | d.writes) & wide;
                }
            }
        }
        let good = !plan.leaks;

        // How deep in loops each instruction is, as a weight.
        let mut weight = vec![1u32; b.insts.len()];
        for l in b.loops.iter().filter(|l| l.end > l.start) {
            for w in &mut weight[l.start as usize..(l.end as usize + 1).min(b.insts.len())] {
                *w = (*w * 8).min(1 << 15);
            }
        }

        // What lives before each label, until nothing changes, and then what is in the way of what.
        let n = candidates.len();
        let mut at = vec![0u64; b.labels.len()];
        let mut apart = vec![0u64; n];
        let mut gain = vec![0i64; n];
        let mut last = false;
        let mut unsafe_over = 0u64;
        loop {
            let (mut live, mut changed) = (0u64, false);
            for i in (0..b.insts.len()).rev() {
                let ins = b.insts[i];
                let label = |l: u32| label(b, l);
                match ins.op() {
                    op::JMP => live = at[label(ins.a)],
                    op::BRT | op::BRF => live |= at[label(ins.b)],
                    op::RET | op::RETG | op::TRAP => live = 0,
                    op::LABEL => {
                        let l = label(ins.a);
                        if live & !at[l] != 0 {
                            at[l] |= live;
                            changed = true;
                        }
                    }
                    _ => {}
                }
                let d = does[i];
                if last {
                    if wide != 0 && self.points[i] & CLEAN != 0 {
                        unsafe_over |= live & wide;
                    }
                    let over = live & !d.writes & good;
                    let calls = matches!(ins.op(), op::CALL | op::CALLG | op::DROP | op::YIELD | op::THREAD);
                    if calls {
                        // Those that cannot be written before it.
                        if over & wide != 0 && self.points[i] & SAFE == 0 {
                            unsafe_over |= over & wide;
                        }
                        self.calls.push((i as u32, over));
                    }
                    let really = calls && !(ins.op() != op::DROP && ins.op() != op::THREAD && is_op(b, &ins));
                    for c in 0..n {
                        let (bit, w) = (1 << c, weight[i] as i64);
                        if d.writes & bit != 0 {
                            apart[c] |= live & !bit;
                        }
                        gain[c] += w * ((d.reads | d.writes) & !(d.out | d.back) & bit != 0) as i64;
                        gain[c] -= w * ((d.out & bit != 0) as i64 + (d.back & bit != 0) as i64);
                        gain[c] -= 2 * w * (really && over & bit != 0) as i64;
                    }
                    if (d.out | d.back) & good != 0 {
                        self.steps.push(Step { at: i as u32, out: d.out & good, back: d.back & good });
                    }
                }
                live = live & !(d.writes & !d.reads) | d.reads;
            }
            if last {
                break;
            }
            last = !changed;
        }
        let good = good & !unsafe_over;
        self.calls.reverse();
        self.steps.reverse();
        for c in 0..n {
            for o in 0..n {
                if apart[c] >> o & 1 != 0 {
                    apart[o] |= 1 << c;
                }
            }
        }

        self.all = candidates.iter().map(|c| (c.0, NONE, c.1)).collect();
        let mut order: Vec<usize> = (0..n).filter(|c| good >> c & 1 != 0 && gain[*c] > 0).collect();
        order.sort_by_key(|c| std::cmp::Reverse(gain[*c]));
        for c in order {
            let taken = (0..n)
                .filter(|o| apart[c] >> o & 1 != 0 && self.all[*o].1 != NONE)
                .fold(0u32, |t, o| t | 1 << self.all[o].1);
            let left = free & !taken;
            if left != 0 {
                self.all[c].1 = left.trailing_zeros();
            }
        }
        if self.all.iter().all(|c| c.1 == NONE) {
            self.all.clear();
            return;
        }
        self.of.resize(b.locals.len(), NONE);
        for c in &self.all {
            self.of[c.0 as usize] = c.1;
        }
    }
    /// The register of the local whose address `r` is, and how many bytes it has.
    pub fn at(&self, r: Ref) -> Option<(u32, u32)> {
        if self.of.is_empty() || r == NOREF || rk(r) != ADDR || self.of[ri(r)] == NONE {
            return None;
        }
        self.all.iter().find(|c| c.0 == ri(r) as u32).map(|c| (c.1, c.2))
    }
    /// May the instruction `i` be made with AVX, though the program did not ask for it there?
    pub fn safe(&self, i: usize) -> bool {
        self.avx && self.points[i] & SAFE != 0
    }
    /// See `CLEAN`.
    pub fn clean(&self, i: usize) -> bool {
        self.avx && self.points[i] & CLEAN != 0
    }
    /// Is there something for `Emit::vec_end` to do before `i`?
    pub fn dirty(&self, i: usize) -> bool {
        self.avx && self.points[i] & DIRTY != 0
    }
    pub fn step(&self, i: usize) -> Option<Step> {
        self.steps
            .binary_search_by_key(&(i as u32), |s| s.at)
            .ok()
            .map(|n| self.steps[n])
    }
    /// What lives on behind the call `i`.
    pub fn over(&self, i: usize) -> u64 {
        self.calls
            .binary_search_by_key(&(i as u32), |s| s.0)
            .map_or(0, |n| self.calls[n].1)
    }
}
/// The label that `l` stands for.
fn label(b: &Ir, mut l: u32) -> usize {
    while b.labels[l as usize].alias != 0 {
        l = b.labels[l as usize].alias;
    }
    l as usize
}

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// Writes the candidates in `set` to their places in the frame, or reads them from there.
    pub fn vec_sync(&mut self, store: bool, mut set: u64) {
        while set != 0 {
            let (l, r, bytes) = self.vecs.all[set.trailing_zeros() as usize];
            set &= set - 1;
            if r != NONE {
                let off = !self.home[l as usize];
                self.vec_mem(store, r, bytes, Self::SP, off);
            }
        }
    }
    /// The candidate that is the local with the address `r`, as a set.
    pub fn vec_set(&self, r: Ref) -> u64 {
        if self.vecs.at(r).is_none() {
            return 0;
        }
        self.vecs.all.iter().position(|c| c.0 == ri(r) as u32).map_or(0, |n| 1 << n)
    }
}

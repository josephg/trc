//! In which order the instructions of a fn are written for wasm. What only computes or loads waits until something
//! needs it, so that it is made on the stack just where it is used. That can only be later than the IR says, and never
//! behind something that changes what it reads. Calls, writes, checks and all else keep their order.
use super::*;

/// In a mask: it loads from memory; it needs something that is on the stack already. The other bits: one for every 62
/// locals.
const MEMORY: u64 = 1 << 63;
const STACK: u64 = 1 << 62;
/// More in one another are not needed: `emit` calls itself.
const DEEPEST: u8 = 60;
/// In `Wasm::seq`: here the operand with this number (5 bits) of the instruction goes on the stack, before what comes
/// behind it is computed.
pub(super) const EARLY: u32 = 1 << 31;
pub(super) const INST: u32 = (1 << 26) - 1;

#[derive(Default)]
pub(super) struct Trees {
    /// Of each instruction that waits: how deep it is, or 0; what it reads. Those that wait, in order.
    deep: Vec<u8>,
    reads: Vec<u64>,
    wait: Vec<u32>,
    out: Vec<u32>,
    ops: Vec<Ref>,
}
fn local(b: &Ir, l: usize) -> u64 {
    if b.locals[l].flags & MEM != 0 || l != 0 && b.locals[l - 1].flags & PAIR != 0 {
        MEMORY
    } else {
        1 << (l % 62)
    }
}
/// What `STORE`, a call and a difference take, in the order in which they take it, and for the others too.
fn operands(b: &Ir, i: usize, to: &mut Vec<Ref>) {
    to.clear();
    let ins = b.insts[i];
    match ins.op {
        op::CALL | op::CALLG => {
            let e = &b.extra[ins.b as usize..];
            to.extend(&e[2..2 + (e[0] & NARGS) as usize]);
            to.push(e[1]);
        }
        op::COPY | op::FILL => {
            let e = &b.extra[ins.a as usize..];
            to.extend([e[0], e[2]]);
        }
        o => {
            let r = crate::inline::reads(o);
            if r & 1 != 0 {
                to.push(ins.a);
            }
            if r & 2 != 0 {
                to.push(ins.b);
            }
        }
    }
}
impl Trees {
    fn waits(&self, b: &Ir, r: Ref) -> bool {
        rk(r) == TMP && b.insts[ri(r)].x & CROSS == 0 && self.deep[ri(r)] != 0
    }
    /// Writes `i`, after what it needs.
    fn emit(&mut self, b: &Ir, i: usize) {
        self.deep[i] = 0;
        let mut l = [NOREF; 2];
        let r = crate::inline::reads(b.insts[i].op);
        if r & 1 != 0 {
            l[0] = b.insts[i].a;
        }
        if r & 2 != 0 {
            l[1] = b.insts[i].b;
        }
        if matches!(b.insts[i].op, op::WSUB | op::SUB)
            && matches!(rk(l[0]), LOC | IMM)
            && self.waits(b, l[1])
            && self.reads[ri(l[1])] & STACK == 0
        {
            self.out.push(EARLY | i as u32);
        }
        for r in l {
            if r != NOREF && self.waits(b, r) {
                self.emit(b, ri(r));
            }
        }
        self.out.push(i as u32);
    }
    /// The new order, from `seq`, or if that is empty that of the instructions.
    pub(super) fn plan(&mut self, g: &G, b: &Ir, seq: &mut Vec<u32>) {
        let n = if seq.is_empty() { b.insts.len() } else { seq.len() };
        if b.insts.len() > INST as usize {
            return;
        }
        self.deep.clear();
        self.deep.resize(b.insts.len(), 0);
        self.reads.resize(b.insts.len().max(self.reads.len()), 0);
        self.wait.clear();
        self.out.clear();
        let mut ops = std::mem::take(&mut self.ops);
        let nochk = b.nochk(g);
        let mut p = 0;
        while p < n {
            let i = if seq.is_empty() { p } else { seq[p] as usize };
            p += 1;
            let ins = b.insts[i];
            if ins.op == op::NOP {
                continue;
            }
            operands(b, i, &mut ops);
            let mut what = crate::inline::reads(ins.op);
            // Arithmetic that cannot fail.
            if ins.op <= op::SHR
                && match ins.op {
                    op::DIV | op::REM => b.cval(ins.b).is_some_and(|v| v != 0 && v != -1),
                    op::SHL | op::SHR if !nochk => {
                        let n = g.layout(res(g, b.ltres, ins.ty)).size * 8;
                        b.cval(ins.b).is_some_and(|v| (0..n as i64).contains(&v)) || b.below(ins.b, n)
                    }
                    _ => nochk || ins.op < op::SHL && g.layout(res(g, b.ltres, ins.ty)).kind & FL != 0,
                }
                || ins.op == op::NEG && nochk
            {
                what |= 8;
            }
            // A constant or an address of one can fail.
            if what & 8 != 0
                && ins.uses != 0
                && ins.x & CROSS == 0
                && !matches!(ins.op, op::ACONST | op::ACADDR | op::PICK)
            {
                let (mut m, mut d) = (
                    if matches!(ins.op, op::LOAD | op::ISVAR | op::DISC) {
                        MEMORY
                    } else {
                        0
                    },
                    1,
                );
                for &r in &ops {
                    if r == NOREF {
                        continue;
                    }
                    match rk(r) {
                        TMP if b.insts[ri(r)].x & CROSS != 0 => m |= local(b, cross(b, ri(r))),
                        TMP if self.deep[ri(r)] != 0 => {
                            m |= self.reads[ri(r)];
                            d = d.max(self.deep[ri(r)] + 1);
                        }
                        TMP if b.insts[ri(r)].uses == 1 => m |= STACK,
                        LOC => m |= local(b, ri(r)),
                        _ => {}
                    }
                }
                if d < DEEPEST {
                    self.gone(b, &ops);
                    self.deep[i] = d;
                    self.reads[i] = m;
                    self.wait.push(i as u32);
                    continue;
                }
            }
            let ends = matches!(ins.op, op::LABEL | op::JMP | op::BRT | op::BRF | op::RET | op::RETG | op::TRAP);
            let changes = if ends {
                !0
            } else {
                let m = match ins.op {
                    op::SET => local(b, ins.a as usize),
                    op::STORE | op::COPY => MEMORY,
                    o if crate::inline::writes(o) => MEMORY,
                    _ => 0,
                };
                if what & 8 != 0 && ins.x & CROSS != 0 && ins.uses != 0
                    || matches!(ins.op, op::MUL..=op::SHR | op::NEG | op::CALL | op::CALLG) && ins.x & CROSS != 0
                {
                    m | local(b, cross(b, i))
                } else {
                    m
                }
            };
            let two = matches!(ins.op, op::CALL | op::CALLG)
                && p < n
                && b.insts[if seq.is_empty() { p } else { seq[p] as usize }].op == op::RET2;
            let changes = if two {
                let j = if seq.is_empty() { p } else { seq[p] as usize };
                if b.insts[j].x & CROSS != 0 {
                    changes | local(b, cross(b, j))
                } else {
                    changes
                }
            } else {
                changes
            };
            self.gone(b, &ops);
            if changes != 0 && !self.wait.is_empty() {
                let mut k = 0;
                for j in 0..self.wait.len() {
                    let t = self.wait[j];
                    if self.deep[t as usize] == 0 {
                    } else if self.reads[t as usize] & changes & !STACK != 0 || ends {
                        self.emit(b, t as usize);
                    } else {
                        self.wait[k] = t;
                        k += 1;
                    }
                }
                self.wait.truncate(k);
            }
            // Operands that need no computing go on the stack before those that do, where they can be taken from there.
            let early = match ins.op {
                op::STORE => 1,
                op::SET if b.locals[ins.a as usize].flags & MEM != 0 => 1,
                op::CALL => ops.len().min(31),
                _ => 0,
            };
            let last = if early == 0 {
                0
            } else {
                ops.iter().rposition(|r| *r != NOREF && self.waits(b, *r)).unwrap_or(0)
            };
            // Not below something that is there already.
            let first = if early == 0 {
                0
            } else {
                ops.iter()
                    .rposition(|r| {
                        *r != NOREF && rk(*r) == TMP && {
                            let x = b.insts[ri(*r)];
                            x.x & CROSS == 0
                                && if self.deep[ri(*r)] != 0 {
                                    self.reads[ri(*r)] & STACK != 0
                                } else {
                                    x.uses == 1
                                }
                        }
                    })
                    .map_or(0, |k| k + 1)
            };
            if ins.op == op::SET && early != 0 && first == 0 && self.waits(b, ins.b) {
                self.out.push(EARLY | i as u32);
            }
            for (k, &r) in ops.iter().enumerate() {
                if r == NOREF {
                    continue;
                }
                if self.waits(b, r) {
                    self.emit(b, ri(r));
                } else if k >= first
                    && k < last
                    && k < early
                    && (rk(r) != TMP || b.insts[ri(r)].uses > 1 || b.insts[ri(r)].x & CROSS != 0)
                {
                    self.out.push(EARLY | (k as u32) << 26 | i as u32);
                }
            }
            self.out.push(i as u32);
            if two {
                self.out.push(if seq.is_empty() { p as u32 } else { seq[p] });
                p += 1;
            }
        }
        for j in 0..self.wait.len() {
            let t = self.wait[j];
            if self.deep[t as usize] != 0 {
                self.emit(b, t as usize);
            }
        }
        self.ops = ops;
        std::mem::swap(seq, &mut self.out);
    }
    /// These are part of something else now.
    fn gone(&mut self, b: &Ir, ops: &[Ref]) {
        for &r in ops {
            if r != NOREF && self.waits(b, r) {
                if let Some(k) = self.wait.iter().rposition(|t| *t == r) {
                    self.wait.remove(k);
                }
            }
        }
    }
}

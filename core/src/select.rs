//! A choice between values without a jump. `if x < y { n = x; }` is a jump that a processor guesses, and when a program works on data that has no
//! pattern it guesses wrong half of the time, for about 15 cycles each. Where there is little to do in the arms, both are computed, and an instruction
//! that copies a register or leaves it alone picks one of them (`cmov`, `csel`).
use super::*;

/// How many instructions are computed that may not be needed, and how many locals depend on the outcome.
const EXTRA: usize = 3; const PICKS: usize = 2;
/// Of a `SET`: it depends on the `WHEN` before it.
pub const COND: u16 = 1;

/// One side of a branch: what it computes, then the locals that it sets.
#[derive(Default)]
struct Arm { calc: Vec<u32>, sets: Vec<u32>, /** The first instruction behind it. */ end: usize }

/// Costs little, and nothing happens if it is computed in vain.
fn cheap(o: u8) -> bool { matches!(o, op::WADD | op::WSUB | op::AND | op::OR | op::XOR | op::EQ..=op::GE | op::NOT | op::WNEG | op::CAST | op::PADD | op::ELEM) }

impl Inl {
    /// Changes the branches of the body in `ins` that only choose.
    pub fn selects(&mut self) {
        for k in 0..self.s.ins.len() { if matches!(self.s.ins[k].op, op::BRT | op::BRF) && !self.s.due_near(k) { self.choose(k); } }
    }
    fn choose(&mut self, k: usize) {
        let i = self.s.ins[k];
        if i.a == NOREF || rk(i.a) != TMP { return; }
        let Some(one) = self.arm(k + 1) else { return };
        let next = self.s.ins.get(one.end).copied().unwrap_or(Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 });
        // Without an `else`, or with one.
        let two = if self.leads(one.end, i.b) { Arm::default() } else {
            if next.op != op::JMP || self.s.refs[i.b as usize] != 1 { return; }
            let l = self.skip(one.end + 1);
            if !self.s.ins.get(l).is_some_and(|x| x.op == op::LABEL && x.a == i.b) { return; }
            let Some(two) = self.arm(l + 1) else { return };
            if !self.leads(two.end, next.a) { return; }
            two
        };
        // What both set is set first, and then once more if need be.
        let turn = !self.covers(&one, &two);
        if turn && !self.covers(&two, &one) { return; }
        let (last, first) = if turn { (&two, &one) } else { (&one, &two) };
        if last.sets.is_empty() || last.sets.len() > PICKS || one.calc.len() + two.calc.len() > EXTRA { return; }
        let early: Vec<u32> = first.sets.iter().map(|&j| self.s.ins[j as usize].a).collect();
        let reads = |s: &State, j: u32| { let mut found = false; let mut x = s.ins[j as usize]; each_ref(&mut x, &mut [], |r| found |= rk(*r) == LOC && early.contains(&(ri(*r) as u32))); found };
        let c = ri(i.a);
        let before = self.back(k);
        // The comparison moves along, so that it is right before what reads it.
        let moves = before == Some(c) && self.s.to[c] == 1 && match self.s.ins[c].op { op::EQ..=op::GE => kind(self.g, self.s.ins[c].ty) & FL == 0, o => o == op::ISVAR };
        if last.sets.iter().any(|j| reads(&self.s, *j)) || moves && reads(&self.s, c as u32) { return; }

        // The first arm runs if the test says so: `BRF` jumps around it if not.
        let yes = (i.op == op::BRF) != turn;
        let mut l: Vec<(u32, u16)> = one.calc.iter().chain(&two.calc).chain(&first.sets).map(|j| (*j, 0)).collect();
        if moves { l.push((c as u32, 0)); }
        l.push((k as u32, yes as u16));
        l.extend(last.sets.iter().map(|j| (*j, COND)));
        let from = if moves { c } else { k };
        let new: Vec<(Inst, u32)> = l.iter().map(|&(j, x)| {
            let mut n = self.s.ins[j as usize];
            if j == k as u32 { (n.op, n.b) = (op::WHEN, 0); }
            if matches!(n.op, op::WHEN | op::SET) { n.x = x; }
            each_ref(&mut n, &mut [], |r| if rk(*r) == TMP { if let Some(p) = l.iter().position(|x| x.0 as usize == ri(*r)) { *r = mk(TMP, (from + p) as u32); } });
            (n, self.s.to[j as usize])
        }).collect();
        let end = if two.end != 0 { two.end } else { one.end };
        self.s.refs[i.b as usize] -= 1;
        if two.end != 0 { self.s.refs[next.a as usize] -= 1; }
        for j in from..end { (self.s.ins[j], self.s.to[j]) = new.get(j - from).copied().unwrap_or((Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 }, 0)); }
    }
    /// Does `a` set all that `b` sets?
    fn covers(&self, a: &Arm, b: &Arm) -> bool { b.sets.iter().all(|j| a.sets.iter().any(|i| self.s.ins[*i as usize].a == self.s.ins[*j as usize].a)) }
    fn skip(&self, mut k: usize) -> usize { while self.s.ins.get(k).is_some_and(|i| i.op == op::NOP) { k += 1; } k }
    fn back(&self, k: usize) -> Option<usize> { (0..k).rev().find(|j| self.s.ins[*j].op != op::NOP) }
    /// Is the label `l` at `k`, or behind other labels there?
    fn leads(&self, mut k: usize, l: u32) -> bool {
        loop { match self.s.ins.get(k) { Some(i) if i.op == op::LABEL && i.a == l => return true, Some(i) if matches!(i.op, op::LABEL | op::NOP) => k += 1, _ => return false } }
    }
    /// What starts at `k`, if it only computes a little and sets locals to that.
    fn arm(&self, mut k: usize) -> Option<Arm> {
        let (g, s) = (self.g, &self.s);
        let mut a = Arm::default();
        let float = |t: Ty| t != NONE && mods(t) == 0 && kind(g, t) & FL != 0;
        loop {
            k = self.skip(k);
            let i = *s.ins.get(k)?;
            match i.op {
                op::SET => {
                    let l = &s.locals[i.a as usize];
                    if l.flags & MEM != 0 || l.reads == 0 || float(l.ty) || rk(i.b) == TMP && float(s.ins[ri(i.b)].ty) || a.sets.len() == PICKS { return None; }
                    a.sets.push(k as u32);
                }
                o if cheap(o) && !float(i.ty) && a.calc.len() < EXTRA => {
                    // It goes in front of what was set already.
                    let mut late = false;
                    each_ref(&mut { i }, &mut [], |r| late |= rk(*r) == LOC && a.sets.iter().any(|j| s.ins[*j as usize].a == ri(*r) as u32));
                    if late || o == op::CAST && float(i.b) { return None; }
                    a.calc.push(k as u32);
                }
                _ => { a.end = k; return Some(a); }
            }
            k += 1;
        }
    }
}
impl State {
    /// Is there a change of what is due in a panic close behind `k`? It is noted by the number of the instruction.
    fn due_near(&self, k: usize) -> bool { let i = self.due.partition_point(|d| (d.0 as usize) < k); self.due.get(i).is_some_and(|d| (d.0 as usize) < k + 16) }
}

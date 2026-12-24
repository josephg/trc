//! A choice between values without a jump. `if x < y { n = x; }` is a jump that a processor guesses, and when a program works on data that has no
//! pattern it guesses wrong half of the time, for about 15 cycles each. Where there is little to do in the arms, both are computed, and an instruction
//! that copies a register or leaves it alone picks one of them (`cmov`, `csel`).
use super::*;

/// How many instructions are computed that may not be needed, and how many locals depend on the outcome.
const EXTRA: usize = 3; const PICKS: usize = 2;
/// Of a `SET`: it happens if the `WHEN` before it says yes, or no. Those for yes come first.
pub const IF: u16 = 1; pub const UNLESS: u16 = 2;

pub const EMPTY: Inst = Inst { op: op::NOP, uses: 0, x: 0, ty: 0, a: 0, b: 0 };

/// One side of a branch: what it computes, then the locals that it sets.
#[derive(Default)]
struct Arm { calc: Vec<u32>, sets: Vec<u32>, /** The first instruction behind it. */ end: usize }

pub fn empty(i: &Inst) -> bool { i.op == op::NOP && i.a == 0 }
/// Costs little, and nothing happens if it is computed in vain.
pub fn cheap(o: u8) -> bool { matches!(o, op::WMUL | op::WADD | op::WSUB | op::AND | op::OR | op::XOR | op::EQ..=op::GE | op::NOT | op::WNEG | op::CAST | op::PADD | op::ELEM) }

impl Inl {
    /// Changes the branches of the body in `ins` that only choose.
    pub fn selects(&mut self, wraps: bool) {
        if !(0..self.s.ins.len()).any(|k| matches!(self.s.ins[k].op, op::BRT | op::BRF) && self.may(k)) { return; }
        self.unneeded();
        if std::mem::take(&mut self.s.moved) { self.s.at.sort_by_key(|a| a.i); }
        self.s.wraps = wraps;
        for k in 0..self.s.ins.len() { if matches!(self.s.ins[k].op, op::BRT | op::BRF) && !self.s.due_near(k) { self.choose(k); } }
    }
    /// Is there little behind the branch at `k`? A quick look that saves the walks for most bodies.
    fn may(&self, k: usize) -> bool {
        let mut found = false;
        for j in k + 1..self.s.ins.len().min(k + 16) {
            let i = &self.s.ins[j];
            match i.op {
                op::SET => found = true,
                op::JMP => return true,
                op::LABEL => return found || i.a == self.s.ins[k].b,
                op::DIV | op::REM | op::SHL | op::SHR => {}
                o if o == op::NOP || cheap(crate::cg::wraps(o)) || READS[o as usize] & 8 != 0 && self.s.to[j] == 0 => {}
                _ => return false,
            }
        }
        false
    }
    /// Takes away what only computes for nobody, as the second walk does, so that the arms are what is left in the end.
    fn unneeded(&mut self) {
        let s = &mut *self.s;
        for k in (0..s.ins.len()).rev() {
            let i = s.ins[k];
            let gone = if READS[i.op as usize] & 8 != 0 { s.to[k] == 0 } else { i.op == op::SET && s.locals[i.a as usize].reads == 0 && s.locals[i.a as usize].flags & MEM == 0 };
            if !gone { continue; }
            s.uncount(k);
            s.ins[k] = EMPTY;
        }
    }
    fn choose(&mut self, k: usize) {
        let i = self.s.ins[k];
        // A branch to where it goes on anyway.
        if self.leads(k + 1, i.b) { self.s.uncount(k); self.s.ins[k] = EMPTY; self.s.refs[i.b as usize] -= 1; return; }
        if i.a == NOREF || rk(i.a) != TMP { return; }
        let Some(one) = self.arm(k + 1) else { return };
        let next = self.s.ins.get(one.end).copied().unwrap_or(EMPTY);
        // Without an `else`, or with one.
        let two = if self.leads(one.end, i.b) { Arm::default() } else {
            if next.op != op::JMP || self.s.refs[i.b as usize] != 1 { return; }
            let l = self.skip(one.end + 1);
            if !self.s.ins.get(l).is_some_and(|x| x.op == op::LABEL && x.a == i.b) { return; }
            let Some(two) = self.arm(l + 1) else { return };
            if !self.leads(two.end, next.a) { return; }
            two
        };
        let of = |j: u32| self.s.ins[j as usize].a;
        // What both set gets the value of the second first, and then that of the first if need be.
        let both = |j: u32| one.sets.iter().any(|i| of(*i) == of(j));
        let mut early: Vec<u32> = two.sets.iter().copied().filter(|j| both(*j)).collect();
        let reads = |j: u32, l: &[u32]| { let mut found = false; let mut x = self.s.ins[j as usize]; each_ref(&mut x, &mut [], |r| found |= rk(*r) == LOC && l.iter().any(|j| of(*j) == ri(*r) as u32)); found };
        let c = ri(i.a);
        // The test moves along, so that it is right before what reads it.
        let moves = self.back(k) == Some(c) && self.s.to[c] == 1 && match self.s.ins[c].op { op::EQ..=op::GE => kind(self.g, self.s.ins[c].ty) & FL == 0, o => o == op::ISVAR };
        if one.sets.iter().chain(&two.sets).any(|j| reads(*j, &early)) || moves && reads(c as u32, &early) { early.clear(); }
        let late: Vec<u32> = two.sets.iter().copied().filter(|j| !early.contains(j)).collect();
        if one.sets.len() + late.len() == 0 || one.sets.len() + late.len() > PICKS || one.calc.len() + two.calc.len() > EXTRA { return; }

        // `BRF` jumps around the first arm if the test says no.
        let (yes, no) = if i.op == op::BRF { (IF, UNLESS) } else { (UNLESS, IF) };
        let mut l: Vec<(u32, u16)> = one.calc.iter().chain(&two.calc).chain(&early).map(|j| (*j, 0)).collect();
        if moves { l.push((c as u32, 0)); }
        l.push((k as u32, 0));
        l.extend(one.sets.iter().map(|j| (*j, yes)).chain(late.iter().map(|j| (*j, no))));
        let from = if moves { c } else { k };
        let new: Vec<(Inst, u32)> = l.iter().map(|&(j, x)| {
            let mut n = self.s.ins[j as usize];
            if j == k as u32 { (n.op, n.b) = (op::WHEN, 0); }
            if n.op == op::SET { n.x = x; } else if self.s.wraps { n.op = crate::cg::wraps(n.op); }
            each_ref(&mut n, &mut [], |r| if rk(*r) == TMP { if let Some(p) = l.iter().position(|x| x.0 as usize == ri(*r)) { *r = mk(TMP, (from + p) as u32); } });
            // A reference is not 0, and a value computed in vain may be: neither the type before nor after may say so.
            if n.op == op::CAST && one.calc.iter().chain(&two.calc).any(|p| *p == j) { (n.ty, n.b) = (plain(n.ty), plain(n.b)); }
            (n, self.s.to[j as usize])
        }).collect();
        let end = if two.end != 0 { two.end } else { one.end };
        self.s.refs[i.b as usize] -= 1;
        if two.end != 0 { self.s.refs[next.a as usize] -= 1; }
        // Arithmetic without checks has no place of its own.
        let i0 = self.s.at.partition_point(|a| (a.i as usize) < from); let i1 = self.s.at.partition_point(|a| (a.i as usize) < end);
        self.s.at.drain(i0..i1);
        for j in from..end { (self.s.ins[j], self.s.to[j]) = new.get(j - from).copied().unwrap_or((EMPTY, 0)); }
    }
    /// Behind places that are empty. One with an `a` is a `MARK`: a loop starts or ends.
    fn skip(&self, mut k: usize) -> usize { while self.s.ins.get(k).is_some_and(empty) { k += 1; } k }
    fn back(&self, k: usize) -> Option<usize> { (0..k).rev().find(|j| !empty(&self.s.ins[*j])) }
    /// Does it go on at the label `l` from `k`? The end of a loop jumps to its start, as do branches in it that have nothing else to do.
    fn leads(&self, mut k: usize, l: u32) -> bool {
        loop { match self.s.ins.get(k) { Some(i) if matches!(i.op, op::LABEL | op::JMP) && i.a == l => return true, Some(i) if i.op == op::LABEL || empty(i) => k += 1, _ => return false } }
    }
    /// A shift by a known number of bits that is not too large, or an unsigned division that is one.
    fn shifts(&self, i: &Inst) -> bool {
        if i.ty == NONE || mods(i.ty) != 0 || !is_int(i.ty) || matches!(i.ty, t::I128 | t::U128) { return false; }
        let Some(c) = self.cval(i.b) else { return false };
        match i.op {
            op::SHL | op::SHR => (0..8i64 << (kind(self.g, i.ty) & 3)).contains(&c),
            op::DIV | op::REM => !is_signed(i.ty) && c > 0 && c & (c - 1) == 0,
            _ => false,
        }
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
                o if (cheap(if s.wraps { crate::cg::wraps(o) } else { o }) || self.shifts(&i)) && !float(i.ty) && a.calc.len() < EXTRA => {
                    // It goes in front of what was set already.
                    let mut late = false;
                    each_ref(&mut { i }, &mut [], |r| late |= rk(*r) == LOC && a.sets.iter().any(|j| s.ins[*j as usize].a == ri(*r) as u32));
                    if late || o == op::CAST && (float(i.b) || i.ty == NONE || mods(i.ty) == 0 && !is_int(i.ty)) { return None; }
                    a.calc.push(k as u32);
                }
                _ => { a.end = k; return Some(a); }
            }
            k += 1;
        }
    }
}
impl State {
    /// Instruction `k` uses nothing any more.
    pub fn uncount(&mut self, k: usize) {
        let (to, locals) = (&mut self.to, &mut self.locals);
        each_ref(&mut { self.ins[k] }, &mut self.extra, |r| match rk(*r) { TMP => to[ri(*r)] -= 1, LOC => locals[ri(*r)].reads -= 1, _ => {} });
    }
    /// Is there a change of what is due in a panic close behind `k`? It is noted by the number of the instruction.
    fn due_near(&self, k: usize) -> bool { let i = self.due.partition_point(|d| (d.0 as usize) < k); self.due.get(i).is_some_and(|d| (d.0 as usize) < k + 16) }
}

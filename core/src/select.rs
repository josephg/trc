//! A choice between values without a jump. `if x < y { n = x; }` is a jump that a processor guesses, and when a program
//! works on data that has no pattern it guesses wrong half of the time, for about 15 cycles each. Where there is little
//! to do in the arms, both are computed, and an instruction that copies a register or leaves it alone picks one of them
//! (`cmov`, `csel`).
use super::*;

/// How many instructions are computed that may not be needed, and how many locals depend on the outcome.
const EXTRA: usize = 3;
const PICKS: usize = 2;
/// Of a `SET`: it happens if the `WHEN` before it says yes, or no. Those for yes come first.
pub const IF: u16 = 1;
pub const UNLESS: u16 = 2;

pub const EMPTY: Inst = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };

/// A short list of instructions, each with what goes to its `x`, that needs no memory of its own. What is pushed has to
/// fit.
#[derive(Clone, Copy)]
struct Few<const N: usize> {
    n: usize,
    l: [(u32, u16); N],
}
impl<const N: usize> Default for Few<N> {
    fn default() -> Self {
        Few { n: 0, l: [(0, 0); N] }
    }
}
impl<const N: usize> std::ops::Deref for Few<N> {
    type Target = [(u32, u16)];
    fn deref(&self) -> &[(u32, u16)] {
        &self.l[..self.n]
    }
}
impl<const N: usize> Few<N> {
    fn push(&mut self, j: u32, x: u16) {
        self.l[self.n] = (j, x);
        self.n += 1;
    }
    /// Those of `l` that `f` takes, for `x`.
    fn add(&mut self, l: &[(u32, u16)], x: u16, f: impl Fn(u32) -> bool) {
        for &(j, _) in l {
            if f(j) {
                self.push(j, x);
            }
        }
    }
}

/// One side of a branch: what it computes, then the locals that it sets.
#[derive(Default)]
struct Arm {
    calc: Few<EXTRA>,
    sets: Few<PICKS>,
    /// The first instruction behind it.
    end: usize,
}

pub fn empty(i: &Inst) -> bool {
    i.op == op::NOP && i.a == 0
}
/// Costs little, and nothing happens if it is computed in vain.
pub const fn cheap(o: u8) -> bool {
    matches!(
        o,
        op::WMUL | op::WADD | op::WSUB | op::AND | op::OR | op::XOR | op::EQ
            ..=op::GE | op::NOT | op::WNEG | op::CAST | op::PADD | op::ELEM
    )
}

/// How far `may` looks.
const NEAR: usize = 24;
/// What an instruction means for `may`: there is more to do than that | nothing | the same if nobody needs it | the
/// others are what they are.
const STOPS: u8 = 0;
const PASS: u8 = 1;
const IDLE: u8 = 2;
const SETS: u8 = 3;
const JUMPS: u8 = 4;
const ENDS: u8 = 5;
const LOOK: [u8; 256] = {
    let mut l = [STOPS; 256];
    let mut o = 0;
    while o < READS.len() {
        if READS[o] & 8 != 0 {
            l[o] = IDLE;
        }
        if cheap(crate::cg::wraps(o as u8)) {
            l[o] = PASS;
        }
        o += 1;
    }
    (l[op::NOP as usize], l[op::DIV as usize], l[op::REM as usize], l[op::SHL as usize], l[op::SHR as usize]) =
        (PASS, PASS, PASS, PASS, PASS);
    (l[op::SET as usize], l[op::JMP as usize], l[op::LABEL as usize]) = (SETS, JUMPS, ENDS);
    l
};

impl Inl<'_> {
    /// Changes the branches of the body in `ins` that only choose.
    pub fn selects(&mut self, wraps: bool) {
        self.s.wraps = wraps;
        for n in 0..self.s.brs.len() {
            let k = self.s.brs[n] as usize;
            // It may be gone by now.
            if !matches!(self.s.ins[k].op, op::BRT | op::BRF) {
                continue;
            }
            if !self.may(k) || self.s.due_near(k) {
                continue;
            }
            if std::mem::take(&mut self.s.moved) {
                self.s.at.sort_by_key(|a| a.i);
            }
            self.s.unneeded(k.saturating_sub(4), k + NEAR);
            self.choose(k);
        }
    }
    /// Is there little behind the branch at `k`? A quick look that saves the walks for most branches.
    fn may(&self, k: usize) -> bool {
        let to = self.s.ins[k].b;
        // Where the second arm ends, once it has begun.
        let (mut found, mut end) = (false, NONE);
        let mut j = k + 1;
        while j < self.s.ins.len().min(k + NEAR) {
            let i = &self.s.ins[j];
            j += 1;
            match LOOK[i.op as usize] {
                STOPS => return false,
                SETS => found = true,
                IDLE => {
                    if self.s.to[j - 1] != 0 {
                        return false;
                    }
                }
                JUMPS => {
                    if end != NONE || self.s.refs[to as usize] != 1 {
                        return false;
                    }
                    j = self.skip(j);
                    if !self.s.ins.get(j).is_some_and(|x| x.op == op::LABEL && x.a == to) {
                        return false;
                    }
                    end = i.a;
                    j += 1;
                }
                ENDS => {
                    return if end == NONE {
                        found || i.a == to
                    } else {
                        found && i.a == end
                    }
                }
                _ => {}
            }
        }
        false
    }
    fn choose(&mut self, k: usize) {
        let i = self.s.ins[k];
        // A branch to where it goes on anyway.
        if self.leads(k + 1, i.b) {
            self.s.uncount(k);
            self.s.ins[k] = EMPTY;
            self.s.refs[i.b as usize] -= 1;
            return;
        }
        if i.a == NOREF || rk(i.a) != TMP {
            return;
        }
        let Some(one) = self.arm(k + 1) else { return };
        let next = self.s.ins.get(one.end).copied().unwrap_or(EMPTY);
        // Without an `else`, or with one.
        let two = if self.leads(one.end, i.b) {
            Arm::default()
        } else {
            if next.op != op::JMP || self.s.refs[i.b as usize] != 1 {
                return;
            }
            let l = self.skip(one.end + 1);
            if !self.s.ins.get(l).is_some_and(|x| x.op == op::LABEL && x.a == i.b) {
                return;
            }
            let Some(two) = self.arm(l + 1) else { return };
            if !self.leads(two.end, next.a) {
                return;
            }
            two
        };
        let of = |j: u32| self.s.ins[j as usize].a;
        // What both set gets the value of the second first, and then that of the first if need be.
        let both = |j: u32| one.sets.iter().any(|i| of(i.0) == of(j));
        let mut early = Few::<PICKS>::default();
        early.add(&two.sets, 0, both);
        let reads = |j: u32, l: &[(u32, u16)]| {
            let mut found = false;
            let mut x = self.s.ins[j as usize];
            each_ref(&mut x, &mut [], |r| found |= rk(*r) == LOC && l.iter().any(|j| of(j.0) == ri(*r) as u32));
            found
        };
        let c = ri(i.a);
        // The test moves along, so that it is right before what reads it.
        let moves = self.back(k) == Some(c)
            && self.s.to[c] == 1
            && match self.s.ins[c].op {
                op::EQ..=op::GE => kind(self.g, self.s.ins[c].ty) & FL == 0,
                o => o == op::ISVAR,
            };
        // What its own arm sets before, and it reads, would come later than it: `w = 0; x = w`.
        let hasty = |(n, j): (usize, &(u32, u16))| early.iter().any(|e| e.0 == j.0) && reads(j.0, &two.sets[..n]);
        if one.sets.iter().chain(two.sets.iter()).any(|j| reads(j.0, &early))
            || moves && reads(c as u32, &early)
            || two.sets.iter().enumerate().any(hasty)
        {
            early.n = 0;
        }
        let mut late = Few::<PICKS>::default();
        late.add(&two.sets, 0, |j| !early.iter().any(|x| x.0 == j));
        if one.sets.len() + late.len() == 0
            || one.sets.len() + late.len() > PICKS
            || one.calc.len() + two.calc.len() > EXTRA
        {
            return;
        }

        // `BRF` jumps around the first arm if the test says no. Those for yes come first, whichever arm they are from:
        // `expand` makes jumps of this again, and takes what follows one for no to be in the same arm. Only those of
        // one arm happen, so it does not matter for them which are first.
        let (yes, no) = if i.op == op::BRF {
            (&one.sets, &late)
        } else {
            (&late, &one.sets)
        };
        let mut l = Few::<{ EXTRA + 2 * PICKS + 2 }>::default();
        for x in [&one.calc[..], &two.calc, &early] {
            l.add(x, 0, |_| true);
        }
        if moves {
            l.push(c as u32, 0);
        }
        l.push(k as u32, 0);
        l.add(yes, IF, |_| true);
        l.add(no, UNLESS, |_| true);
        let from = if moves { c } else { k };
        let mut new = [(EMPTY, 0); EXTRA + 2 * PICKS + 2];
        for (new, &(j, x)) in new.iter_mut().zip(l.iter()) {
            let mut n = self.s.ins[j as usize];
            if j == k as u32 {
                (n.op, n.b) = (op::WHEN, 0);
            }
            if n.op == op::SET {
                n.x = x;
            } else if self.s.wraps {
                n.op = crate::cg::wraps(n.op);
            }
            each_ref(&mut n, &mut [], |r| {
                if rk(*r) == TMP {
                    if let Some(p) = l.iter().position(|x| x.0 as usize == ri(*r)) {
                        *r = mk(TMP, (from + p) as u32);
                    }
                }
            });
            // A reference is not 0, and a value computed in vain may be: neither the type before nor after may say so.
            if n.op == op::CAST && one.calc.iter().chain(two.calc.iter()).any(|p| p.0 == j) {
                (n.ty, n.b) = (plain(n.ty), plain(Ty::of_bits(n.b)).bits());
            }
            *new = (n, self.s.to[j as usize]);
        }
        let end = if two.end != 0 { two.end } else { one.end };
        self.s.refs[i.b as usize] -= 1;
        if two.end != 0 {
            self.s.refs[next.a as usize] -= 1;
        }
        // Arithmetic without checks has no place of its own.
        let i0 = self.s.at.partition_point(|a| (a.i as usize) < from);
        let i1 = self.s.at.partition_point(|a| (a.i as usize) < end);
        self.s.at.drain(i0..i1);
        for j in from..end {
            (self.s.ins[j], self.s.to[j]) = new.get(j - from).copied().unwrap_or((EMPTY, 0));
        }
    }
    /// Behind places that are empty. One with an `a` is a `MARK`: a loop starts or ends.
    fn skip(&self, mut k: usize) -> usize {
        while self.s.ins.get(k).is_some_and(empty) {
            k += 1;
        }
        k
    }
    fn back(&self, k: usize) -> Option<usize> {
        (0..k).rev().find(|j| !empty(&self.s.ins[*j]))
    }
    /// Does it go on at the label `l` from `k`? The end of a loop jumps to its start, as do branches in it that have
    /// nothing else to do.
    fn leads(&self, mut k: usize, l: u32) -> bool {
        loop {
            match self.s.ins.get(k) {
                Some(i) if matches!(i.op, op::LABEL | op::JMP) && i.a == l => return true,
                Some(i) if i.op == op::LABEL || empty(i) => k += 1,
                _ => return false,
            }
        }
    }
    /// A shift by a known number of bits that is not too large, or an unsigned division that is one.
    fn shifts(&self, i: &Inst) -> bool {
        if i.ty == Ty::NONE || mods(i.ty) != 0 || !is_int(i.ty) || matches!(i.ty, t::I128 | t::U128) {
            return false;
        }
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
        let float = |t: Ty| t != Ty::NONE && mods(t) == 0 && kind(g, t) & FL != 0;
        loop {
            k = self.skip(k);
            let i = *s.ins.get(k)?;
            match i.op {
                op::SET => {
                    let l = &s.locals[i.a as usize];
                    if l.flags & MEM != 0
                        || l.reads == 0
                        || float(l.ty)
                        || rk(i.b) == TMP && float(s.ins[ri(i.b)].ty)
                        || a.sets.len() == PICKS
                    {
                        return None;
                    }
                    a.sets.push(k as u32, 0);
                }
                o if (cheap(if s.wraps { crate::cg::wraps(o) } else { o }) || self.shifts(&i))
                    && !float(i.ty)
                    && a.calc.len() < EXTRA =>
                {
                    // It goes in front of what was set already.
                    let mut late = false;
                    each_ref(&mut { i }, &mut [], |r| {
                        late |= rk(*r) == LOC && a.sets.iter().any(|j| s.ins[j.0 as usize].a == ri(*r) as u32)
                    });
                    if late
                        || o == op::CAST
                            && (float(Ty::of_bits(i.b)) || i.ty == Ty::NONE || mods(i.ty) == 0 && !is_int(i.ty))
                    {
                        return None;
                    }
                    a.calc.push(k as u32, 0);
                }
                _ => {
                    a.end = k;
                    return Some(a);
                }
            }
            k += 1;
        }
    }
}
impl State {
    /// Takes away what only computes for nobody from `from` to `to`, as the second walk does, so that the arms are what
    /// is left in the end.
    fn unneeded(&mut self, from: usize, to: usize) {
        for k in (from..to.min(self.ins.len())).rev() {
            let i = self.ins[k];
            let gone = if READS[i.op as usize] & 8 != 0 {
                self.to[k] == 0
            } else {
                i.op == op::SET && self.locals[i.a as usize].reads == 0 && self.locals[i.a as usize].flags & MEM == 0
            };
            if !gone {
                continue;
            }
            self.uncount(k);
            self.ins[k] = EMPTY;
        }
    }
    /// Instruction `k` uses nothing any more.
    pub fn uncount(&mut self, k: usize) {
        let (to, locals) = (&mut self.to, &mut self.locals);
        each_ref(&mut { self.ins[k] }, &mut self.extra, |r| match rk(*r) {
            TMP => to[ri(*r)] -= 1,
            LOC => locals[ri(*r)].reads -= 1,
            _ => {}
        });
    }
    /// Is there a change of what is due in a panic close behind `k`? It is noted by the number of the instruction.
    fn due_near(&self, k: usize) -> bool {
        let i = self.due.partition_point(|d| (d.0 as usize) < k);
        self.due.get(i).is_some_and(|d| (d.0 as usize) < k + 16)
    }
}

//! Matches the arguments of a call against a rule.
use super::*;

/// Expansions within expansions, as many as rustc allows.
/// In a captured range: its first (last) token is the second (first) half of a `>>`.
pub(super) const HALF: u32 = 1 << 31;
/// With `HALF`: the token is a `>>=`, split into `>`, `>` and `=`, and both of the first are used up here.
pub(super) const BOTH: u32 = 1 << 30;

#[derive(Clone, Copy)]
pub(super) struct Th {
    ip: u32,
    ev: u32,
}

/// What happened to a matcher, newest first: `prev`, then (variable, start, end), (ENTER | repetition), (ITER |
/// repetition).
#[derive(Clone, Copy)]
pub(super) struct Ev {
    prev: u32,
    what: u32,
    a: u32,
    b: u32,
}
const ENTER: u32 = 1 << 30;
const ITER: u32 = 1 << 31;

impl<'g> X<'g> {
    fn event(&mut self, prev: u32, what: u32, a: u32, b: u32) -> u32 {
        self.ev.push(Ev { prev, what, a, b });
        self.ev.len() as u32 - 1
    }
    /// Matches `s..e` against one rule, like rustc: all ways at once, but only one of them may meet a fragment.
    /// `LOOKS`: after an error, to find in `seen` the step at which it ends.
    pub(super) fn run<const LOOKS: bool>(&mut self, arm: &Arm, s: u32, e: u32, call: u32) -> bool {
        let g = self.g;
        let mut sk = skim(g);
        let mut q = s;
        self.ev.clear();
        self.cur.clear();
        self.cur.push(Th { ip: 0, ev: NONE });
        loop {
            // While there is only one way, it needs no lists.
            if !LOOKS && self.cur.len() == 1 && !sk.half {
                let mut th = self.cur[0];
                loop {
                    let Sign { is: t, tokens: n } = if q == e {
                        Sign { is: k::EOF, tokens: 0 }
                    } else {
                        g.glued(q, g.rawed(norm(g.tok(q)), q))
                    };
                    match arm.ops[th.ip as usize] {
                        Op::Tok(x) if x == t || x & t.kind() == k::STR && g.same_doc(x, t) || same_word(x, t) => q += n,
                        Op::Open(x) if x == t.kind() => q += 1,
                        Op::Frag(kind, v) if q != e && sk.starts(kind, q) => {
                            let a = q;
                            q = sk.frag(kind, q);
                            th.ev = self.event(th.ev, v, a, q | sk.used());
                            if sk.half {
                                th.ip += 1;
                                break;
                            }
                        }
                        Op::Name(x, p) if g.rawed(x, p) == t || same_word(g.rawed(x, p), t) => q += 1,
                        Op::Tok(_) | Op::Name(..) | Op::Open(_) | Op::Frag(..) => {
                            self.far = self.far.max(q);
                            return false;
                        }
                        Op::Sep(x) if x != t => th.ip += 1,
                        Op::End => {
                            if q == e {
                                self.matched(arm, th.ev);
                            } else {
                                self.far = self.far.max(q);
                            }
                            return q == e;
                        }
                        _ => break,
                    }
                    th.ip += 1;
                }
                self.cur[0] = th;
            }
            let Sign { is: t, tokens: n } = if q == e {
                Sign { is: k::EOF, tokens: 0 }
            } else {
                g.glued(q, g.rawed(norm(sk.t(q)), q))
            };
            let mut ends = 0;
            let mut end = NONE;
            self.nxt.clear();
            self.bb.clear();
            while let Some(mut th) = self.cur.pop() {
                loop {
                    if LOOKS {
                        self.look(arm, th.ip);
                    }
                    match arm.ops[th.ip as usize] {
                        Op::Tok(x) => {
                            if x == t || x & t.kind() == k::STR && g.same_doc(x, t) || same_word(x, t) {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::Name(x, p) => {
                            if g.rawed(x, p) == t || same_word(g.rawed(x, p), t) {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::Open(x) => {
                            if x == t.kind() {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::Frag(kind, _) => {
                            if q != e && sk.starts(kind, q) {
                                self.bb.push(th);
                            }
                            break;
                        }
                        Op::Seq { end, id, opt } => {
                            let ev = self.event(th.ev, ENTER | id, 0, 0);
                            if opt {
                                self.cur.push(Th { ip: end, ev });
                            }
                            th = Th { ip: th.ip + 1, ev: self.event(ev, ITER | id, 0, 0) };
                        }
                        Op::Again { first, id, once } => {
                            self.cur.push(Th { ip: th.ip + 1, ev: th.ev });
                            if once {
                                break;
                            }
                            th = Th { ip: first, ev: self.event(th.ev, ITER | id, 0, 0) };
                        }
                        Op::Sep(x) => {
                            self.cur.push(Th { ip: th.ip + 2, ev: th.ev });
                            if x == t {
                                self.nxt.push(Th { ip: th.ip + 1, ev: th.ev });
                            }
                            break;
                        }
                        Op::After { first, id } => th = Th { ip: first, ev: self.event(th.ev, ITER | id, 0, 0) },
                        Op::End => {
                            if q == e {
                                ends += 1;
                                end = th.ev;
                            }
                            break;
                        }
                    }
                }
            }
            if q == e {
                if ends > 1 {
                    fail(call, "ambiguity: multiple successful parses");
                }
                if ends == 1 {
                    self.matched(arm, end);
                } else {
                    self.far = e;
                }
                return ends == 1;
            }
            match (self.nxt.len(), self.bb.len()) {
                (0, 0) => {
                    self.far = self.far.max(q);
                    return false;
                }
                (_, 0) => {
                    std::mem::swap(&mut self.room.cur, &mut self.room.nxt);
                    if sk.half {
                        (sk.half, sk.eq) = (false, false);
                    }
                    q += n;
                }
                (0, 1) => {
                    let th = self.bb[0];
                    let Op::Frag(kind, v) = arm.ops[th.ip as usize] else {
                        unreachable!()
                    };
                    let a = q | sk.used();
                    if sk.half && matches!(kind, fr::TT) {
                        q += 1;
                        (sk.half, sk.eq) = (false, false);
                    } else {
                        q = sk.frag(kind, q);
                    }
                    let b = q | sk.used();
                    let ev = self.event(th.ev, v, a, b);
                    self.cur.push(Th { ip: th.ip + 1, ev });
                }
                _ => fail(call, "local ambiguity when calling macro: multiple parsing options"),
            }
        }
    }
    /// Like rustc: the last way that is left at each token tells what is expected there, but not that the end is.
    fn look(&mut self, arm: &Arm, step: u32) {
        let is_last = self.cur.is_empty() && !matches!(arm.ops[step as usize], Op::End);
        if self.seen.is_none() || is_last {
            self.seen = Some(step);
        }
    }
    /// The rule that takes most of `given`, and the step of it that does not fit, each by its number.
    #[cold]
    pub(super) fn stuck(&mut self, m: &Macro, given: std::ops::Range<u32>, call: u32) -> Option<no_rule::Stuck> {
        let mut best = None;
        let mut farthest = None;
        for (rule, arm) in m.arms.iter().enumerate() {
            (self.seen, self.far) = (None, given.start);
            if self.run::<true>(arm, given.start, given.end, call) {
                return None;
            }
            if farthest.is_none_or(|farthest| self.far > farthest) {
                farthest = Some(self.far);
                best = self.seen.map(|step| no_rule::Stuck { rule, step: step as usize });
            }
        }
        best
    }
    fn matched(&mut self, arm: &Arm, mut ev: u32) {
        while self.lv.len() < arm.nlv {
            self.lv.push(vec![]);
        }
        for l in &mut self.lv[..arm.nlv] {
            l.clear();
        }
        self.order.clear();
        while ev != NONE {
            self.order.push(ev);
            ev = self.ev[ev as usize].prev;
        }
        for i in (0..self.order.len()).rev() {
            let Ev { what, a, b, .. } = self.ev[self.order[i] as usize];
            if what & (ENTER | ITER) == 0 {
                let v = &arm.vars[what as usize];
                self.lv[(v.base + v.depth) as usize].push((a, b));
                continue;
            }
            let r = &arm.reps[(what & !(ENTER | ITER)) as usize];
            for v in &r.vars {
                let l = (arm.vars[*v as usize].base + r.depth) as usize;
                if what & ENTER != 0 {
                    let n = self.lv[l + 1].len() as u32;
                    self.lv[l].push((n, 0));
                } else {
                    self.lv[l].last_mut().unwrap().1 += 1;
                }
            }
        }
    }
}

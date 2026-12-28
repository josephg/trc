//! Ways out of a body or a loop that end alike. Each `?`, `return` and `break` drops all that is due then, so without
//! this the code of a fn grows with the square of its size. Once `elab` has said what is left at each `DROP`, an
//! earlier way out jumps into the last one that it ends like: always forward, so nothing has to live longer for it, and
//! there is no flag that was not there before. With many values due even writing these drops takes too long. A `return`
//! or `?` jumps to a chain of drops then, which `far_ends` writes behind the body: from the last value to the first
//! one, and each way out comes in where it belongs. If such a value was moved on some ways only, it gets a flag.
use super::drops::{Own, Sch};
use super::*;

/// So many later ones are looked at.
const NEAR: usize = 4;
/// What two ways out have in common: the first one is left out from here on, and goes on at that instruction of the
/// other instead.
struct Common {
    from: u32,
    to: u32,
}

/// With more values due than this, a `return` uses the common chain.
const MANY: usize = 32;

impl Fx<'_> {
    /// Are so many values due that a `return` had better not drop them itself?
    #[inline]
    pub(super) fn far(&self) -> bool {
        self.due() > MANY && self.far1()
    }
    #[cold]
    #[inline(never)]
    fn far1(&self) -> bool {
        !self.dead && !self.cmode && self.coro.out == Ty::NONE && self.quiet_due()
    }
    /// `return` ends like this, with nothing left to do but the drops: jumps to them. Not if another one ends in
    /// another way.
    pub(super) fn to_far(&mut self, end: Inst) -> bool {
        let same = |x: &Inst| (x.op, x.ty, x.a, x.b) == (end.op, end.ty, end.a, end.b);
        if !self.b.far.end.as_ref().is_none_or(same) {
            return false;
        }
        self.b.far.end = Some(end);
        let l = self.in_order();
        let (at, far) = (self.pos(), &mut self.b.far);
        let same = far.last.iter().zip(&l).take_while(|(a, b)| a.0 == **b).count();
        far.last.truncate(same);
        for s in &l[same..] {
            let next = far.last.last().map_or(NONE, |x| x.1);
            far.drops.push((*s, next, at));
            far.last.push((*s, far.drops.len() as u32 - 1));
        }
        let to = far.last.last().unwrap().1;
        far.jumps.push((at, to));
        self.raw(op::JMP, 0, t::UNIT, 0, 0);
        self.dead = true;
        true
    }
    /// The locals that keep what a `return` gives, a scalar or a fat pointer, while it drops.
    pub(super) fn far_gives(&mut self, ty: Ty, fat: bool, a: Ref, b: Ref) -> (Ref, Ref) {
        let l = match self.b.far.gives {
            Some(l) => l,
            None => {
                let l = self.newlocal(Ty::NONE, 0);
                self.newlocal(Ty::NONE, 0);
                self.b.far.gives = Some(l);
                l
            }
        };
        self.b.locals[l as usize].ty = if fat { t::USIZE } else { ty };
        self.b.locals[l as usize + 1].ty = t::USIZE;
        let mut give = |k: u32, v: Ref| {
            if v == NOREF {
                NOREF
            } else {
                self.set(l + k, v);
                mk(LOC, l + k)
            }
        };
        (give(0, a), give(1, b))
    }
    /// Behind the body: the chain that `to_far` jumps to.
    #[inline]
    pub(super) fn far_ends(&mut self) {
        if !self.b.far.jumps.is_empty() {
            self.far_ends1();
        }
    }
    #[cold]
    #[inline(never)]
    fn far_ends1(&mut self) {
        let far = std::mem::take(&mut self.b.far);
        let mut label = vec![0; far.drops.len()];
        for &(at, to) in &far.jumps {
            if label[to as usize] == 0 {
                label[to as usize] = self.label();
            }
            self.b.labels[label[to as usize] as usize].refs += 1;
            self.b.insts[at as usize].a = label[to as usize];
        }
        // What is due after each, for a panic in it. The drops here are no news for `note_due`.
        let unw = std::mem::replace(&mut self.unw, false);
        let drops = |f: &Self, s: &Sch| s.own() == Own::Env || f.nd(s.ty());
        let mut after = vec![NONE; far.drops.len()];
        let mut nodes = vec![NONE; far.drops.len()];
        for (i, (s, next, _)) in far.drops.iter().enumerate() {
            after[i] = if *next == NONE { NONE } else { nodes[*next as usize] };
            nodes[i] = if unw && drops(self, s) {
                self.b.nodes.push(Node { up: after[i], ..s.node() });
                self.b.nodes.len() as u32 - 1
            } else {
                after[i]
            };
        }
        // Each comes behind those that go on with it, so all jumps lead forward.
        let last = far.drops.len() - 1;
        for i in (0..=last).rev() {
            let (s, next, _) = far.drops[i];
            if label[i] != 0 {
                self.bind(label[i]);
            }
            if self.dead {
                continue;
            }
            if drops(self, &s) {
                self.drop_far(s);
                if unw {
                    let at = self.last_call;
                    self.b.due.push((at, after[i]));
                }
            }
            if next == NONE || next as usize + 1 != i {
                if next == NONE {
                    self.far_end(far.end.unwrap());
                } else {
                    if label[next as usize] == 0 {
                        label[next as usize] = self.label();
                    }
                    self.jmp(label[next as usize]);
                }
            }
        }
        self.unw = unw;
        (self.dead, self.ghost) = (true, false);
        self.again_due();
    }
    fn far_end(&mut self, end: Inst) {
        for r in [end.a, end.b] {
            if r != NOREF {
                self.u(r);
            }
        }
        self.raw(end.op, end.x, end.ty, end.a, end.b);
        self.dead = true;
    }
    /// Behind `elab`.
    #[inline]
    pub(super) fn share_ends(&mut self) {
        if self.b.outs.len() > 1 && self.coro.out == Ty::NONE && !self.cmode {
            self.share_ends1();
        }
    }
    #[inline(never)]
    fn share_ends1(&mut self) {
        let outs = std::mem::take(&mut self.b.outs);
        let b = &mut self.b;
        let nodes = alike(&b.nodes);
        let ends: Vec<Out> = outs
            .into_iter()
            .filter(|o| {
                b.insts
                    .get(o.end as usize)
                    .is_some_and(|i| matches!(i.op, op::RET | op::RETG | op::JMP))
            })
            .collect();
        // Of each instruction that another way goes on at: where that is now, and its label.
        let mut moved: std::collections::HashMap<u32, u32> = Default::default();
        let mut found = vec![];
        for (k, o) in ends.iter().enumerate() {
            let same = |x: &&Out| {
                let (i, j) = (b.insts[o.end as usize], b.insts[x.end as usize]);
                (i.op, i.ty, i.a, i.b) == (j.op, j.ty, j.a, j.b)
            };
            // Nothing jumps into a loop.
            let outside = |x: &&Out| {
                b.loops
                    .iter()
                    .all(|l| !(l.start..l.end).contains(&x.end) || (l.start..l.end).contains(&o.end))
            };
            let best = ends[k + 1..]
                .iter()
                .take(NEAR)
                .filter(same)
                .filter(outside)
                .filter_map(|x| common(b, &nodes, *o, *x))
                .min_by_key(|c| c.from);
            found.push(best);
        }
        // The last ones first: where they go on is known then.
        for (o, c) in ends.iter().zip(&found).rev() {
            let Some(c) = c else { continue };
            // Both have the same instructions there, so this is in step; that one may have moved on as well.
            let now = |moved: &std::collections::HashMap<u32, u32>, j: u32| moved.get(&j).copied().unwrap_or(j);
            let to = now(&moved, c.to);
            // Who jumps into what is left out here goes on where this does.
            for i in c.from..o.end {
                if slot(b, i) {
                    let j = now(&moved, i - c.from + c.to);
                    moved.insert(i, j);
                }
            }
            let l = if b.insts[to as usize].op == op::LABEL {
                b.insts[to as usize].a
            } else {
                let l = b.labels.len() as u32;
                b.labels.push(Lab { refs: 0, alias: 0 });
                b.insts[to as usize] = Inst { op: op::LABEL, uses: 0, x: 0, ty: t::UNIT, a: l, b: 0 };
                l
            };
            b.labels[l as usize].refs += 1;
            for i in c.from..=o.end {
                leave_out(b, i as usize);
            }
            b.insts[c.from as usize] = Inst { op: op::JMP, uses: 0, x: 0, ty: t::UNIT, a: l, b: 0 };
        }
    }
}
/// Room for a label, which stands before each drop on a way out.
fn slot(b: &Body, i: u32) -> bool {
    let x = b.insts[i as usize];
    x.op == op::NOP && x.x == 0
}
fn leave_out(b: &mut Body, i: usize) {
    let x = b.insts[i];
    let refs = match x.op {
        op::DROP | op::PADD => [x.a, NOREF],
        op::RET | op::RETG => [x.a, x.b],
        _ => [NOREF; 2],
    };
    for r in refs {
        if r != NOREF && rk(r) == TMP {
            let y = &mut b.insts[ri(r)];
            if y.uses != 255 && y.uses != 0 {
                y.uses -= 1;
            }
        }
    }
    if x.op == op::DROP {
        b.ncalls -= 1;
        b.ndrops -= 1;
    }
    if x.op == op::JMP {
        b.labels[x.a as usize].refs -= 1;
    }
    b.insts[i] = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };
}
/// For each node the first one that says the same, with all that is due after it.
fn alike(nodes: &[Node]) -> Vec<u32> {
    let mut first: std::collections::HashMap<(u32, u32, u32, u32, u32, u32), u32> = Default::default();
    let mut l: Vec<u32> = Vec::with_capacity(nodes.len());
    for (i, n) in nodes.iter().enumerate() {
        let up = if n.up == NONE { NONE } else { l[n.up as usize] };
        l.push(*first.entry((n.ty.bits(), n.p, n.off, n.x, n.b, up)).or_insert(i as u32));
    }
    l
}
/// How far do two ways out agree, seen from their ends? Both have the same instructions there, but for the temporaries
/// that they make on the way.
fn common(b: &Body, nodes: &[u32], o: Out, x: Out) -> Option<Common> {
    let due = |i: u32| {
        let k = b.due.partition_point(|d| d.0 <= i);
        if k == 0 || b.due[k - 1].1 == NONE {
            NONE
        } else {
            nodes[b.due[k - 1].1 as usize]
        }
    };
    let list = |at: u32, n: u32| &b.extra[at as usize..(at + n) as usize];
    let (mut i, mut j) = (o.end, x.end);
    let (mut best, mut drops) = (None, 0);
    // The temporary that the drop before which we are is about, in both.
    let mut made: Option<(u32, u32)> = None;
    while i > o.start && j > x.start {
        (i, j) = (i - 1, j - 1);
        let (p, q) = (b.insts[i as usize], b.insts[j as usize]);
        if p.op != q.op || p.x != q.x || p.ty != q.ty {
            break;
        }
        match p.op {
            op::NOP => {
                if drops != 0 && made.is_none() && slot(b, j) {
                    best = Some(Common { from: i, to: j });
                }
            }
            op::PADD if made == Some((i, j)) && (p.a, p.b) == (q.a, q.b) => made = None,
            op::DSET => {
                if p.b != q.b
                    || if p.b > 1 {
                        list(p.a, p.b) != list(q.a, q.b)
                    } else {
                        p.a != q.a
                    }
                {
                    break;
                }
            }
            op::DROP => {
                if made.is_some() {
                    break;
                }
                drops += 1;
                if matches!(p.left(), Left::Parts(_)) {
                    let n = 1 + 2 * b.extra[p.b as usize];
                    if n != 1 + 2 * b.extra[q.b as usize] || list(p.b, n) != list(q.b, n) {
                        break;
                    }
                } else if p.b != q.b {
                    break;
                }
                if due(i) != due(j) {
                    break;
                }
                if p.a != q.a {
                    if rk(p.a) != TMP || rk(q.a) != TMP {
                        break;
                    }
                    made = Some((ri(p.a) as u32, ri(q.a) as u32));
                }
            }
            _ => break,
        }
    }
    best
}

//! In which order the instructions are written, and where loops are. The optimiser wants that jumps lead forward, but
//! for those to the beginning of a loop that they are in, and that a loop is only entered there. Nearly all code of the
//! reader is so already; the rest is put in order block by block.

use crate::target::{no, Refused};
use derust_body::code::{Code, FnCode, Inst, Op};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Span {
    /// The first instruction of the loop.
    pub head: u32,
    /// Its place, and that behind the last one.
    pub from: u32,
    pub to: u32,
}

/// Lists that keep their memory from body to body.
#[derive(Default)]
pub struct Order {
    /// The instructions in the order in which they are written.
    pub run: Vec<u32>,
    /// By place in `run`: behind it goes this instruction, which does not stand there.
    pub go: Vec<(u32, u32)>,
    /// The outer ones first.
    pub loops: Vec<Span>,
    /// Did anything have to be moved?
    pub moved: bool,
    /// By instruction, its place in `run`, if they are not the same.
    place: Vec<u32>,
    /// Jumps that lead forward: from where to where.
    forward: Vec<(u32, u32)>,
    is_fine: bool,
}

pub fn targets(code: &Code, fun: &FnCode, x: Inst, mut each: impl FnMut(u32)) {
    match x.op {
        Op::Jump => each(fun.labels[x.a as usize].at),
        Op::Unless | Op::Exit => each(fun.labels[x.b as usize].at),
        Op::Switch => {
            for (_, label) in &code.cases[x.b as usize..][..x.n as usize] {
                each(fun.labels[label.index()].at)
            }
        }
        // Whoever calls it again goes on there.
        Op::Yield => each(fun.labels[fun.rests[x.b as usize].to.index()].at),
        _ => {}
    }
}
/// Does nothing go on behind it?
pub fn ends(op: Op) -> bool {
    matches!(op, Op::Jump | Op::Exit | Op::Return | Op::Yield | Op::Unreachable)
}

impl Order {
    /// The instructions as the reader wants them to run. Then `jump` for each that jumps, and `finish`.
    pub fn begin(&mut self, fun: &FnCode) {
        let count = fun.insts.len() as u32;
        self.run.clear();
        self.go.clear();
        self.loops.clear();
        self.place.clear();
        self.forward.clear();
        (self.moved, self.is_fine) = (false, true);
        if fun.order.is_empty() {
            self.run.extend(0..count);
            return;
        }
        for (from, to) in &fun.order {
            self.run.extend(*from..*to);
        }
        self.place.resize(count as usize, u32::MAX);
        for (place, inst) in self.run.iter().enumerate() {
            self.place[*inst as usize] = place as u32;
        }
    }
    /// The instruction at a place, one that may jump.
    pub fn jump(&mut self, code: &Code, fun: &FnCode, from: u32, x: Inst) {
        targets(code, fun, x, |inst| {
            let to = self.place_of(inst);
            if to > from {
                self.forward.push((from, to));
            } else if x.op == Op::Yield {
                // No jump, and so no loop: the next call finds its own way there.
            } else if let Some(span) = self.loops.iter_mut().find(|span| span.from == to) {
                span.to = from + 1;
            } else {
                self.loops.push(Span { head: inst, from: to, to: from + 1 });
                // Nobody falls in there, so one has to jump there from above.
                let before = to.checked_sub(1).map(|place| fun.insts[self.run[place as usize] as usize].op);
                if before.is_some_and(ends) && !self.forward.iter().any(|jump| jump.1 == to) {
                    self.is_fine = false;
                }
            }
        });
    }
    /// All jumps were told: finds the loops, and moves what does not stand as it should.
    pub fn finish(&mut self, code: &Code, fun: &FnCode) -> Result<(), Refused> {
        if self.loops.is_empty() {
            return Ok(());
        }
        self.loops.sort_unstable_by_key(|span| (span.from, std::cmp::Reverse(span.to)));
        if self.is_fine && self.is_nested() {
            return Ok(());
        }
        self.loops.clear();
        self.moved = true;
        self.by_blocks(code, fun)
    }
    pub fn place_of(&self, inst: u32) -> u32 {
        if self.place.is_empty() {
            inst
        } else {
            self.place[inst as usize]
        }
    }
    /// Do loops lie within one another or apart, and does nothing jump into one?
    fn is_nested(&self) -> bool {
        let is_apart = |a: &Span, b: &Span| b.from >= a.to || b.to <= a.to;
        let enters = |l: &Span, from: u32, to: u32| from < l.from && to > l.from && to < l.to;
        let loops = &self.loops;
        loops
            .iter()
            .enumerate()
            .all(|(i, a)| loops[i + 1..].iter().all(|b| is_apart(a, b)))
            && self
                .forward
                .iter()
                .all(|(from, to)| !loops.iter().any(|l| enters(l, *from, *to)))
    }

    /// Loops stay in one piece, with what is not in them behind; else what stood first comes first.
    #[cold]
    fn by_blocks(&mut self, code: &Code, fun: &FnCode) -> Result<(), Refused> {
        let run = std::mem::take(&mut self.run);
        let blocks = Blocks::of(self, code, fun, &run);
        let count = blocks.list.len();
        let back = blocks.back();
        let reached = blocks.reached();
        let mut before = vec![vec![]; count];
        for block in (0..count).filter(|block| reached[*block]) {
            for next in &blocks.list[block].next {
                before[*next].push(block);
            }
        }
        // The loop of each head: all from where one gets back to it.
        let mut heads: Vec<usize> = back.iter().map(|(_, head)| *head).collect();
        heads.sort_unstable();
        heads.dedup();
        let mut within: Vec<(usize, Vec<bool>, usize)> = vec![];
        for head in heads {
            let mut is = vec![false; count];
            is[head] = true;
            let mut todo: Vec<usize> = back.iter().filter(|(_, to)| *to == head).map(|(from, _)| *from).collect();
            while let Some(block) = todo.pop() {
                if !std::mem::replace(&mut is[block], true) {
                    todo.extend(&before[block]);
                }
            }
            let enters = |block: usize| block != head && before[block].iter().any(|from| !is[*from]);
            if (0..count).any(|block| is[block] && (enters(block) || block == 0 && head != 0)) {
                return no(Refused::Loop);
            }
            let size = is.iter().filter(|is| **is).count();
            within.push((head, is, size));
        }
        within.sort_by_key(|(.., size)| std::cmp::Reverse(*size));
        // By block the loops around it, the outermost first.
        let around: Vec<Vec<usize>> = (0..count)
            .map(|block| (0..within.len()).filter(|l| within[*l].1[block]).collect())
            .collect();
        let mut waits = vec![0; count];
        for block in (0..count).filter(|block| reached[*block]) {
            for next in blocks.list[block].next.iter().filter(|next| !back.contains(&(block, **next))) {
                waits[*next] += 1;
            }
        }
        let (mut ready, mut out, mut open) = (vec![0usize], vec![], Vec::<usize>::new());
        let mut left: Vec<usize> = within.iter().map(|(.., size)| *size).collect();
        while !ready.is_empty() {
            while open.last().is_some_and(|l| left[*l] == 0) {
                open.pop();
            }
            // The first that lies in all loops that are open.
            let fits = |i: &usize| around[ready[*i]].starts_with(&open);
            let i = (0..ready.len()).filter(fits).min_by_key(|i| ready[*i]).ok_or(Refused::Loop)?;
            let block = ready.swap_remove(i);
            for l in &around[block] {
                left[*l] -= 1;
            }
            open.clone_from(&around[block]);
            out.push(block);
            for next in blocks.list[block].next.iter().filter(|next| !back.contains(&(block, **next))) {
                waits[*next] -= 1;
                if waits[*next] == 0 {
                    ready.push(*next);
                }
            }
        }
        let mut place = vec![(0, 0); count];
        for (i, block) in out.iter().enumerate() {
            let Block { from, to, on, .. } = blocks.list[*block];
            place[*block] = (self.run.len() as u32, (self.run.len() + to - from) as u32);
            self.run.extend(&run[from..to]);
            if let Some(on) = on.filter(|on| out.get(i + 1) != Some(on)) {
                self.go.push((self.run.len() as u32 - 1, run[blocks.list[on].from]));
            }
        }
        for (head, is, _) in &within {
            let last = (0..count).filter(|block| is[*block]).map(|block| place[block].1).max();
            self.loops.push(Span {
                head: run[blocks.list[*head].from],
                from: place[*head].0,
                to: last.unwrap_or_default(),
            });
        }
        self.loops.sort_unstable_by_key(|span| (span.from, std::cmp::Reverse(span.to)));
        Ok(())
    }
}

struct Block {
    from: usize,
    to: usize,
    next: Vec<usize>,
    /// The one of `next` that is reached without a jump.
    on: Option<usize>,
}
struct Blocks {
    list: Vec<Block>,
}
impl Blocks {
    fn of(order: &Order, code: &Code, fun: &FnCode, run: &[u32]) -> Blocks {
        let mut begins = vec![false; run.len() + 1];
        begins[0] = true;
        for (place, inst) in run.iter().enumerate() {
            let x = fun.insts[*inst as usize];
            targets(code, fun, x, |to| begins[order.place_of(to) as usize] = true);
            if ends(x.op) || matches!(x.op, Op::Unless | Op::Switch) {
                begins[place + 1] = true;
            }
        }
        let from: Vec<usize> = (0..run.len()).filter(|place| begins[*place]).collect();
        let block_at = |place: usize| from.partition_point(|from| *from <= place) - 1;
        let block = |(i, begin): (usize, &usize)| {
            let to = from.get(i + 1).copied().unwrap_or(run.len());
            let x = fun.insts[run[to - 1] as usize];
            let on = (!ends(x.op) && to < run.len()).then_some(i + 1);
            let mut next: Vec<usize> = on.into_iter().collect();
            targets(code, fun, x, |inst| {
                let place = order.place_of(inst) as usize;
                // As in `Order::jump`.
                if x.op != Op::Yield || place >= to {
                    next.push(block_at(place))
                }
            });
            Block { from: *begin, to, next, on }
        };
        Blocks { list: from.iter().enumerate().map(block).collect() }
    }
    fn reached(&self) -> Vec<bool> {
        let (mut reached, mut todo) = (vec![false; self.list.len()], vec![0]);
        while let Some(block) = todo.pop() {
            if !std::mem::replace(&mut reached[block], true) {
                todo.extend(&self.list[block].next);
            }
        }
        reached
    }
    /// Jumps that lead back to a block that is on the way to them.
    fn back(&self) -> Vec<(usize, usize)> {
        #[derive(Clone, Copy, PartialEq)]
        enum State {
            New,
            OnTheWay,
            Done,
        }
        let mut state = vec![State::New; self.list.len()];
        let (mut back, mut stack) = (vec![], vec![(0usize, 0usize)]);
        state[0] = State::OnTheWay;
        while let Some((block, i)) = stack.pop() {
            let Some(&next) = self.list[block].next.get(i) else {
                state[block] = State::Done;
                continue;
            };
            stack.push((block, i + 1));
            match state[next] {
                State::New => {
                    state[next] = State::OnTheWay;
                    stack.push((next, 0));
                }
                State::OnTheWay => back.push((block, next)),
                State::Done => {}
            }
        }
        back
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use derust_body::code::{Label, Operand};

    const TRUE: u32 = 3 << 30;
    fn body(insts: &[(Op, u32, u32)], labels: &[u32]) -> FnCode {
        let unit = derust_traits::term::Global::new().unit();
        let inst = |&(op, a, b): &(Op, u32, u32)| Inst { a, b, ..Inst::of(op, unit) };
        FnCode {
            insts: insts.iter().map(inst).collect(),
            labels: labels.iter().map(|at| Label { at: *at }).collect(),
            ..FnCode::default()
        }
    }
    fn arrange(order: &mut Order, fun: &FnCode) -> Result<(), Refused> {
        let code = Code::default();
        order.begin(fun);
        for place in 0..order.run.len() {
            order.jump(&code, fun, place as u32, fun.insts[order.run[place] as usize]);
        }
        order.finish(&code, fun)
    }
    fn arranged(fun: &FnCode) -> Order {
        assert_eq!(Operand::of_bits(TRUE).bits(), TRUE);
        let mut order = Order::default();
        arrange(&mut order, fun).expect("it can be put in order");
        order
    }

    #[test]
    fn a_loop_that_stands_right_stays() {
        // 0: head, 1: unless out, 2: back, 3: out
        let fun = body(&[(Op::Nop, 0, 0), (Op::Unless, TRUE, 1), (Op::Jump, 0, 0), (Op::Return, TRUE, 0)], &[0, 3]);
        let order = arranged(&fun);
        assert!(!order.moved);
        assert_eq!(order.loops, [Span { head: 0, from: 0, to: 3 }]);
    }
    #[test]
    fn what_only_a_jump_back_reaches_is_moved() {
        // 0: to 2; 1: return; 2: back to 1
        let fun = body(&[(Op::Jump, 1, 0), (Op::Return, TRUE, 0), (Op::Jump, 0, 0)], &[1, 2]);
        let order = arranged(&fun);
        assert!(order.moved);
        assert_eq!(order.run, [0, 2, 1]);
        assert!(order.loops.is_empty());
    }
    #[test]
    fn a_loop_with_two_ways_in_is_refused() {
        // 0: unless to 2; 1: nothing; 2: nothing; 3: unless out; 4: back to 1; 5: return
        let fun = body(
            &[
                (Op::Unless, TRUE, 1),
                (Op::Nop, 0, 0),
                (Op::Nop, 0, 0),
                (Op::Unless, TRUE, 2),
                (Op::Jump, 0, 0),
                (Op::Return, TRUE, 0),
            ],
            &[1, 2, 5],
        );
        assert_eq!(arrange(&mut Order::default(), &fun), no(Refused::Loop));
    }
}

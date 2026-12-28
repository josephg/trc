//! Where variables are alive, each only when somebody asks, and lists in the order of places.
use super::log::*;

/// Slices by number, made when first asked for and forgotten all at once.
pub struct Slices<T> {
    items: Vec<T>,
    /// Of each number: when it was made, first item, length.
    made: Vec<(u32, u32, u32)>,
    now: u32,
}

impl<T> Default for Slices<T> {
    fn default() -> Self {
        Slices { items: vec![], made: vec![], now: 0 }
    }
}

impl<T: Copy> Slices<T> {
    pub fn begin(&mut self, count: usize) {
        self.items.clear();
        if self.made.len() < count {
            self.made.resize(count, (0, 0, 0));
        }
        self.now += 1;
        if self.now == u32::MAX {
            self.made.fill((0, 0, 0));
            self.now = 1;
        }
    }

    /// The slice number `i`; `fill` adds its items if it is not there yet.
    pub fn get(&mut self, i: u32, fill: impl FnOnce(&mut Vec<T>)) -> &[T] {
        let m = &mut self.made[i as usize];
        if m.0 != self.now {
            let first = self.items.len();
            fill(&mut self.items);
            *m = (self.now, first as u32, (self.items.len() - first) as u32);
        }
        &self.items[m.1 as usize..(m.1 + m.2) as usize]
    }
}

/// A piece of a block, both ends included.
pub type Span = (u32, u32);

/// Places of one block, one after the other, at which something is alive.
#[derive(Clone, Copy)]
pub struct Run {
    pub span: Span,
    pub block: u32,
}

/// Adds a run, or makes the last one longer if this one begins inside or right after it, in the same block.
fn add_run(runs: &mut Vec<Run>, block: u32, span: Span) {
    if let Some(last) = runs.last_mut().filter(|x| x.block == block && x.span.1 + 1 >= span.0) {
        last.span.1 = last.span.1.max(span.1);
        return;
    }
    runs.push(Run { span, block });
}

#[derive(Default)]
pub struct Live {
    /// `what` of the mentions of each variable, first to last.
    mentions: Slices<u32>,
    /// Bits of the blocks at whose start a variable is alive.
    starts: Slices<u64>,
    pub pred: Vec<u32>,
    pred_start: Vec<u32>,
    have_pred: bool,
    todo: Vec<u32>,
    /// Of each block: the last search of `ahead` that was there.
    seen: Vec<u32>,
    search: u32,
    /// How many blocks `ahead` may still look at in this body.
    budget: u32,
}

impl Live {
    pub fn begin(&mut self, log: &Log) {
        self.mentions.begin(log.vars.len());
        self.starts.begin(log.vars.len());
        self.have_pred = false;
        if self.seen.len() < log.blocks.len() {
            self.seen.resize(log.blocks.len(), 0);
        }
        if self.search > u32::MAX / 2 {
            self.seen.fill(0);
            self.search = 0;
        }
        self.budget = log.blocks.len() as u32;
    }

    pub fn pred_of(&mut self, log: &Log, b: u32) -> &[u32] {
        self.make_pred(log);
        &self.pred[self.pred_start[b as usize] as usize..self.pred_start[b as usize + 1] as usize]
    }

    fn make_pred(&mut self, log: &Log) {
        if std::mem::replace(&mut self.have_pred, true) {
            return;
        }
        let n = log.blocks.len() - 1;
        self.pred_start.clear();
        self.pred_start.resize(n + 2, 0);
        for y in &log.succ {
            self.pred_start[*y as usize + 2] += 1;
        }
        for i in 2..n + 2 {
            self.pred_start[i] += self.pred_start[i - 1];
        }
        self.pred.clear();
        self.pred.resize(log.succ.len(), 0);
        for b in 0..n as u32 {
            for y in log.succ_of(b) {
                let at = &mut self.pred_start[*y as usize + 1];
                self.pred[*at as usize] = b;
                *at += 1;
            }
        }
    }

    #[inline]
    fn mentions(&mut self, log: &Log, v: u32) -> &[u32] {
        self.mentions.get(v, |items| {
            let first = items.len();
            let mut at = log.vars[v as usize].mention;
            while at != NONE {
                let m = &log.mentions[at as usize];
                items.push(m.what);
                debug_assert!(m.next == NONE || m.next < at, "lists of mentions go back");
                at = m.next;
            }
            items[first..].reverse();
        })
    }

    pub fn first_mention(&mut self, log: &Log, v: u32) -> Option<u32> {
        self.mentions(log, v).first().copied()
    }

    /// Is `v` alive where one of the blocks after `b` begins?
    fn alive_after(&mut self, log: &Log, v: u32, b: u32) -> bool {
        if log.succ_of(b).is_empty() || !used_after(log, v, log.places(b).1) {
            return false;
        }
        if let Some(alive) = self.ahead(log, v, b) {
            return alive;
        }
        self.make_starts(log, v);
        let starts = self.starts.get(v, |_| unreachable!());
        log.succ_of(b).iter().any(|y| starts[*y as usize / 64] >> (y % 64) & 1 != 0)
    }

    /// The same by looking ahead from `b` for the next mentions. For few questions that is cheaper than `make_starts`,
    /// which looks at the whole body; None once all questions together have looked at as many blocks as the body has.
    fn ahead(&mut self, log: &Log, v: u32, b: u32) -> Option<bool> {
        if self.budget == 0 {
            return None;
        }
        self.mentions(log, v);
        let list = self.mentions.get(v, |_| unreachable!());
        self.search += 1;
        self.todo.clear();
        self.todo.push(b);
        while let Some(b) = self.todo.pop() {
            for y in log.succ_of(b) {
                if std::mem::replace(&mut self.seen[*y as usize], self.search) == self.search {
                    continue;
                }
                if self.budget == 0 {
                    self.todo.clear();
                    return None;
                }
                self.budget -= 1;
                debug_assert!(self.todo.len() < log.blocks.len(), "each block comes once");
                let (from, past) = (log.blocks[*y as usize].at * 2, log.blocks[*y as usize + 1].at * 2);
                match list.get(list.partition_point(|m| *m < from)).filter(|m| **m < past) {
                    Some(m) if m & 1 == 0 => return Some(true),
                    Some(_) => {}
                    None => self.todo.push(*y),
                }
            }
        }
        Some(false)
    }

    fn make_starts(&mut self, log: &Log, v: u32) {
        self.make_pred(log);
        self.mentions(log, v);
        let list = self.mentions.get(v, |_| unreachable!());
        self.todo.clear();
        let (pred, pred_start, todo) = (&self.pred, &self.pred_start, &mut self.todo);
        self.starts.get(v, |items| {
            let first = items.len();
            items.resize(first + (log.blocks.len() - 1).div_ceil(64), 0);
            let bits = &mut items[first..];
            let mut add = |b: u32, todo: &mut Vec<u32>| {
                let w = &mut bits[b as usize / 64];
                if *w >> (b % 64) & 1 == 0 {
                    *w |= 1 << (b % 64);
                    todo.push(b);
                    debug_assert!(todo.len() < log.blocks.len(), "each block comes once");
                }
            };
            // Blocks in which a use comes before a new value.
            let mut i = 0;
            while i < list.len() {
                let b = log.block_of(list[i] / 2);
                if list[i] & 1 == 0 {
                    add(b, todo);
                }
                let past = log.blocks[b as usize + 1].at * 2;
                i += list[i..].iter().take_while(|m| **m < past).count();
            }
            while let Some(b) = todo.pop() {
                for x in &pred[pred_start[b as usize] as usize..pred_start[b as usize + 1] as usize] {
                    // Through a block without a new value. Where there is one, a use before it was seen above.
                    let (from, past) = (log.blocks[*x as usize].at * 2, log.blocks[*x as usize + 1].at * 2);
                    let inside = &list[list.partition_point(|m| *m < from)..];
                    if !inside.iter().take_while(|m| **m < past).any(|m| m & 1 != 0) {
                        add(*x, todo);
                    }
                }
            }
        });
    }

    /// Is `v` alive at place `p` of block `b`?
    pub fn var_at(&mut self, log: &Log, v: u32, b: u32, p: u32) -> bool {
        let past = log.blocks[b as usize + 1].at * 2;
        let list = self.mentions(log, v);
        match list.get(list.partition_point(|m| *m < p * 2)) {
            Some(m) if *m < past => m & 1 == 0,
            Some(_) => self.alive_after(log, v, b),
            // Nothing later: only around a loop.
            None => !log.loops.is_empty() && self.alive_after(log, v, b),
        }
    }

    /// Where in block `b` around `p` is `v` alive, if it is alive at `p`?
    pub fn var(&mut self, log: &Log, v: u32, b: u32, p: u32) -> Option<Span> {
        let (first, last) = log.places(b);
        let list = self.mentions(log, v);
        let i = list.partition_point(|m| *m < p * 2);
        let mut to = None;
        let mut closed = false;
        for m in &list[i..] {
            if m / 2 > last || m & 1 != 0 {
                closed = m / 2 <= last;
                break;
            }
            to = Some(m / 2);
        }
        let from = list[..i]
            .iter()
            .rev()
            .take_while(|m| **m >= first * 2)
            .find(|m| *m & 1 != 0)
            .map_or(first, |m| m / 2 + 1);
        if !closed && self.alive_after(log, v, b) {
            to = Some(last);
        }
        to.map(|t| (from, t))
    }

    /// All runs of region `r`, in order, in the first of the two lists.
    pub fn runs(&mut self, log: &Log, r: u32, lists: &mut [Vec<Run>; 2]) {
        let region = &log.regions[r as usize];
        lists.iter_mut().for_each(|l| l.clear());
        if region.flags & UNIVERSAL as u32 != 0 {
            lists[0].extend((0..log.blocks.len() as u32 - 1).map(|b| Run { span: log.places(b), block: b }));
            return;
        }
        for (v, list) in region.vars.iter().zip(lists.iter_mut()) {
            if *v != NONE {
                self.runs_of_var(log, *v, list);
            }
        }
        if !lists[1].is_empty() {
            merge_runs(lists);
        }
        for v in log.more_of(region) {
            lists[1].clear();
            self.runs_of_var(log, *v, &mut lists[1]);
            if !lists[1].is_empty() {
                merge_runs(lists);
            }
        }
    }

    fn runs_of_var(&mut self, log: &Log, v: u32, out: &mut Vec<Run>) {
        self.make_starts(log, v);
        let starts = self.starts.get(v, |_| unreachable!());
        let mut mentions = self.mentions.get(v, |_| unreachable!());
        let mut next = mentions.first().map_or(NONE, |m| log.block_of(m / 2));
        for (i, word) in starts.iter().enumerate() {
            let mut word = *word;
            while word != 0 {
                let b = i as u32 * 64 + word.trailing_zeros();
                word &= word - 1;
                while next < b {
                    next = runs_of_block(log, next, false, starts, &mut mentions, out);
                }
                if next == b {
                    next = runs_of_block(log, b, true, starts, &mut mentions, out);
                } else {
                    out.push(Run { span: log.places(b), block: b });
                }
            }
        }
        while next != NONE {
            next = runs_of_block(log, next, false, starts, &mut mentions, out);
        }
    }
}

/// Adds the runs of a variable in block `b`, which has the next of its mentions; returns the block that has the next
/// after these.
fn runs_of_block(log: &Log, b: u32, alive: bool, starts: &[u64], mentions: &mut &[u32], out: &mut Vec<Run>) -> u32 {
    let (first, last) = log.places(b);
    // Where its value came from, if there is one, and the last use of that.
    let mut from = if alive { first } else { NONE };
    let mut used = None;
    while let Some(m) = mentions.first().filter(|m| **m / 2 <= last) {
        if m & 1 == 0 {
            used = Some(m / 2);
        } else {
            if let Some(to) = used.take() {
                add_run(out, b, (from, to));
            }
            from = m / 2 + 1;
        }
        *mentions = &mentions[1..];
    }
    if from <= last && log.succ_of(b).iter().any(|y| starts[*y as usize / 64] >> (y % 64) & 1 != 0) {
        used = Some(last);
    }
    if let Some(to) = used {
        add_run(out, b, (from, to));
    }
    mentions.first().map_or(NONE, |m| log.block_of(m / 2))
}

/// Merges the runs of the second list into the first.
pub fn merge_runs(lists: &mut [Vec<Run>; 2]) {
    let [first, second] = lists;
    if first.is_empty() {
        std::mem::swap(first, second);
        return;
    }
    let all = first.len();
    first.append(second);
    second.extend_from_slice(first);
    first.clear();
    let (mut x, mut y) = second.split_at(all);
    while !x.is_empty() || !y.is_empty() {
        let list = if y.is_empty() || !x.is_empty() && x[0].span.0 <= y[0].span.0 {
            &mut x
        } else {
            &mut y
        };
        add_run(first, list[0].block, list[0].span);
        *list = &list[1..];
    }
}

/// May `v` be used after `place`, the end of a block: later in the body, or before it in a loop around that `v` is
/// older than?
#[inline]
fn used_after(log: &Log, v: u32, place: u32) -> bool {
    let x = &log.vars[v as usize];
    x.last_use > place
        || log
            .loop_around(place, |l| l.0 > x.declared || x.declared == 0)
            .is_some_and(|l| l.0 <= x.last_use)
}

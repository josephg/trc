//! Which register each value is in, at each instruction. A linear scan over lives that are split: a value may be in a register in
//! one place, in the frame in another, and in another register later (C. Wimmer and H. Mössenböck, "Optimized interval splitting in
//! a linear scan register allocator", VEE 2005). It knows nothing of a processor but what [`Machine`] says.
use crate::entity::{keys, Table};
use crate::map::HashMap;
use std::{cmp::Reverse, collections::BinaryHeap};

keys! {
    /// A value of the machine: it may be written several times.
    Virtual "r";
    /// A place in the frame for a value.
    Spill "f";
}
/// A register of the processor: general ones first, then those for floats and vectors.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Register(pub u8);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Class {
    General,
    Float,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Where {
    Register(Register),
    Spill(Spill),
}
/// What an instruction does with a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Read,
    Write,
    /// Reads it and leaves something else there.
    Change,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Needs {
    /// The frame will do as well.
    Any,
    Register,
    /// This one, at this very instruction: the allocator moves it there, or from there.
    Fixed(Register),
}
#[derive(Clone, Copy, Debug)]
pub struct Operand {
    pub value: Virtual,
    pub role: Role,
    pub needs: Needs,
}
pub trait Machine {
    /// Blocks in the order in which they will lie, as ranges of instructions.
    fn blocks(&self) -> &[Span];
    fn operands(&self, instruction: usize) -> Vec<Operand>;
    /// What is lost at this instruction beside what it writes, as at a call.
    fn lost(&self, instruction: usize) -> &[Register];
    /// What is lost before it has read all that it reads.
    fn lost_early(&self, instruction: usize) -> &[Register];
    /// If it only moves one value to another: from, to.
    fn moves(&self, instruction: usize) -> Option<(Virtual, Virtual)>;
    fn class(&self, value: Virtual) -> Class;
    fn values(&self) -> usize;
    /// The registers of a class, those first that cost nothing to use.
    fn registers(&self, class: Class) -> &[Register];
}
#[derive(Clone, Debug)]
pub struct Span {
    pub from: usize,
    pub to: usize,
    pub next: Vec<usize>,
    pub loops: u32,
}
/// A move that the allocator wants.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Move {
    pub from: Where,
    pub to: Where,
    pub class: Class,
}
#[derive(Debug, Default)]
pub struct Allocation {
    /// By instruction and the number of its operand.
    pub places: HashMap<(usize, usize), Where>,
    /// All at once, before the instruction.
    pub before: HashMap<usize, Vec<Move>>,
    /// Behind these, right before it: into the registers that it wants.
    pub into: HashMap<usize, Vec<Move>>,
    /// Right behind it: from the registers that it writes.
    pub out_of: HashMap<usize, Vec<Move>>,
    /// Behind these: what is saved where it is made.
    pub behind: HashMap<usize, Vec<Move>>,
    /// The same on the way from one block to another, which has no other way in or out.
    pub between: HashMap<(usize, usize), Vec<Move>>,
    pub spills: Table<Spill, Class>,
    pub used: Vec<Register>,
}

/// Each instruction has two places: where it reads, and where it writes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Point(usize);
impl Point {
    fn read(i: usize) -> Point {
        Point(2 * i)
    }
    fn write(i: usize) -> Point {
        Point(2 * i + 1)
    }
    fn instruction(self) -> usize {
        self.0 / 2
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Range {
    from: Point,
    /// Not in it any more.
    to: Point,
}
#[derive(Clone, Copy, Debug)]
struct Use {
    at: Point,
    needs: Needs,
    weight: f32,
}
/// A part of the life of a value, all of it in one place.
#[derive(Clone, Debug)]
struct Life {
    value: Virtual,
    ranges: Vec<Range>,
    uses: Vec<Use>,
    place: Option<Where>,
}
impl Life {
    fn from(&self) -> Point {
        self.ranges[0].from
    }
    fn to(&self) -> Point {
        self.ranges[self.ranges.len() - 1].to
    }
    fn covers(&self, p: Point) -> bool {
        let n = self.ranges.partition_point(|r| r.to <= p);
        self.ranges.get(n).is_some_and(|r| r.from <= p)
    }
    /// The first point that is in both.
    fn meets(&self, other: &[Range]) -> Option<Point> {
        let (mut i, mut j) = (0, 0);
        while let (Some(a), Some(b)) = (self.ranges.get(i), other.get(j)) {
            let from = a.from.max(b.from);
            if from < a.to.min(b.to) {
                return Some(from);
            }
            if a.to < b.to {
                i += 1;
            } else {
                j += 1;
            }
        }
        None
    }
    /// The next use from `p` on that has to be in a register.
    fn needed(&self, p: Point) -> Option<Point> {
        self.uses.iter().find(|u| u.at >= p && u.needs == Needs::Register).map(|u| u.at)
    }
    fn weight(&self) -> f32 {
        let length: usize = self.ranges.iter().map(|r| r.to.0 - r.from.0).sum();
        self.uses.iter().map(|u| u.weight).sum::<f32>() / (length as f32 + 8.0)
    }
    /// Takes away what is from `p` on.
    fn split(&mut self, p: Point) -> Life {
        let n = self.ranges.partition_point(|r| r.to <= p);
        let mut later = self.ranges.split_off(n);
        if let Some(r) = later.first_mut().filter(|r| r.from < p) {
            self.ranges.push(Range { from: r.from, to: p });
            r.from = p;
        }
        let uses = self.uses.split_off(self.uses.partition_point(|u| u.at < p));
        Life { value: self.value, ranges: later, uses, place: None }
    }
}

pub fn allocate(m: &impl Machine) -> Allocation {
    let mut s = Scan::new(m);
    s.lives();
    s.walk();
    s.finish()
}
struct Scan<'a, M> {
    m: &'a M,
    lives: Vec<Life>,
    /// Where a register is taken, whatever is alive.
    taken: Vec<Vec<Range>>,
    /// Lives that are still to be given a place, by where they begin.
    todo: BinaryHeap<Reverse<(Point, usize)>>,
    /// Those with a register that may reach further, by their numbers.
    held: Vec<usize>,
    spill: HashMap<Virtual, Spill>,
    spills: Table<Spill, Class>,
    /// What a value should share its register with, if it can.
    /// How much each time.
    likes: HashMap<Virtual, Vec<(Virtual, f32)>>,
    /// Values that are moved into each other and never there at the same time are one: this one.
    one: Table<Virtual, Virtual>,
    /// The register that a value had last.
    last: HashMap<Virtual, Register>,
    alive: Vec<Table<Virtual, bool>>,
}
impl<'a, M: Machine> Scan<'a, M> {
    fn new(m: &'a M) -> Self {
        Scan {
            m,
            lives: vec![],
            taken: vec![vec![]; 256],
            todo: BinaryHeap::new(),
            held: vec![],
            spill: HashMap::default(),
            spills: Table::default(),
            likes: HashMap::default(),
            one: Table::default(),
            last: HashMap::default(),
            alive: vec![],
        }
    }
    /// Which values are alive where each block begins.
    fn find_alive(&mut self) {
        let blocks = self.m.blocks();
        self.alive = vec![Table::filled(self.m.values(), false); blocks.len()];
        let mut changed = true;
        while std::mem::take(&mut changed) {
            for (n, b) in blocks.iter().enumerate().rev() {
                let mut now = self.at_end(n);
                for i in (b.from..b.to).rev() {
                    let l = self.m.operands(i);
                    l.iter().filter(|o| o.role == Role::Write).for_each(|o| now[o.value] = false);
                    l.iter().filter(|o| o.role != Role::Write).for_each(|o| now[o.value] = true);
                }
                for (v, is) in now.iter() {
                    changed |= *is && !std::mem::replace(&mut self.alive[n][v], *is);
                }
            }
        }
    }
    fn at_end(&self, block: usize) -> Table<Virtual, bool> {
        let mut now = Table::filled(self.m.values(), false);
        for &s in &self.m.blocks()[block].next {
            for (v, is) in self.alive[s].iter() {
                now[v] |= *is;
            }
        }
        now
    }
    fn lives(&mut self) {
        self.find_alive();
        let mut ranges: Table<Virtual, Vec<Range>> = Table::filled(self.m.values(), vec![]);
        let mut uses: Table<Virtual, Vec<Use>> = Table::filled(self.m.values(), vec![]);
        // Backwards, so each list is made from its end.
        let add = |l: &mut Vec<Range>, from: Point, to: Point| match l.last_mut() {
            Some(r) if r.from <= to => r.from = r.from.min(from),
            _ => l.push(Range { from, to }),
        };
        for (n, b) in self.m.blocks().iter().enumerate().rev() {
            let weight = 10f32.powi(b.loops.min(6) as i32);
            for (v, _) in self.at_end(n).iter().filter(|x| *x.1) {
                add(&mut ranges[v], Point::read(b.from), Point::read(b.to));
            }
            for i in (b.from..b.to).rev() {
                for &r in self.m.lost_early(i) {
                    // In two parts: whoever is read there may be in it until then, but not live on in it.
                    self.taken[r.0 as usize].push(Range { from: Point::read(i), to: Point::write(i) });
                    self.taken[r.0 as usize].push(Range { from: Point::write(i), to: Point::read(i + 1) });
                }
                for &r in self.m.lost(i) {
                    self.taken[r.0 as usize].push(Range { from: Point::write(i), to: Point::read(i + 1) });
                }
                if let Some((from, to)) = self.m.moves(i) {
                    self.likes.entry(from).or_default().push((to, weight));
                    self.likes.entry(to).or_default().push((from, weight));
                }
                let l = self.m.operands(i);
                for o in l.iter().filter(|o| o.role == Role::Write) {
                    match ranges[o.value].last_mut() {
                        Some(r) if r.from <= Point::write(i) && r.to > Point::write(i) => r.from = Point::write(i),
                        // Nobody reads it, but it has to be somewhere.
                        _ => ranges[o.value].push(Range { from: Point::write(i), to: Point::read(i + 1) }),
                    }
                }
                for o in l.iter().filter(|o| o.role != Role::Write) {
                    let to = if o.role == Role::Change {
                        Point::read(i + 1)
                    } else {
                        Point::write(i)
                    };
                    add(&mut ranges[o.value], Point::read(b.from), to);
                }
                for o in l {
                    let at = if o.role == Role::Write {
                        Point::write(i)
                    } else {
                        Point::read(i)
                    };
                    uses[o.value].push(Use { at, needs: o.needs, weight });
                    if let Needs::Fixed(r) = o.needs {
                        let to = if o.role == Role::Read {
                            Point::write(i)
                        } else {
                            Point::read(i + 1)
                        };
                        self.taken[r.0 as usize].push(Range { from: at, to });
                    }
                }
            }
        }
        for l in &mut self.taken {
            l.sort_by_key(|r| r.from);
        }
        for l in ranges.values_mut() {
            l.reverse();
        }
        self.unite(&mut ranges, &mut uses);
        for v in ranges.keys() {
            let (ranges, mut uses) = (std::mem::take(&mut ranges[v]), std::mem::take(&mut uses[v]));
            if ranges.is_empty() {
                continue;
            }
            uses.reverse();
            uses.sort_by_key(|u| u.at);
            self.later(Life { value: v, ranges, uses, place: None });
        }
    }
    /// Makes one of each two that are moved into each other, as a variable of a loop and what it is next, where that can be: the most
    /// frequent moves first. Then the move is none, also between places in the frame.
    fn unite(&mut self, ranges: &mut Table<Virtual, Vec<Range>>, uses: &mut Table<Virtual, Vec<Use>>) {
        let m = self.m;
        for v in ranges.keys() {
            self.one.push(v);
        }
        let mut moves: Vec<(f32, Virtual, Virtual)> = vec![];
        for b in m.blocks() {
            let weight = 10f32.powi(b.loops.min(6) as i32);
            moves.extend((b.from..b.to).filter_map(|i| m.moves(i)).map(|(from, to)| (weight, from, to)));
        }
        moves.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, from, to) in moves {
            let (a, b) = (self.of(from), self.of(to));
            if a == b || m.class(a) != m.class(b) || do_meet(&ranges[a], &ranges[b]) {
                continue;
            }
            let more = std::mem::take(&mut ranges[b]);
            let l = &mut ranges[a];
            l.extend(more);
            l.sort_by_key(|r| r.from);
            l.dedup_by(|next, r| {
                let is_next = r.to == next.from;
                if is_next {
                    r.to = next.to;
                }
                is_next
            });
            let more = std::mem::take(&mut uses[b]);
            uses[a].extend(more);
            self.one[b] = a;
        }
        let mut likes: HashMap<Virtual, Vec<(Virtual, f32)>> = HashMap::default();
        let mut old: Vec<_> = std::mem::take(&mut self.likes).into_iter().collect();
        old.sort_by_key(|x| x.0);
        for (v, l) in old {
            likes.entry(self.of(v)).or_default().extend(l);
        }
        self.likes = likes;
    }
    /// The one that `v` is part of.
    fn of(&self, mut v: Virtual) -> Virtual {
        while self.one[v] != v {
            v = self.one[v];
        }
        v
    }
    fn later(&mut self, l: Life) {
        self.todo.push(Reverse((l.from(), self.lives.len())));
        self.lives.push(l);
    }
    fn walk(&mut self) {
        while let Some(Reverse((now, n))) = self.todo.pop() {
            let lives = &self.lives;
            self.held.retain(|h| lives[*h].to() > now);
            self.give(n, now);
        }
    }
    fn give(&mut self, n: usize, now: Point) {
        let life = &self.lives[n];
        let class = self.m.class(life.value);
        // From where on somebody else is in each register.
        let mut free: Vec<(Register, Option<Point>)> = vec![];
        for &r in self.m.registers(class) {
            let own = self.own_fixed(n, r);
            let mut until = self.taken_from(n, r, own);
            for &h in &self.held {
                if self.lives[h].place == Some(Where::Register(r)) {
                    until = earlier(until, life.meets(&self.lives[h].ranges));
                }
            }
            free.push((r, until));
        }
        let wishes = self.wishes(n);
        let (first, end) = (life.from(), life.to());
        let reach = |u: Option<Point>| u.unwrap_or(end);
        // The one it would like, if it is free as long; else the one that is free longest, those first that cost nothing.
        let whole = free.iter().filter(|x| x.1.is_none());
        let wished = wishes.iter().find_map(|w| free.iter().find(|x| x.0 == *w && x.1.is_none()));
        let best = wished
            .or(whole.into_iter().next())
            .or_else(|| free.iter().rev().max_by_key(|x| (reach(x.1), wishes.contains(&x.0))))
            .copied();
        let Some((r, until)) = best else {
            return self.to_frame(n);
        };
        // A use at the very beginning needs a register for more than nothing.
        let needed = life.needed(first);
        // If nobody reads it before the register is lost again, as at a call, it need not have been there.
        let next = life.uses.iter().map(|u| u.at).find(|u| *u >= first);
        if until.is_some_and(|p| next.is_none_or(|n| n > first && n >= p)) {
            if let Some(q) = needed {
                let back = self.best_split(first, q, n);
                let rest = self.lives[n].split(back);
                self.later(rest);
            }
            return self.to_frame(n);
        }
        match until {
            None => self.put(n, r),
            Some(p)
                if p > first
                    && (p.instruction() > first.instruction() || needed != Some(first))
                    && self.can_split(first, p) =>
            {
                let p = self.let_go(first, p, n);
                let rest = self.lives[n].split(p);
                self.later(rest);
                self.put(n, r);
            }
            Some(_) => self.take(n, now, needed),
        }
    }
    /// Life `n` begins at `first` and loses its register at `p`: when does it best leave it? Right behind the last one who reads it, or
    /// where the loop ends in which that is. Held any longer, it would have to be loaded on ways where nobody wants it.
    fn let_go(&self, first: Point, p: Point, n: usize) -> Point {
        let blocks = self.m.blocks();
        let of = |p: Point| blocks.partition_point(|b| b.to <= p.instruction()).min(blocks.len() - 1);
        let last = self.lives[n].uses.iter().map(|u| u.at).filter(|u| *u >= first && *u < p).max();
        let Some(last) = last else {
            return self.best_split(first, p, n);
        };
        let from = Point::read(last.instruction() + 1);
        let end = Point::read(p.instruction());
        let loops = blocks[of(last)].loops;
        if from >= end || from <= first {
            return self.best_split(first, p, n);
        }
        if loops == 0 {
            return from;
        }
        // Behind the loop, if that ends before.
        let out = blocks[of(last) + 1..=of(end)]
            .iter()
            .find(|b| b.loops < loops)
            .map(|b| Point::read(b.from));
        out.filter(|q| *q > first && *q <= end)
            .unwrap_or_else(|| self.best_split(first, p, n))
    }
    fn can_split(&self, first: Point, p: Point) -> bool {
        Point::read(p.instruction()) > first
    }
    /// The best point to change places after `first` and not after `last`: where the fewest loops are, and as late as that is.
    fn best_split(&self, first: Point, last: Point, _n: usize) -> Point {
        let blocks = self.m.blocks();
        let last = Point::read(last.instruction());
        let of = |i: usize| blocks.partition_point(|b| b.to <= i).min(blocks.len() - 1);
        let (from, to) = (of(first.instruction()), of(last.instruction()));
        let here = blocks[to].loops;
        let mut best = (last, here);
        for b in &blocks[from + 1..=to] {
            // Where a block begins that lies in fewer loops, there is no way back over it.
            if b.loops < best.1 && Point::read(b.from) > first && Point::read(b.from) <= last {
                best = (Point::read(b.from), b.loops);
            }
        }
        best.0
    }
    /// The registers that this life has to be in somewhere: they are not in its way there.
    fn own_fixed(&self, n: usize, r: Register) -> Vec<Point> {
        self.lives[n]
            .uses
            .iter()
            .filter(|u| u.needs == Needs::Fixed(r))
            .map(|u| u.at)
            .collect()
    }
    fn taken_from(&self, n: usize, r: Register, own: Vec<Point>) -> Option<Point> {
        let life = &self.lives[n];
        let l = &self.taken[r.0 as usize];
        let first = l.partition_point(|x| x.to <= life.from());
        l[first..]
            .iter()
            .take_while(|x| x.from < life.to())
            .filter(|x| !own.contains(&x.from))
            .find_map(|x| life.meets(std::slice::from_ref(x)))
    }
    /// The registers that it would like, best first: that of an instruction that wants it there, the one it was in before, and
    /// those of values that it is moved to or from, those where that happens most often first.
    fn wishes(&self, n: usize) -> Vec<Register> {
        let life = &self.lives[n];
        let fixed = life.uses.iter().filter_map(|u| match u.needs {
            Needs::Fixed(r) => Some(r),
            _ => None,
        });
        let before = self.last.get(&life.value).copied();
        let mut liked = self.likes.get(&life.value).cloned().unwrap_or_default();
        liked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let liked = liked.iter().filter_map(|(v, _)| self.last.get(&self.of(*v)).copied());
        fixed.take(1).chain(before).chain(liked).collect()
    }
    fn put(&mut self, n: usize, r: Register) {
        self.lives[n].place = Some(Where::Register(r));
        self.last.insert(self.lives[n].value, r);
        self.held.push(n);
    }
    fn to_frame(&mut self, n: usize) {
        let v = self.lives[n].value;
        let class = self.m.class(v);
        let spill = *self.spill.entry(v).or_insert_with(|| self.spills.push(class));
        self.lives[n].place = Some(Where::Spill(spill));
    }
    /// All registers are in use: the life that is worth least goes to the frame, until it is needed again.
    fn take(&mut self, n: usize, now: Point, needed: Option<Point>) {
        let life = &self.lives[n];
        let class = self.m.class(life.value);
        let mut best: Option<(Register, f32, Vec<usize>)> = None;
        for &r in self.m.registers(class) {
            let own = self.own_fixed(n, r);
            if self.taken_from(n, r, own).is_some_and(|p| p.instruction() <= now.instruction()) {
                continue;
            }
            let others: Vec<usize> = self
                .held
                .iter()
                .copied()
                .filter(|h| {
                    self.lives[*h].place == Some(Where::Register(r)) && life.meets(&self.lives[*h].ranges).is_some()
                })
                .collect();
            // One that is needed at this very instruction stays.
            if others.iter().any(|h| {
                self.lives[*h].covers(now)
                    && self.lives[*h]
                        .uses
                        .iter()
                        .any(|u| u.at.instruction() == now.instruction() && u.needs == Needs::Register)
            }) {
                continue;
            }
            let weight = others.iter().map(|h| self.lives[*h].weight()).fold(0.0, f32::max);
            if best.as_ref().is_none_or(|b| weight < b.1) {
                best = Some((r, weight, others));
            }
        }
        let mine = life.weight();
        let is_urgent = needed.is_some_and(|p| p.instruction() == now.instruction());
        match best {
            Some((r, weight, others)) if is_urgent || weight < mine => {
                for h in others {
                    self.make_way(h, n, now);
                }
                // What is taken later is in the way still.
                let own = self.own_fixed(n, r);
                if let Some(p) = self.taken_from(n, r, own) {
                    let p = Point::read(p.instruction());
                    if p > self.lives[n].from() {
                        let rest = self.lives[n].split(p);
                        self.later(rest);
                    }
                }
                self.put(n, r);
            }
            _ => {
                assert!(!is_urgent, "an instruction needs more registers than there are");
                if let Some(p) = needed {
                    let back = self.best_split(self.lives[n].from(), p, n);
                    let rest = self.lives[n].split(back);
                    self.later(rest);
                }
                self.to_frame(n);
            }
        }
    }
    /// If life `h` has to leave its register at `p`, better before the loops in which nobody has used it until there: the last such
    /// point in the fewest loops.
    fn before_loops(&self, h: usize, p: Point) -> Point {
        let life = &self.lives[h];
        let used = life
            .uses
            .iter()
            .rev()
            .find(|u| u.at < p)
            .map_or(life.from(), |u| u.at.max(life.from()));
        let blocks = self.m.blocks();
        let of = |p: Point| blocks.partition_point(|b| b.to <= p.instruction()).min(blocks.len() - 1);
        let mut best = (p, blocks[of(p)].loops);
        for b in blocks[of(used) + 1..=of(p)].iter().rev() {
            let at = Point::read(b.from);
            if b.loops < best.1 && at > used && at <= p {
                best = (at, b.loops);
            }
        }
        // Where a loop begins is in it: the end of what comes before it is the place, which is the same point for the moves.
        for w in blocks[of(used)..=of(p)].windows(2).rev() {
            let at = Point::read(w[1].from);
            if w[0].loops < best.1 && at > used && at <= p {
                best = (at, w[0].loops);
            }
        }
        best.0
    }
    /// `h` leaves its register to `n`, which begins now.
    fn make_way(&mut self, h: usize, n: usize, now: Point) {
        let start = if self.lives[h].covers(now) {
            now
        } else {
            let ranges = self.lives[n].ranges.clone();
            self.lives[h].meets(&ranges).expect("it is in the way")
        };
        let at = self.before_loops(h, Point::read(start.instruction()));
        self.held.retain(|x| *x != h);
        // What it leaves the register before, it saves before the whole instruction. If it begins only there, nobody has used it
        // yet, and it is in the frame from its beginning.
        let rest = if at <= self.lives[h].from() {
            h
        } else {
            self.held.push(h);
            let rest = self.lives[h].split(at);
            self.lives.push(rest);
            self.lives.len() - 1
        };
        let from = self.lives[rest].from();
        match self.lives[rest].needed(from) {
            Some(p) if Point::read(p.instruction()) > from => {
                // Not before where the walk is: who had registers there is forgotten.
                let back = self.best_split(from.max(now), p, rest);
                let later = self.lives[rest].split(back);
                self.later(later);
                self.to_frame(rest);
            }
            Some(_) => {
                assert!(rest != h, "it is needed where it leaves");
                self.todo.push(Reverse((from, rest)));
            }
            None => self.to_frame(rest),
        }
    }

    fn finish(self) -> Allocation {
        let m = self.m;
        let mut out = Allocation { spills: self.spills.clone(), ..Allocation::default() };
        let mut of: Table<Virtual, Vec<usize>> = Table::filled(m.values(), vec![]);
        for (n, l) in self.lives.iter().enumerate() {
            of[l.value].push(n);
        }
        for l in of.values_mut() {
            l.sort_by_key(|n| self.lives[*n].from());
        }
        let place = |v: Virtual, p: Point| {
            let v = self.of(v);
            let n = of[v]
                .iter()
                .find(|n| self.lives[**n].covers(p))
                .unwrap_or_else(|| panic!("{v:?} is nowhere at {p:?}"));
            self.lives[*n].place.expect("all have a place")
        };
        for b in m.blocks() {
            for i in b.from..b.to {
                for (k, o) in m.operands(i).into_iter().enumerate() {
                    let at = if o.role == Role::Write {
                        Point::write(i)
                    } else {
                        Point::read(i)
                    };
                    let here = place(o.value, at);
                    let Needs::Fixed(r) = o.needs else {
                        out.places.insert((i, k), here);
                        continue;
                    };
                    let (there, class) = (Where::Register(r), m.class(o.value));
                    out.places.insert((i, k), there);
                    if here != there && o.role != Role::Write {
                        out.into.entry(i).or_default().push(Move { from: here, to: there, class });
                    }
                    if o.role != Role::Read {
                        let here = place(o.value, Point::write(i));
                        if here != there {
                            out.out_of.entry(i).or_default().push(Move { from: there, to: here, class });
                        }
                    }
                }
            }
        }
        // Where a life goes on elsewhere, within a block.
        let begins: Vec<usize> = m.blocks().iter().map(|b| b.from).collect();
        for v in of.keys() {
            for w in of[v].windows(2) {
                let (a, b) = (&self.lives[w[0]], &self.lives[w[1]]);
                let at = b.from();
                let is_edge = at == Point::read(at.instruction()) && begins.binary_search(&at.instruction()).is_ok();
                if a.to() != at || is_edge || a.place == b.place {
                    continue;
                }
                let (from, to) = (a.place.expect("all have a place"), b.place.expect("all have a place"));
                // Behind an instruction that wrote it: before the next one.
                let i = if at == Point::read(at.instruction()) {
                    at.instruction()
                } else {
                    at.instruction() + 1
                };
                out.before.entry(i).or_default().push(Move { from, to, class: m.class(v) });
            }
        }
        for (n, b) in m.blocks().iter().enumerate() {
            for &s in &b.next {
                for (v, _) in self.alive[s].iter().filter(|x| *x.1) {
                    let from = place(v, Point(2 * b.to - 1));
                    let to = place(v, Point::read(m.blocks()[s].from));
                    if from != to {
                        out.between
                            .entry((n, s))
                            .or_default()
                            .push(Move { from, to, class: m.class(v) });
                    }
                }
            }
        }
        self.save_once(&mut out, &place);
        out.used = self
            .lives
            .iter()
            .filter_map(|l| match l.place {
                Some(Where::Register(r)) => Some(r),
                _ => None,
            })
            .collect();
        out.used.sort();
        out.used.dedup();
        out
    }
}
impl<M: Machine> Scan<'_, M> {
    /// A value that has to go to the frame now and then is written there where it is made, if that happens no more often: then it is
    /// always there, and leaves a register without a move.
    fn save_once(&self, out: &mut Allocation, place: &dyn Fn(Virtual, Point) -> Where) {
        let m = self.m;
        let blocks = m.blocks();
        let weight = |b: usize| 10f32.powi(blocks[b].loops.min(6) as i32);
        // How often each value is saved as it is, and how often it is made.
        let mut saved: HashMap<Spill, f32> = HashMap::default();
        let mut count = |l: &[Move], w: f32| {
            for m in l {
                if let (Where::Register(_), Where::Spill(s)) = (m.from, m.to) {
                    *saved.entry(s).or_default() += w;
                }
            }
        };
        let block_of = |i: usize| blocks.partition_point(|b| b.to <= i);
        out.before.iter().for_each(|(i, l)| count(l, weight(block_of(*i))));
        out.between.iter().for_each(|((a, b), l)| count(l, weight(*a).min(weight(*b))));
        let of: HashMap<Virtual, Spill> = self
            .spill
            .iter()
            .filter(|(_, s)| saved.contains_key(s))
            .map(|(v, s)| (*v, *s))
            .collect();
        let mut makes: HashMap<Virtual, (f32, Vec<usize>)> = HashMap::default();
        for (n, b) in blocks.iter().enumerate() {
            for i in b.from..b.to {
                // From itself to itself: that makes nothing.
                if m.moves(i).is_some_and(|(from, to)| self.of(from) == self.of(to)) {
                    continue;
                }
                for o in m.operands(i).iter().filter(|o| o.role != Role::Read) {
                    let v = self.of(o.value);
                    if of.contains_key(&v) {
                        let x = makes.entry(v).or_default();
                        x.0 += weight(n);
                        x.1.push(i);
                    }
                }
            }
        }
        let mut always: Vec<Spill> = vec![];
        let mut makes: Vec<_> = makes.into_iter().collect();
        makes.sort_by_key(|x| x.0);
        for (v, (cost, at)) in makes {
            let s = of[&v];
            if cost > saved[&s] {
                continue;
            }
            always.push(s);
            for i in at {
                let from = place(v, Point::write(i));
                if from != Where::Spill(s) {
                    out.behind
                        .entry(i)
                        .or_default()
                        .push(Move { from, to: Where::Spill(s), class: m.class(v) });
                }
            }
        }
        for l in out.before.values_mut().chain(out.between.values_mut()) {
            l.retain(|m| !matches!(m.to, Where::Spill(s) if always.contains(&s)));
        }
    }
}
fn do_meet(a: &[Range], b: &[Range]) -> bool {
    let (mut i, mut j) = (0, 0);
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        if x.from.max(y.from) < x.to.min(y.to) {
            return true;
        }
        if x.to < y.to {
            i += 1;
        } else {
            j += 1;
        }
    }
    false
}
fn earlier(a: Option<Point>, b: Option<Point>) -> Option<Point> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}
/// Moves that happen all at once, as a list to be done one after the other. `spare` gives a place that nobody uses, for circles.
pub fn in_order(moves: &[Move], mut spare: impl FnMut(Class) -> Where) -> Vec<Move> {
    let mut left: Vec<Move> = moves.iter().copied().filter(|m| m.from != m.to).collect();
    let mut out = vec![];
    while !left.is_empty() {
        // One whose target nobody has still to read.
        match left.iter().position(|m| left.iter().all(|o| o.from != m.to)) {
            Some(n) => out.push(left.swap_remove(n)),
            None => {
                let m = left[0];
                let to = spare(m.class);
                out.push(Move { to, ..m });
                left.iter_mut().filter(|o| o.from == m.from).for_each(|o| o.from = to);
            }
        }
    }
    out
}

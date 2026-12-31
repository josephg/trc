//! What a coroutine keeps while it rests. rustc: `mir_coroutine_witnesses`.
//!
//! A local is kept at a `Yield` if its scope is open there, it has a value that was not moved away, and that is used
//! later or was ever lent. A plain value that an instruction gave and a later one takes is kept like a local. All of
//! it is worked out on blocks, forwards for what is there and backwards for what is used.

use crate::order::ends;
use derust_body::code::{
    chain_of, By, ClosureId, Code, DropId, DropState, FnCode, Inst, InstId, LocalId, Op, Operand, Place, PlaceId, Proj,
    View,
};
use derust_body::told::Tell;
use derust_body::types::Ty as Term;
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum What {
    Local(LocalId),
    /// What this instruction gives.
    Result(InstId),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kept {
    pub what: What,
    pub ty: Term,
    /// It is there only in the state behind this one of `FnCode::rests`, and never at once with what another state
    /// has alone, so these may share their room.
    pub only_in: Option<u32>,
}

#[derive(Default, Debug)]
pub struct Resting {
    /// In the order of the fields.
    pub kept: Vec<Kept>,
    /// Locals that are what was captured, moved as a whole when it began: they stay where that is. With the number of
    /// the capture, and the instruction that moves it.
    pub in_captures: Vec<(LocalId, u32, InstId)>,
}

/// A set of locals and results, by their numbers here.
#[derive(Clone, PartialEq, Default)]
struct Set(Vec<u64>);
impl Set {
    fn new(count: usize) -> Set {
        Set(vec![0; count.div_ceil(64)])
    }
    fn has(&self, n: usize) -> bool {
        self.0[n / 64] >> (n % 64) & 1 != 0
    }
    fn put(&mut self, n: usize) {
        self.0[n / 64] |= 1 << (n % 64)
    }
    fn take(&mut self, n: usize) {
        self.0[n / 64] &= !(1 << (n % 64))
    }
    /// Whether that changed anything.
    fn add(&mut self, other: &Set) -> bool {
        let mut is_new = false;
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            is_new |= b & !*a != 0;
            *a |= b;
        }
        is_new
    }
    fn retain(&mut self, other: &Set) {
        self.0.iter_mut().zip(&other.0).for_each(|(a, b)| *a &= b)
    }
    fn each(&self) -> impl Iterator<Item = usize> + '_ {
        let bits = |(n, word): (usize, &u64)| {
            let word = *word;
            (0..64).filter(move |bit| word >> bit & 1 != 0).map(move |bit| n * 64 + bit)
        };
        self.0.iter().enumerate().flat_map(bits)
    }
}

/// What one instruction does with something that may be kept.
#[derive(Clone, Copy, PartialEq)]
enum Does {
    /// Reads or changes it, or a part of it.
    Uses,
    /// All of it goes elsewhere.
    Moves,
    Lends,
    /// It has a new value, whatever was there.
    Sets,
    /// Its scope ends.
    Ends,
}

struct Block {
    /// Places in the order in which the code runs.
    from: usize,
    to: usize,
    next: Vec<usize>,
    /// The locals whose scope is open where it begins.
    open: Set,
}

/// What is there where a block begins.
#[derive(Clone)]
struct There {
    set: Set,
    lent: Set,
}

struct Finder<'a> {
    code: &'a Code,
    fun: &'a FnCode,
    /// Whose locals it has.
    owner: ClosureId,
    run: Vec<u32>,
    numbers: FxHashMap<What, usize>,
    all: Vec<What>,
    blocks: Vec<Block>,
    /// By place, the locals that end in front of it.
    ended: Vec<(usize, usize)>,
}

impl Resting {
    pub fn of(code: &Code, id: ClosureId) -> Resting {
        let fun = &code.fns[id.index()];
        let whole = [(0, fun.insts.len() as u32)];
        let order = if fun.order.is_empty() {
            &whole[..]
        } else {
            &fun.order[..]
        };
        let mut finder = Finder {
            code,
            fun,
            owner: fun.like.unwrap_or(id),
            run: order.iter().flat_map(|(from, to)| *from..*to).collect(),
            numbers: FxHashMap::default(),
            all: Vec::new(),
            blocks: Vec::new(),
            ended: Vec::new(),
        };
        finder.find()
    }
}

impl Finder<'_> {
    fn number(&mut self, what: What) -> usize {
        *self.numbers.entry(what).or_insert_with(|| {
            self.all.push(what);
            self.all.len() - 1
        })
    }
    fn find(&mut self) -> Resting {
        let in_captures = self.moved_captures();
        if self.fun.rests.is_empty() {
            return Resting { kept: Vec::new(), in_captures };
        }
        for (n, local) in self.code.locals.iter().enumerate() {
            let local_id = LocalId::new(n);
            if local.owner == self.owner && !in_captures.iter().any(|(is, ..)| *is == local_id) {
                self.number(What::Local(local_id));
            }
        }
        let begins = self.begins();
        self.number_results(&begins);
        self.make_blocks(&begins);
        self.find_scopes();
        let live = self.live();
        let there = self.there();
        self.kept(&live, &there, in_captures)
    }

    /// See `Resting::in_captures`.
    fn moved_captures(&self) -> Vec<(LocalId, u32, InstId)> {
        let (code, fun) = (self.code, self.fun);
        let is_label = |inst: u32| fun.labels.iter().any(|label| label.at == inst);
        let mut found = vec![];
        for &inst in self.run.iter().take_while(|inst| !is_label(**inst)) {
            let x = fun.insts[inst as usize];
            if ends(x.op) {
                break;
            }
            if x.op != Op::Store {
                continue;
            }
            let (View::Move(from) | View::Copy(from)) = Operand::of_bits(x.b).view() else {
                continue;
            };
            let to = code.places[x.a as usize];
            if to.len != 0 || code.locals[to.local.index()].owner != self.owner {
                continue;
            }
            let from = code.places[from.index()];
            let way = |place: Place| &code.projs[place.from as usize..][..place.len as usize];
            let capture = fun.captures.iter().position(|capture| {
                let place = code.places[capture.place.index()];
                capture.by == By::Move && place.local == from.local && way(place) == way(from)
            });
            if let Some(capture) = capture {
                found.push((to.local, capture as u32, InstId::new(inst as usize), from.local))
            }
        }
        if found.is_empty() {
            return vec![];
        }
        // Nobody else may name the variable, nor set the local a first time before.
        let mut named: FxHashMap<LocalId, u32> = FxHashMap::default();
        for inst in &self.run {
            self.each_place(fun.insts[*inst as usize], &mut |place, _| *named.entry(place.local).or_default() += 1);
        }
        found.retain(|(.., from)| named.get(from) == Some(&1));
        found.into_iter().map(|(to, capture, inst, _)| (to, capture, inst)).collect()
    }

    // The blocks.

    fn begins(&self) -> Vec<bool> {
        let fun = self.fun;
        let mut places = vec![usize::MAX; fun.insts.len() + 1];
        for (place, inst) in self.run.iter().enumerate() {
            places[*inst as usize] = place
        }
        let mut begins = vec![false; self.run.len() + 1];
        begins[0] = true;
        for label in &fun.labels {
            if let Some(place) = places.get(label.at as usize).filter(|place| **place != usize::MAX) {
                begins[*place] = true
            }
        }
        for (place, inst) in self.run.iter().enumerate() {
            let op = fun.insts[*inst as usize].op;
            begins[place + 1] |= ends(op) || matches!(op, Op::Unless | Op::Switch);
        }
        begins
    }
    /// Numbers for results that are used in another block than the one in which they are made.
    fn number_results(&mut self, begins: &[bool]) {
        let mut made = vec![usize::MAX; self.fun.insts.len()];
        let (mut block, mut found) = (0, vec![]);
        for (place, inst) in self.run.iter().enumerate() {
            block += usize::from(begins[place]);
            made[*inst as usize] = block;
            let mut used = |op: Operand| {
                if let Some(inst) = op.inst()
                    && made[inst.index()] != block
                {
                    found.push(inst)
                }
            };
            let x = self.fun.insts[*inst as usize];
            self.code.each_operand(&x, &mut used);
            self.each_place(x, &mut |place, _| self.indexes(place, &mut used));
        }
        for inst in found {
            self.number(What::Result(inst));
        }
    }
    fn make_blocks(&mut self, begins: &[bool]) {
        let from: Vec<usize> = (0..self.run.len()).filter(|place| begins[*place]).collect();
        let mut places = vec![usize::MAX; self.fun.insts.len()];
        for (place, inst) in self.run.iter().enumerate() {
            places[*inst as usize] = place
        }
        let block_at = |inst: u32| from.partition_point(|from| *from <= places[inst as usize]) - 1;
        let empty = Set::new(self.all.len());
        self.blocks = from
            .iter()
            .enumerate()
            .map(|(n, begin)| {
                let to = from.get(n + 1).copied().unwrap_or(self.run.len());
                let x = self.fun.insts[self.run[to - 1] as usize];
                let mut next = vec![];
                if !ends(x.op) && to < self.run.len() {
                    next.push(n + 1)
                }
                crate::order::targets(self.code, self.fun, x, |inst| next.push(block_at(inst)));
                Block { from: *begin, to, next, open: empty.clone() }
            })
            .collect();
    }
    /// Which locals are in a scope that is open, for each block, and where they end.
    fn find_scopes(&mut self) {
        let mut open = Set::new(self.all.len());
        // Of what no scope has, nothing is known.
        (0..self.all.len()).for_each(|n| open.put(n));
        let mut of_scopes: Vec<(usize, _)> = vec![];
        // Values of blocks, and where they are read.
        let mut taken: Vec<(LocalId, usize)> = vec![];
        for (_, tell) in &self.fun.told {
            if let Tell::Begin(local, _) = tell
                && let Some(n) = self.numbers.get(&What::Local(*local))
            {
                open.take(*n)
            }
        }
        let mut told = self.fun.told.iter().peekable();
        for block in 0..self.blocks.len() {
            let Block { from, to, .. } = self.blocks[block];
            for place in from..to {
                while let Some((_, tell)) = told.next_if(|(at, _)| *at as usize <= place) {
                    match *tell {
                        Tell::Close(scope) => of_scopes.retain(|(n, of)| {
                            if *of == scope {
                                open.take(*n)
                            }
                            *of != scope
                        }),
                        Tell::Begin(local, scope) => {
                            if let Some(n) = self.numbers.get(&What::Local(local)) {
                                of_scopes.retain(|(other, _)| other != n);
                                of_scopes.push((*n, scope));
                                open.put(*n)
                            }
                        }
                        // The value of a block is read where it is used, behind the end of the block.
                        Tell::Taken(id) => {
                            let reads = |at: &usize| self.reads(*at, id);
                            let read = (place..self.run.len()).find(reads).map_or(place, |at| at + 1);
                            taken.push((self.code.places[id.index()].local, read))
                        }
                        Tell::End(local) => {
                            if let Some(n) = self.numbers.get(&What::Local(local)) {
                                let later = taken.iter().rfind(|(is, read)| *is == local && *read > place);
                                self.ended.push((later.map_or(place, |(_, read)| *read), *n))
                            }
                        }
                        _ => {}
                    }
                }
                if place == from {
                    self.blocks[block].open.clone_from(&open)
                }
            }
        }
        self.ended.sort_unstable();
    }
    /// Is this place, by its number, an operand of the instruction?
    fn reads(&self, at: usize, id: PlaceId) -> bool {
        let mut found = false;
        self.code.each_operand(&self.fun.insts[self.run[at] as usize], |op| {
            found |= op != Operand::NOTHING && matches!(op.view(), View::Copy(of) | View::Move(of) if of == id)
        });
        found
    }

    // What an instruction does.

    /// Each place that it names, and what is done with it.
    fn each_place(&self, x: Inst, each: &mut dyn FnMut(Place, Does)) {
        let code = self.code;
        let at = |id: u32| code.places[id as usize];
        code.each_operand(&x, |op| match op.view() {
            _ if op == Operand::NOTHING => {}
            View::Copy(place) => each(at(place.0), Does::Uses),
            View::Move(place) => each(at(place.0), Does::Moves),
            View::Value(_) | View::Const(_) => {}
        });
        match x.op {
            Op::Borrow => each(at(x.a), Does::Lends),
            Op::Variant | Op::Len | Op::Bounds => each(at(x.a), Does::Uses),
            Op::Store => each(at(x.a), Does::Sets),
            Op::Join => each(at(code.joins[x.a as usize].place.0), Does::Sets),
            Op::Drop if x.flags != DropState::Empty as u8 => each(at(x.a), Does::Moves),
            Op::Closure => {
                for capture in &code.fns[x.a as usize].captures {
                    let how = if capture.by == By::Move {
                        Does::Moves
                    } else {
                        Does::Lends
                    };
                    each(at(capture.place.0), if capture.copies { Does::Uses } else { how })
                }
            }
            _ => {}
        }
    }
    fn chain(&self, mut chain: Option<DropId>, count: usize, each: &mut dyn FnMut(Place, Does)) {
        for _ in 0..count {
            let Some(id) = chain else { break };
            let node = self.fun.drops[id.index()];
            each(self.code.places[node.place.index()], Does::Uses);
            chain = node.next
        }
    }
    fn indexes(&self, place: Place, each: &mut dyn FnMut(Operand)) {
        for step in &self.code.projs[place.from as usize..][..place.len as usize] {
            if let Proj::Index(op) = step {
                each(*op)
            }
        }
    }
    /// What the instruction at a place does with what has a number, in order.
    fn does(&self, place: usize, each: &mut dyn FnMut(usize, Does)) {
        let from = self.ended.partition_point(|(at, _)| *at < place);
        for (_, n) in self.ended[from..].iter().take_while(|(at, _)| *at == place) {
            each(*n, Does::Ends)
        }
        let inst = self.run[place];
        let x = self.fun.insts[inst as usize];
        let result = |op: Operand, each: &mut dyn FnMut(usize, Does)| {
            if let Some(inst) = op.inst()
                && let Some(n) = self.numbers.get(&What::Result(inst))
            {
                each(*n, Does::Uses);
                // Which variant is there is looked up again behind a rest: see `kept_result`.
                let made = self.fun.insts[inst.index()];
                if made.op == Op::Variant
                    && let Some(n) = self.numbers.get(&What::Local(self.code.places[made.a as usize].local))
                {
                    each(*n, Does::Uses)
                }
            }
        };
        let mut found = vec![];
        self.code
            .each_operand(&x, |op| result(op, &mut |n, does| found.push((n, does))));
        let mut name = |named: Place, does: Does| {
            self.indexes(named, &mut |op| match op.view() {
                View::Copy(place) | View::Move(place) if op != Operand::NOTHING => {
                    let local = self.code.places[place.index()].local;
                    found.extend(self.numbers.get(&What::Local(local)).map(|n| (*n, Does::Uses)))
                }
                _ => result(op, &mut |n, does| found.push((n, does))),
            });
            let Some(n) = self.numbers.get(&What::Local(named.local)) else {
                return;
            };
            let way = &self.code.projs[named.from as usize..][..named.len as usize];
            let does = match does {
                // Behind a pointer: that itself is only read.
                Does::Lends if way.contains(&Proj::Deref) => Does::Uses,
                Does::Moves | Does::Sets if named.len > 0 => Does::Uses,
                does => does,
            };
            found.push((*n, does))
        };
        // What a panic drops, and a way out.
        let unwind = &self.fun.unwind;
        let due = unwind.partition_point(|(from, _)| *from <= inst).checked_sub(1);
        let has_own = matches!(x.op, Op::Exit | Op::Return | Op::Yield);
        let may_panic = !has_own && (x.can_leave() || x.op == Op::Drop);
        if let Some(due) = due.filter(|_| may_panic) {
            self.chain(unwind[due].1, usize::MAX, &mut name)
        }
        match x.op {
            Op::Exit => self.chain(chain_of(x.a), x.n.into(), &mut name),
            Op::Return => self.chain(chain_of(x.b), usize::MAX, &mut name),
            Op::Yield => self.chain(self.fun.rests[x.b as usize].drops, usize::MAX, &mut name),
            _ => {}
        }
        self.each_place(x, &mut name);
        // First what it reads.
        found.sort_by_key(|(_, does)| *does == Does::Sets);
        found.into_iter().for_each(|(n, does)| each(n, does));
        if let Some(n) = self.numbers.get(&What::Result(InstId::new(inst as usize))) {
            each(*n, Does::Sets)
        }
    }
    /// What goes in with the call that goes on behind this instruction.
    fn takes(&self, place: usize) -> Option<usize> {
        let x = self.fun.insts[self.run[place] as usize];
        if x.op != Op::Yield {
            return None;
        }
        let place: PlaceId = self.fun.rests[x.b as usize].takes?;
        self.numbers.get(&What::Local(self.code.places[place.index()].local)).copied()
    }

    // Forwards and backwards.

    /// By block, what is used in it or later before it is set again.
    fn live(&self) -> Vec<Set> {
        let mut live = vec![Set::new(self.all.len()); self.blocks.len()];
        let mut is_new = true;
        while is_new {
            is_new = false;
            for n in (0..self.blocks.len()).rev() {
                let mut now = self.used_behind(n, &live);
                for place in (self.blocks[n].from..self.blocks[n].to).rev() {
                    let mut all = vec![];
                    self.does(place, &mut |n, does| all.push((n, does)));
                    for (n, does) in all.into_iter().rev() {
                        match does {
                            Does::Uses | Does::Moves | Does::Lends => now.put(n),
                            Does::Sets | Does::Ends => now.take(n),
                        }
                    }
                }
                is_new |= live[n].add(&now)
            }
        }
        live
    }
    /// What is used after the last instruction of a block.
    fn used_behind(&self, block: usize, live: &[Set]) -> Set {
        let mut now = Set::new(self.all.len());
        for next in &self.blocks[block].next {
            now.add(&live[*next]);
        }
        if let Some(n) = self.takes(self.blocks[block].to - 1) {
            now.take(n)
        }
        now
    }
    fn step(&self, now: &mut There, n: usize, does: Does) {
        match does {
            Does::Uses => now.set.put(n),
            Does::Moves if !now.lent.has(n) => now.set.take(n),
            Does::Moves => {}
            Does::Sets => now.set.put(n),
            Does::Lends => {
                now.set.put(n);
                now.lent.put(n)
            }
            Does::Ends => {
                now.set.take(n);
                now.lent.take(n)
            }
        }
    }
    /// By block, what has a value where it begins, and what was lent.
    fn there(&self) -> Vec<There> {
        let empty = Set::new(self.all.len());
        let mut there = vec![There { set: empty.clone(), lent: empty }; self.blocks.len()];
        // Its parameters are there from the start; what is set by each call is not kept.
        let mut todo = vec![0];
        let mut seen = vec![false; self.blocks.len()];
        while let Some(n) = todo.pop() {
            seen[n] = true;
            let mut now = there[n].clone();
            for place in self.blocks[n].from..self.blocks[n].to {
                self.does(place, &mut |n, does| self.step(&mut now, n, does));
            }
            for &next in &self.blocks[n].next {
                let mut there_too = now.clone();
                there_too.set.retain(&self.blocks[next].open);
                there_too.lent.retain(&self.blocks[next].open);
                let is_new = there[next].set.add(&there_too.set) | there[next].lent.add(&there_too.lent);
                if is_new || !seen[next] {
                    todo.push(next)
                }
            }
        }
        there
    }

    fn kept(&self, live: &[Set], there: &[There], in_captures: Vec<(LocalId, u32, InstId)>) -> Resting {
        // By number, in how many states it is kept, and the last one of these.
        let mut states: Vec<(u32, u32)> = vec![(0, 0); self.all.len()];
        for (n, block) in self.blocks.iter().enumerate() {
            let last = self.fun.insts[self.run[block.to - 1] as usize];
            if last.op != Op::Yield {
                continue;
            }
            let mut now = there[n].clone();
            let mut dropped = Set::new(self.all.len());
            for place in block.from..block.to {
                self.does(place, &mut |n, does| self.step(&mut now, n, does));
            }
            self.chain(self.fun.rests[last.b as usize].drops, usize::MAX, &mut |place, _| {
                if let Some(n) = self.numbers.get(&What::Local(place.local)) {
                    dropped.put(*n)
                }
            });
            let mut used = self.used_behind(n, live);
            used.add(&now.lent);
            used.retain(&now.set);
            used.add(&dropped);
            for n in used.each() {
                states[n] = (states[n].0 + 1, last.b)
            }
        }
        let is_kept = |n: usize| states[n].0 > 0;
        let mut only_in: Vec<Option<u32>> = states.iter().map(|(count, last)| (*count == 1).then_some(*last)).collect();
        for (a, b) in self.together(live, there, &is_kept) {
            if let (Some(x), Some(y)) = (only_in[a], only_in[b])
                && x != y
            {
                only_in[a] = None
            }
        }
        let ty = |what| match what {
            What::Local(local) => self.code.locals[local.index()].ty,
            What::Result(inst) => self.fun.insts[inst.index()].ty,
        };
        let kept = (0..self.all.len()).filter(|n| is_kept(*n)).map(|n| {
            let what = self.all[n];
            Kept { what, ty: ty(what).term(), only_in: only_in[n] }
        });
        Resting { kept: kept.collect(), in_captures }
    }
    /// The local that the next instruction gives what this one has made: it may be written there at once.
    fn sets_next(&self, place: usize) -> Option<usize> {
        let next = self.fun.insts[*self.run.get(place + 1)? as usize];
        if next.op != Op::Store {
            return None;
        }
        let made = Operand::of_bits(next.b).inst()?;
        let is_it = made.index() == self.run[place] as usize;
        let to = self.code.places[next.a as usize];
        self.numbers.get(&What::Local(to.local)).copied().filter(|_| is_it)
    }
    /// Pairs of what is there at the same moment, those that are in most pairs first.
    fn together(&self, live: &[Set], there: &[There], is_kept: &dyn Fn(usize) -> bool) -> Vec<(usize, usize)> {
        let mut pairs = std::collections::BTreeSet::new();
        let mut pair = |a: usize, b: usize| {
            if a != b && is_kept(a) && is_kept(b) {
                pairs.insert((a, b));
                pairs.insert((b, a));
            }
        };
        for (block_number, block) in self.blocks.iter().enumerate() {
            let mut now = there[block_number].clone();
            let mut used = live[block_number].clone();
            used.add(&now.lent);
            now.set.retain(&used);
            for place in block.from..block.to {
                // Also with what it reads to make the value: that may be copied while the value is written.
                let mut there = now.set.clone();
                let mut set = vec![];
                self.does(place, &mut |n, does| {
                    self.step(&mut now, n, does);
                    match does {
                        Does::Sets => set.push(n),
                        // That is before the instruction.
                        Does::Ends => there.take(n),
                        _ => {}
                    }
                });
                set.extend(self.sets_next(place));
                there.add(&now.set);
                for n in set {
                    there.each().for_each(|other| pair(n, other))
                }
            }
            // What the next call brings is written while the rest is there.
            if let Some(n) = self.takes(block.to - 1) {
                let mut behind = self.used_behind(block_number, live);
                behind.add(&now.lent);
                behind.retain(&now.set);
                behind.each().for_each(|other| pair(n, other))
            }
        }
        let mut count: FxHashMap<usize, u32> = FxHashMap::default();
        for (a, _) in &pairs {
            *count.entry(*a).or_default() += 1
        }
        let mut pairs: Vec<_> = pairs.into_iter().collect();
        pairs.sort_by_key(|(a, b)| (std::cmp::Reverse(count[a]), *a, *b));
        pairs
    }
}

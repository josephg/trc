//! What holds of a body behind each step that makes or changes one, and the checker of it. It runs in builds with debug
//! assertions, and with `VERIFY` in the environment (the fuzzers set it; 2: it also prints the body), and names the
//! step that broke a rule. Without it such a fault makes wrong code without a word, and mostly somewhere else.
//!
//! `Rule` is the contract: whoever writes instructions keeps to all of it, and whoever reads them relies on nothing
//! else. A pass that relies on a new rule adds it there. What today's reader of bodies does not keep to stands apart,
//! in `todays_reader`, and goes with it.
//!
//! Locals that are read and never set are no fault: the payload of a value that is always `None` is one.
use crate::inline::kept_from_registers;
use crate::op::{Does, Gives, Reads};
use crate::{glob::*, ir::*};

pub static ON: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| cfg!(debug_assertions) || std::env::var_os("VERIFY").is_some());

/// What a body has been through.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// `Fx` has read it, and all types are known. What is due has not been looked at.
    Read,
    /// `Fx::elab` has said what each `DROP` drops.
    Drops,
    /// `Fx::states` has made one that stops into one that goes on.
    States,
    /// It is as others get it: the generators, the optimiser, the evaluator.
    Finished,
    /// This walk of the optimiser has gone over it. Until its last one there are no ranges of locals and no counts.
    Walk(&'static str),
    /// The optimiser is done.
    Optimised,
}
impl std::fmt::Display for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Step::Read => "after reading it",
            Step::Drops => "after deciding its drops",
            Step::States => "after making its states",
            Step::Finished => "when it is finished",
            Step::Walk(name) => return write!(f, "after `{name}` of the optimiser"),
            Step::Optimised => "after inlining",
        })
    }
}

/// What must hold.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rule {
    /// Each number names something that is there: a local, a label, a path, a type, words of `extra`.
    Numbers,
    /// Kinds of which `op.rs` says that they are `Early` are gone when their step is over: `YIELD` behind `States`, the
    /// others behind `Drops`.
    Kinds,
    /// Each type is known, or depends only on parameters of the fn.
    Types,
    /// An instruction uses only those before it.
    Order,
    /// And only those that have a value.
    Values,
    /// The value has been made on every way to where it is used.
    EveryWay,
    /// Behind a label or a jump there is a label: nothing stands where nobody gets to. The code ends with something
    /// that nothing follows.
    Reached,
    /// Each label that is jumped to is there, once, and counts its jumps.
    Labels,
    /// Jumps lead forward, but for those to the start of a loop that they are in.
    Forward,
    /// Loops lie within one another or apart, and nothing jumps into one.
    Loops,
    /// A value that is used behind a label or a call lives in a local, as no scratch register keeps it.
    Crossing,
    /// A local is there from where it is set to where it is used, and if it was there before a loop, to the end of
    /// that.
    Ranges,
    /// What is in memory is named by its address, and only that has one.
    Memory,
    /// Each instruction says how often it is used, up to 254; 255 is that often or more, or never to be freed.
    Uses,
    /// A local says behind which instruction it does not change any more.
    LastChange,
    /// `RET2` comes right behind its call.
    Second,
    /// A test that leaves its result to a branch comes right before that, and nobody else asks for it.
    Tests,
    /// `SET`s that depend on a test come right behind their `WHEN`, those for yes first.
    Choices,
    /// What is copied or filled fits into the local where it lies.
    Room,
    /// Nothing is copied to a place that it overlaps, unless in one piece.
    Overlaps,
    /// The result of a call in memory does not go to the place of an argument: the callee writes it while it may still
    /// read what it got. And one that comes in registers goes to a local.
    Results,
    /// No local holds a float at one time and an integer at another: they are in other registers.
    Floats,
    /// The places of panics are in the order of the instructions, and each is of one that may panic.
    Places,
    /// What is due in a panic is in that order, too, and each node leads to one before it.
    Due,
}
impl Rule {
    #[cfg(test)]
    const ALL: &[Rule] = {
        use Rule::*;
        &[
            Numbers, Kinds, Types, Order, Values, EveryWay, Reached, Labels, Forward, Loops, Crossing, Ranges, Memory, Uses,
            LastChange, Second, Tests, Choices, Room, Overlaps, Results, Floats, Places, Due,
        ]
    };
    /// Does it hold behind `step`, whoever wrote the body?
    fn holds_behind(self, step: Step) -> bool {
        match (self, step) {
            // Known when all is written, and brought up to date only then.
            (
                Rule::Crossing | Rule::Ranges | Rule::Uses | Rule::LastChange | Rule::Tests | Rule::Loops | Rule::Places,
                Step::Walk(_),
            ) => false,
            // A coroutine is made while the fn around it is still read.
            (Rule::Types, Step::States) => false,
            _ => true,
        }
    }
}

/// What it asks of types.
pub trait Types {
    /// Of one in the list of the body.
    fn resolved(&self, t: Ty) -> Ty;
    /// In bytes, if that is known: of one that depends on no parameter and has a size.
    fn size(&self, t: Ty) -> Option<u64>;
    fn is_float(&self, t: Ty) -> bool;
    /// Does a call with these words in `extra` give such a value in registers?
    fn is_in_registers(&self, call: &[u32], t: Ty) -> bool;
    /// Size of a pointer.
    fn word(&self) -> u64;
}
struct Of<'a>(&'a G, &'a [Ty]);
impl Types for Of<'_> {
    fn resolved(&self, t: Ty) -> Ty {
        // While the fn around a closure is still read, the list is empty.
        if t != Ty::NONE && t.is_local() && t.local_number() as usize >= self.1.len() {
            return t;
        }
        res(self.0, self.1, t)
    }
    fn size(&self, t: Ty) -> Option<u64> {
        let (g, t) = (self.0, self.resolved(t));
        (t != Ty::NONE && !t.is_local() && !g.hasp(t) && !g.no_size(t)).then(|| g.layout(t).size as u64)
    }
    fn is_float(&self, t: Ty) -> bool {
        self.size(t).is_some() && self.0.layout(self.resolved(t)).kind & FL != 0
    }
    fn is_in_registers(&self, call: &[u32], t: Ty) -> bool {
        kept_from_registers(self.0, call, self.resolved(t))
    }
    fn word(&self) -> u64 {
        self.0.pw as u64
    }
}

/// A fault: the rule, and what is wrong where.
type Fault = (Rule, String);

/// Checks `b` behind `step`. `sized`: nothing is left of branches for values of other sizes, as `transmute` has them.
pub fn verify(g: &G, b: &Ir, step: Step, sized: bool) {
    let wrong = faults(&Of(g, b.ltres), b, step, sized);
    if !wrong.is_empty() {
        tell(g, wrong, step, || b.dump(g, &step.to_string()));
    }
}
impl crate::fx::Fx<'_> {
    /// Checks the body that is being made, in builds that do.
    #[inline]
    pub fn verify(&self, step: Step) {
        if *ON {
            verify(self.g, &self.b.ir(), step, false);
        }
    }
}
#[cold]
fn tell(_g: &G, mut wrong: Vec<Fault>, step: Step, dump: impl FnOnce()) {
    if std::env::var_os("VERIFY").is_some_and(|x| x == "2") {
        dump();
    }
    if std::env::var_os("VERIFY").is_some_and(|x| x == "survey") {
        let mut rules: Vec<Rule> = vec![];
        for (rule, what) in &wrong {
            if !rules.contains(rule) {
                rules.push(*rule);
                eprintln!("SURVEY {step:?} {rule:?} {what}");
            }
        }
        return;
    }
    wrong.truncate(12);
    let wrong: Vec<String> = wrong.into_iter().map(|(rule, what)| format!("{what} ({rule:?})")).collect();
    fail(0, format!("internal: a body is wrong {step}: {}", wrong.join("; ")));
}

/// Where the code of a body goes: its blocks, and for each the one before it that all ways lead through.
struct Flow {
    above: Vec<u32>,
    deep: Vec<u32>,
    /// Of each instruction the block, or `NONE` if nothing gets there.
    of: Vec<u32>,
    /// The first instruction behind the label, and behind the call, that is the last before it.
    kept_from: Vec<u32>,
    /// Of each label where it is, or `NONE`.
    place: Vec<u32>,
}
impl Flow {
    /// The last block that all ways to `x` and to `y` lead through.
    fn meet(&self, mut x: u32, mut y: u32) -> u32 {
        while x != y {
            if self.deep[x as usize] >= self.deep[y as usize] {
                x = self.above[x as usize];
            } else {
                y = self.above[y as usize];
            }
        }
        x
    }
    fn block(&mut self, above: u32) -> u32 {
        self.above.push(above);
        self.deep.push(self.deep[above as usize] + 1);
        self.above.len() as u32 - 1
    }
    /// Has whoever gets to instruction `to` been at `from`?
    fn leads_by(&self, from: usize, to: usize) -> bool {
        let (from, to) = (self.of[from], self.of[to]);
        from != NONE && self.meet(from, to) == from
    }
    /// Jumps back do not matter for it, as nothing jumps into a loop.
    fn of(b: &Ir, wrong: &mut Vec<Fault>) -> Flow {
        let n = b.insts.len();
        let mut f = Flow {
            above: vec![0],
            deep: vec![0],
            of: vec![NONE; n],
            kept_from: vec![0; n],
            place: vec![NONE; b.labels.len()],
        };
        let mut comes: Vec<Option<u32>> = vec![None; b.labels.len()];
        // The block that goes on here, if one does.
        let mut now = Some(0);
        let (mut kept_from, mut told) = (0, false);
        for (p, i) in b.insts.iter().enumerate() {
            f.kept_from[p] = kept_from;
            if i.op() == op::LABEL {
                let l = root(b, i.a);
                if f.place[l] != NONE {
                    wrong.push((Rule::Labels, format!("%{p}: L{l} is also at %{}", f.place[l])));
                }
                f.place[l] = p as u32;
                kept_from = p as u32 + 1;
                now = match (comes[l], now) {
                    (Some(x), Some(y)) => Some(f.meet(x, y)),
                    (x, y) => x.or(y),
                };
                if now.is_none() {
                    wrong.push((Rule::Reached, format!("%{p}: nothing gets to L{l}")));
                }
                told = now.is_none();
                now = now.map(|above| f.block(above));
                f.of[p] = now.unwrap_or(NONE);
                continue;
            }
            f.of[p] = now.unwrap_or(NONE);
            let Some(block) = now else {
                if i.op() != op::NOP && !told {
                    wrong.push((Rule::Reached, format!("%{p}: behind a jump")));
                    told = true;
                }
                continue;
            };
            if let Some(l) = target(b, i) {
                comes[l] = Some(comes[l].map_or(block, |x| f.meet(x, block)));
                if !i.op().ends() {
                    now = Some(f.block(block));
                }
            }
            if i.op().ends() {
                now = None;
            }
            if i.op().row().does == Does::Calls {
                kept_from = p as u32;
            }
        }
        if now.is_some() {
            wrong.push((Rule::Reached, "the code has no end".into()));
        }
        f
    }
}
/// The label that `l` stands for.
fn root(b: &Ir, mut l: u32) -> usize {
    while b.labels[l as usize].alias != 0 {
        l = b.labels[l as usize].alias;
    }
    l as usize
}
/// Where it may jump to.
fn target(b: &Ir, i: &Inst) -> Option<usize> {
    match i.op() {
        op::JMP | op::YIELD => Some(root(b, i.a)),
        op::BRT | op::BRF => Some(root(b, i.b)),
        _ => None,
    }
}

/// All faults of `b` behind `step`.
fn faults(types: &dyn Types, b: &Ir, step: Step, sized: bool) -> Vec<Fault> {
    let mut wrong = vec![];
    numbers(b, step, &mut wrong);
    if !wrong.is_empty() {
        // The others would look for what is not there.
        return wrong;
    }
    let flow = Flow::of(b, &mut wrong);
    let c = Check { types, b, step, flow: &flow, nest: &Nest::of(b) };
    c.kinds(&mut wrong);
    c.operands(&mut wrong);
    c.labels(&mut wrong);
    c.loops(&mut wrong);
    c.neighbours(&mut wrong);
    c.room(sized, &mut wrong);
    c.panics(&mut wrong);
    wrong.retain(|(rule, _)| rule.holds_behind(step));
    wrong
}

fn numbers(b: &Ir, step: Step, wrong: &mut Vec<Fault>) {
    let elaborated = !matches!(step, Step::Read);
    let mut wrong = |p: usize, what: String| wrong.push((Rule::Numbers, format!("%{p}: {what}")));
    for (l, x) in b.labels.iter().enumerate() {
        let (mut at, mut left) = (x.alias, b.labels.len());
        while at != 0 && left != 0 && (at as usize) < b.labels.len() {
            (at, left) = (b.labels[at as usize].alias, left - 1);
        }
        if at != 0 {
            return wrong(0, format!("L{l} stands for no label"));
        }
    }
    let is_type = |t: Ty| step == Step::States || t == Ty::NONE || !t.is_local() || (t.local_number() as usize) < b.ltres.len();
    for (p, i) in b.insts.iter().enumerate() {
        let is_there = |l: u32| (l as usize) < b.locals.len();
        let extra = |from: u32, n: usize| b.extra.get(from as usize..).is_some_and(|e| e.len() >= n);
        // As many words as it says that there are.
        let has_words = match i.op().row().reads {
            Reads::Moved => extra(i.a, 4),
            Reads::Called => {
                let types = if i.op() == op::CALLG { 2 } else { 1 };
                extra(i.b, 2) && extra(i.b, 2 + types * (b.extra[i.b as usize] & NARGS) as usize)
            }
            Reads::Swapped => extra(i.b, 2),
            _ if i.op() == op::DSET && i.b != 0 => extra(i.a, i.b as usize),
            _ if i.op() == op::DROP && elaborated => match i.left() {
                Left::Parts(at) => extra(at, 1) && extra(at, 1 + 2 * b.extra[at as usize] as usize),
                _ => true,
            },
            _ => true,
        };
        if !has_words {
            wrong(p, "its words are not all there".into());
            continue;
        }
        for r in i.refs(b.extra) {
            let n = ri(r);
            let is_there = match rk(r) {
                TMP => n < b.insts.len(),
                LOC | ADDR => is_there(n as u32),
                BIG => n < b.bigs.len(),
                IMM | OBJ => true,
                _ => false,
            };
            if !is_there {
                wrong(p, format!("no operand {}:{n}", rk(r)));
            }
        }
        let names = match i.op() {
            op::SET => is_there(i.a),
            op::DSET if i.b == 0 => is_there(i.a),
            op::DSET => b.extra[i.a as usize..][..i.b as usize].iter().all(|l| is_there(*l)),
            op::DROP if !elaborated => i.b == NONE || (i.b as usize) < b.paths.len(),
            op::DROP => match i.left() {
                Left::IfFlag(flag) => is_there(flag),
                Left::All => true,
                Left::Parts(at) => parts_left(b.extra, at)
                    .iter()
                    .all(|x| (x.0 as usize) < b.paths.len() && (x.1 >= ST_LIVE || is_there(x.1))),
            },
            op::INITP | op::MOVEP | op::VARP => (i.a as usize) < b.paths.len(),
            op::LABEL | op::JMP | op::YIELD => (i.a as usize) < b.labels.len(),
            op::BRT | op::BRF => (i.b as usize) < b.labels.len(),
            op::CALL | op::CALLG if i.a & GENF != 0 => ((i.a & !GENF) as usize) < b.gcalls.len(),
            _ => true,
        };
        if !names {
            wrong(p, format!("{:?} names something that is not there", i.op()));
        }
        if !is_type(i.ty) || i.op().has_type_in_b() && !is_type(Ty::of_bits(i.b)) {
            wrong(p, "no such type".into());
        }
        if i.crosses() && !i.crossing_local(p, b.bigcross).is_some_and(is_there) {
            wrong(p, "it lives in no local".into());
        }
    }
    if let Some(l) = b.locals.iter().position(|l| !is_type(l.ty)) {
        wrong(0, format!("no such type for l{l}"));
    }
}

/// Which loops are around each instruction. What it says is right if they lie within one another or apart.
struct Nest {
    /// The innermost one, or 0.
    of: Vec<u32>,
    /// Of each loop the one around it, or 0.
    around: Vec<u32>,
}
impl Nest {
    fn of(b: &Ir) -> Nest {
        let mut order: Vec<u32> = (1..b.loops.len() as u32).collect();
        let range = |l: u32| &b.loops[l as usize];
        order.sort_by_key(|l| (range(*l).start, std::cmp::Reverse(range(*l).end)));
        let mut nest = Nest { of: vec![0; b.insts.len()], around: vec![0; b.loops.len()] };
        let (mut next, mut open) = (order.into_iter().peekable(), 0);
        for p in 0..b.insts.len() as u32 {
            loop {
                while open != 0 && range(open).end <= p {
                    open = nest.around[open as usize];
                }
                let Some(l) = next.next_if(|l| range(*l).start <= p) else { break };
                nest.around[l as usize] = open;
                open = l;
            }
            nest.of[p as usize] = open;
        }
        nest
    }
    /// Those around instruction `p`, the innermost first.
    fn around(&self, p: usize) -> impl Iterator<Item = u32> + '_ {
        let some = |l: u32| (l != 0).then_some(l);
        std::iter::successors(some(self.of[p]), move |l| some(self.around[*l as usize]))
    }
}

struct Check<'a> {
    types: &'a dyn Types,
    b: &'a Ir<'a>,
    step: Step,
    flow: &'a Flow,
    nest: &'a Nest,
}
impl Check<'_> {
    fn kinds(&self, wrong: &mut Vec<Fault>) {
        for (p, i) in self.b.insts.iter().enumerate() {
            let is_over = match i.op() {
                op::YIELD => !matches!(self.step, Step::Read | Step::Drops),
                o => o.row().does == Does::Early && self.step != Step::Read,
            };
            if is_over {
                wrong.push((Rule::Kinds, format!("%{p}: there is still a {:?}", i.op())));
            }
            let known = |t: Ty| t == Ty::NONE || !self.types.resolved(t).is_local();
            if !known(i.ty) || i.op().has_type_in_b() && !known(Ty::of_bits(i.b)) {
                wrong.push((Rule::Types, format!("%{p}: a type that is not known")));
            }
        }
    }
    /// Does local `l` lie in memory? The second half of a pair does, too.
    fn in_memory(&self, l: usize) -> bool {
        let locals = self.b.locals;
        locals[l].flags & (MEM | PAIR) != 0 || l > 0 && locals[l - 1].flags & PAIR != 0
    }
    /// Is local `l` there at instruction `p`?
    fn is_there(&self, l: usize, p: usize) -> bool {
        let x = &self.b.locals[l];
        self.in_memory(l) || x.start as usize <= p && p <= x.end as usize
    }
    fn operands(&self, wrong: &mut Vec<Fault>) {
        let b = self.b;
        let mut uses = vec![0u32; b.insts.len()];
        for (p, i) in b.insts.iter().enumerate() {
            if self.flow.of[p] == NONE {
                // Told by `Reached`. It counts as a use all the same.
                i.refs(b.extra).filter(|r| rk(*r) == TMP).for_each(|r| uses[ri(r)] += 1);
                continue;
            }
            for r in i.refs(b.extra) {
                let l = ri(r);
                match rk(r) {
                    TMP => {
                        uses[l] += 1;
                        self.value(p, l, wrong);
                    }
                    LOC if self.in_memory(l) => wrong.push((Rule::Memory, format!("%{p}: l{l} is in memory"))),
                    LOC => self.local(p, l, wrong),
                    ADDR if !self.in_memory(l) => wrong.push((Rule::Memory, format!("%{p}: l{l} has no address"))),
                    _ => {}
                }
            }
            if i.op() == op::SET {
                let l = i.a as usize;
                if !self.is_there(l, p) {
                    wrong.push((Rule::Ranges, format!("%{p}: l{l} does not reach here")));
                }
                if (b.locals[l].last_mod as usize) < p + 1 {
                    let last = b.locals[l].last_mod;
                    wrong.push((Rule::LastChange, format!("%{p}: l{l} is said to change last at {last}")));
                }
            }
        }
        for (p, i) in b.insts.iter().enumerate() {
            if i.uses != u8::MAX && i.uses as u32 != uses[p] {
                wrong.push((Rule::Uses, format!("%{p}: {} uses, not {}", uses[p], i.uses)));
            }
        }
    }
    /// Instruction `p` uses the value of `t`.
    fn value(&self, p: usize, t: usize, wrong: &mut Vec<Fault>) {
        let b = self.b;
        if t >= p {
            return wrong.push((Rule::Order, format!("%{p}: uses %{t}, which comes later")));
        }
        let made = &b.insts[t];
        if made.op().gives() == Gives::Nothing {
            return wrong.push((Rule::Values, format!("%{p}: uses %{t}, a {:?}, which has no value", made.op())));
        }
        if !self.flow.leads_by(t, p) {
            wrong.push((Rule::EveryWay, format!("%{p}: uses %{t}, which is not made on every way")));
        }
        match made.crossing_local(t, b.bigcross) {
            Some(l) if !self.is_there(l as usize, p) || !self.is_there(l as usize, t) => {
                wrong.push((Rule::Ranges, format!("%{p}: uses %{t}, whose local l{l} does not reach here")));
            }
            Some(l) => self.to_the_end_of_loops(p, l as usize, wrong),
            None if (t as u32) < self.flow.kept_from[p] => {
                wrong.push((Rule::Crossing, format!("%{p}: uses %{t} behind a label or call without a local")));
            }
            None => {}
        }
    }
    /// Instruction `p` uses local `l`, which is in no memory.
    fn local(&self, p: usize, l: usize, wrong: &mut Vec<Fault>) {
        if !self.is_there(l, p) {
            wrong.push((Rule::Ranges, format!("%{p}: l{l} does not reach here")));
        } else {
            self.to_the_end_of_loops(p, l, wrong);
        }
    }
    /// What is there before a loop, and used in it, is there until its end.
    fn to_the_end_of_loops(&self, p: usize, l: usize, wrong: &mut Vec<Fault>) {
        let x = &self.b.locals[l];
        if self.in_memory(l) {
            return;
        }
        let cut = |o: u32| {
            let o = &self.b.loops[o as usize];
            o.start >= x.start && x.end < o.end && self.b.loops[x.loopid as usize].end < o.end
        };
        if self.nest.around(p).any(cut) {
            wrong.push((Rule::Ranges, format!("%{p}: l{l} does not reach to the end of the loop")));
        }
    }
    fn labels(&self, wrong: &mut Vec<Fault>) {
        let (b, place) = (self.b, &self.flow.place);
        let mut refs = vec![0; b.labels.len()];
        for (p, i) in b.insts.iter().enumerate() {
            let Some(l) = target(b, i) else { continue };
            refs[l] += 1;
            let to = place[l];
            if to != NONE && to as usize <= p && self.flow.of[p] != NONE {
                if !self.nest.around(p).any(|x| self.is_start(x, to)) {
                    wrong.push((Rule::Forward, format!("%{p}: jumps back to L{l}, which begins no loop around it")));
                }
            }
        }
        for (l, n) in refs.into_iter().enumerate().filter(|x| b.labels[x.0].alias == 0) {
            let told = b.labels[l].refs & !NOWAY;
            if n != told {
                wrong.push((Rule::Labels, format!("L{l}: {n} jumps, not {told}")));
            }
            if n != 0 && place[l] == NONE {
                wrong.push((Rule::Labels, format!("L{l} is nowhere")));
            }
        }
    }
    /// Does loop `x` begin at instruction `to`, or with nothing before that?
    fn is_start(&self, x: u32, to: u32) -> bool {
        let start = self.b.loops[x as usize].start;
        start <= to && self.b.insts[start as usize..to as usize].iter().all(|i| i.op() == op::NOP)
    }
    fn loops(&self, wrong: &mut Vec<Fault>) {
        let b = self.b;
        for (l, around) in b.loops.iter().zip(&self.nest.around).skip(1) {
            if l.start > l.end || *around != 0 && b.loops[*around as usize].end < l.end {
                let what = format!("the loop from %{} is neither within another one nor apart", l.start);
                wrong.push((Rule::Loops, what));
            }
        }
        for (p, i) in b.insts.iter().enumerate() {
            let Some(to) = target(b, i).map(|l| self.flow.place[l]).filter(|to| *to != NONE) else { continue };
            let is_outside = |l: u32| !(b.loops[l as usize].start..b.loops[l as usize].end).contains(&(p as u32));
            let enters = |l: u32| is_outside(l) && !self.is_start(l, to);
            if self.flow.of[p] != NONE && self.nest.around(to as usize).any(enters) {
                wrong.push((Rule::Loops, format!("%{p}: jumps into a loop")));
            }
        }
    }
    /// Those that have to stand right behind another one.
    fn neighbours(&self, wrong: &mut Vec<Fault>) {
        let b = self.b;
        for (p, i) in b.insts.iter().enumerate() {
            let before = p.checked_sub(1).map(|q| &b.insts[q]);
            if i.op() == op::RET2 && !before.is_some_and(|x| matches!(x.op(), op::CALL | op::CALLG)) {
                wrong.push((Rule::Second, format!("%{p}: a second result that is not behind its call")));
            }
            if i.is_arm() {
                let is_first = before.is_some_and(|x| x.op() == op::WHEN);
                match before.filter(|x| x.is_arm()) {
                    _ if is_first => {}
                    None => wrong.push((Rule::Choices, format!("%{p}: depends on a test that is not before it"))),
                    Some(x) if x.only_if() == OnlyIf::False && i.only_if() == OnlyIf::True => {
                        wrong.push((Rule::Choices, format!("%{p}: is for yes, behind one for no")));
                    }
                    Some(_) => {}
                }
            }
            if i.op().gives() == Gives::Bool && i.goes() == Goes::Branch {
                let is_asked = b.insts.get(p + 1).is_some_and(|n| {
                    matches!(n.op(), op::BRT | op::BRF | op::WHEN) && n.a == mk(TMP, p as u32) && i.uses == 1
                });
                if !is_asked {
                    wrong.push((Rule::Tests, format!("%{p}: a test that is not before the only branch on it")));
                }
            }
        }
    }
    /// How long local `l` is, if it is in memory and has a size of its own.
    fn length(&self, l: usize) -> Option<u64> {
        let locals = self.b.locals;
        if l > 0 && locals[l - 1].flags & PAIR != 0 {
            Some(self.types.word())
        } else if locals[l].flags & PAIR != 0 {
            Some(2 * self.types.word())
        } else {
            self.types.size(locals[l].ty)
        }
    }
    fn room(&self, sized: bool, wrong: &mut Vec<Fault>) {
        let (b, types) = (self.b, self.types);
        for (p, i) in b.insts.iter().enumerate() {
            if self.flow.of[p] == NONE {
                continue;
            }
            // `n` bytes at `r` + `off` are copied or filled. Of single loads and stores nothing can be said:
            // `transmute` and the like have branches for values of other sizes, which are never taken. Copies have a
            // mark there.
            let mut within = |r: Ref, off: u32, n: u64| {
                let is_too_long =
                    sized && i.b & PAST == 0 && rk(r) == ADDR && self.length(ri(r)).is_some_and(|m| off as u64 + n > m);
                if is_too_long {
                    let what = format!("%{p}: {n} bytes at l{} + {off}, which is not as long", ri(r));
                    wrong.push((Rule::Room, what));
                }
            };
            match i.op() {
                op::COPY => {
                    let &[to, at, from, off] = &b.extra[i.a as usize..][..4] else { unreachable!() };
                    let Some(n) = types.size(i.ty) else { continue };
                    within(to, at, n);
                    within(from, off, n);
                    // It goes in any order, but for one that is read before anything is written.
                    if !i.is_whole() && to == from && at != off && (at.abs_diff(off) as u64) < n {
                        wrong.push((Rule::Overlaps, format!("%{p}: copies a part over itself")));
                    }
                }
                op::FILL => {
                    let &[to, at, from, times] = &b.extra[i.a as usize..][..4] else { unreachable!() };
                    let (Some(n), None) = (types.size(i.ty), Len::of_bits(times).ty()) else { continue };
                    within(to, at, n * times as u64);
                    if i.is_from_address() {
                        within(from, 0, n);
                    }
                }
                op::CALL | op::CALLG => {
                    let e = &b.extra[i.b as usize..];
                    let args = &e[2..2 + (e[0] & NARGS) as usize];
                    if e[1] == NOREF || types.resolved(i.ty).is_local() || types.size(i.ty).is_none() {
                        continue;
                    }
                    let in_registers = types.is_in_registers(e, i.ty);
                    if rk(e[1]) == ADDR && !in_registers && args.contains(&e[1]) {
                        wrong.push((Rule::Results, format!("%{p}: its result goes to the place of an argument")));
                    }
                    if i.op() == op::CALLG && rk(e[1]) != ADDR && in_registers {
                        wrong.push((Rule::Results, format!("%{p}: its result goes from registers to what is no local")));
                    }
                }
                op::SET if rk(i.b) == TMP => {
                    let value = &b.insts[ri(i.b)];
                    let from = match value.op().gives() {
                        Gives::Own => value.ty,
                        Gives::Bool => t::BOOL,
                        Gives::Discriminant => t::I64,
                        Gives::Word | Gives::Nothing => t::USIZE,
                    };
                    let to = b.locals[i.a as usize].ty;
                    let is_known = types.size(to).is_some() && types.size(from).is_some();
                    if is_known && types.is_float(to) != types.is_float(from) {
                        wrong.push((Rule::Floats, format!("%{p}: a float and an integer in one local")));
                    }
                }
                _ => {}
            }
        }
    }
    fn panics(&self, wrong: &mut Vec<Fault>) {
        let b = self.b;
        if b.at.windows(2).any(|w| w[0].i >= w[1].i) || b.at.last().is_some_and(|a| a.i as usize >= b.insts.len()) {
            wrong.push((Rule::Places, "the places of panics are not in order".into()));
        }
        for a in b.at {
            // What a `drop` panics with is not ours to tell.
            if b.insts.get(a.i as usize).is_some_and(|i| !i.op().may_panic() || i.op() == op::DROP) {
                wrong.push((Rule::Places, format!("%{}: has a place, but does not panic", a.i)));
            }
        }
        if b.due.windows(2).any(|w| w[0].0 > w[1].0) {
            wrong.push((Rule::Due, "what is due in a panic is not in order".into()));
        }
        let is_node = |k: u32, below: usize| k == NONE || (k as usize) < below;
        if b.due.iter().any(|d| !is_node(d.1, b.nodes.len()))
            || b.nodes.iter().enumerate().any(|(k, n)| !is_node(n.up, k))
        {
            wrong.push((Rule::Due, "what is due in a panic leads nowhere".into()));
        }
    }
}

/// Each rule is broken here on purpose, in a body that keeps to all of them.
#[cfg(test)]
mod tests {
    use super::*;

    /// Types as these tests need them: all primitive, but for pairs of two words, `PAIR_TY`.
    struct Plain;
    const PAIR_TY: Ty = Ty::at(1000);
    impl Types for Plain {
        fn resolved(&self, t: Ty) -> Ty {
            t
        }
        fn size(&self, t: Ty) -> Option<u64> {
            match t {
                PAIR_TY => Some(16),
                t::BOOL => Some(1),
                t::USIZE | t::I64 | t::F64 => Some(8),
                _ => None,
            }
        }
        fn is_float(&self, t: Ty) -> bool {
            t == t::F64
        }
        fn is_in_registers(&self, _: &[u32], _: Ty) -> bool {
            false
        }
        fn word(&self) -> u64 {
            8
        }
    }
    // The locals of `sound`, and where in it what stands.
    const N: u32 = 0;
    const HELD: u32 = 1;
    const FROM: u32 = 2;
    const TO: u32 = 3;
    const HEAD: u32 = 1;
    const OUT: u32 = 2;
    const START: usize = 1;
    const ENDS: usize = 2;
    const TEST: usize = 3;
    const BRANCH: usize = 4;
    const MINUS: usize = 5;
    const BACK: usize = 7;
    const COPY_: usize = 9;
    const CALL_: usize = 10;
    const SECOND: usize = 11;
    const RET_: usize = 13;

    fn local(ty: Ty, end: u32, flags: u8, last_mod: u32) -> Local {
        Local {
            ty,
            start: 0,
            end,
            weight: 1,
            call_s: 0,
            call_e: 0,
            last_mod,
            loopid: 0,
            depth: 0,
            flags,
            starts: Starts::UNASKED,
            gap: [0],
        }
    }
    /// `let held = n; while n > 0 { n -= 1 } to = from; f(&from) + held`, more or less.
    fn sound() -> Body {
        let mut b = Body::default();
        b.clear();
        let (n, held) = (mk(LOC, N), mk(LOC, HELD));
        let (from, to) = (mk(ADDR, FROM), mk(ADDR, TO));
        let tmp = |i: usize| mk(TMP, i as u32);
        b.locals = vec![
            local(t::USIZE, 8, 0, 7),
            local(t::USIZE, 13, 0, 1),
            local(PAIR_TY, TO_THE_END, MEM, 0),
            local(PAIR_TY, TO_THE_END, MEM, 0),
        ];
        b.labels.extend([Lab { refs: 1, alias: 0 }; 2]);
        b.loops.push(LoopRange { start: 2, end: 8, calls: 0 });
        b.extra = vec![to, 0, from, 0, 1, NOREF, from];
        let new = Inst::new;
        b.insts = vec![
            new(op::SET, t::USIZE, HELD, n),
            new(op::NOP, t::UNIT, 0, 0),
            new(op::LABEL, t::UNIT, HEAD, 0),
            Inst { uses: 1, ..new(op::GT, t::USIZE, n, mk(IMM, 0)) }.for_branch(),
            new(op::BRF, t::UNIT, tmp(TEST), OUT),
            Inst { uses: 1, ..new(op::SUB, t::USIZE, n, mk(IMM, 1)) },
            new(op::SET, t::USIZE, N, tmp(MINUS)),
            new(op::JMP, t::UNIT, HEAD, 0),
            new(op::LABEL, t::UNIT, OUT, 0),
            new(op::COPY, PAIR_TY, 0, 0),
            new(op::CALL, t::USIZE, 0, 4),
            Inst { uses: 1, ..new(op::RET2, t::UNIT, 0, 0) },
            Inst { uses: 1, ..new(op::WADD, t::USIZE, tmp(SECOND), held) },
            new(op::RET, t::USIZE, tmp(12), NOREF),
        ];
        b.at = vec![At { i: MINUS as u32, tok: 1, kind: 0 }, At { i: CALL_ as u32, tok: 1, kind: 0 }];
        b.nodes = vec![Node { ty: t::USIZE, p: from, off: 0, x: 0, b: NONE, up: NONE }];
        b.due = vec![(MINUS as u32, NONE), (CALL_ as u32, 0)];
        b
    }
    fn broken(b: &Body, step: Step) -> Vec<Rule> {
        faults(&Plain, &b.ir(), step, true).into_iter().map(|f| f.0).collect()
    }
    /// Breaks `rule`, and as few others as can be.
    fn break_(rule: Rule, b: &mut Body) {
        let tmp = |i: usize| mk(TMP, i as u32);
        match rule {
            Rule::Numbers => b.insts[BRANCH].b = 9,
            Rule::Kinds => b.insts[START] = Inst::new(op::YIELD, t::UNIT, OUT, 0),
            // It is in the list, where nobody has said what it is.
            Rule::Types => (b.insts[START].ty, b.ltres) = (Ty::local(0), vec![Ty::local(0)]),
            Rule::Order => b.insts[MINUS].a = tmp(CALL_),
            Rule::Values => b.insts[MINUS].a = tmp(START),
            Rule::EveryWay => b.insts[12].b = tmp(MINUS),
            Rule::Reached => b.insts[RET_] = Inst::NOP,
            Rule::Labels => b.labels[OUT as usize].refs = 2,
            Rule::Forward => b.loops.truncate(1),
            // From before it to its middle.
            Rule::Loops => b.loops.push(LoopRange { start: 0, end: 4, calls: 0 }),
            Rule::Crossing => {
                b.insts[START] = Inst { uses: 1, ..Inst::new(op::WADD, t::USIZE, mk(LOC, N), mk(IMM, 1)) };
                b.insts[MINUS].a = tmp(START);
            }
            Rule::Ranges => b.locals[HELD as usize].end = 5,
            Rule::Memory => b.insts[MINUS].a = mk(LOC, FROM),
            Rule::Uses => b.insts[MINUS].uses = 3,
            Rule::LastChange => b.locals[N as usize].last_mod = 2,
            Rule::Second => b.insts.swap(CALL_, COPY_),
            Rule::Tests => b.insts[BRANCH] = Inst::new(op::BRF, t::UNIT, mk(LOC, N), OUT),
            Rule::Choices => b.insts[0].x = OnlyIf::True.into(),
            Rule::Room => b.extra[1] = 8,
            Rule::Overlaps => (b.extra[2], b.extra[1], b.insts[COPY_].ty) = (b.extra[0], 4, t::USIZE),
            Rule::Results => b.extra[5] = b.extra[6],
            Rule::Floats => b.locals[N as usize].ty = t::F64,
            Rule::Places => b.at.reverse(),
            Rule::Due => b.nodes[0].up = 0,
        }
    }
    #[test]
    fn a_sound_body_breaks_none() {
        assert_eq!(faults(&Plain, &sound().ir(), Step::Finished, true), []);
        assert_eq!(BACK, 7);
    }
    #[test]
    fn each_rule_is_checked() {
        let missed = Rule::ALL.iter().filter_map(|&rule| {
            let mut b = sound();
            break_(rule, &mut b);
            let found = broken(&b, Step::Finished);
            (!found.contains(&rule)).then_some((rule, found))
        });
        assert_eq!(missed.collect::<Vec<_>>(), [], "rules that are broken, and what was found instead");
    }
    #[test]
    fn a_kind_that_is_early_is_none_before_its_step() {
        let mut b = sound();
        b.paths.push(Path { par: NONE, fld: 0, ty: t::USIZE });
        b.insts[START] = Inst::new(op::INITP, t::UNIT, 0, 0);
        assert_eq!(broken(&b, Step::Read), []);
        assert_eq!(broken(&b, Step::Drops), [Rule::Kinds]);
    }
    #[test]
    fn the_step_is_named() {
        assert_eq!(Step::Drops.to_string(), "after deciding its drops");
        assert_eq!(Step::Walk("merge").to_string(), "after `merge` of the optimiser");
    }
}

//! What a value can be at most and at least, from how it is made and from what was asked on the way to a block. By that some questions
//! have only one answer, above all whether an index is within its bounds. All numbers are taken without their sign here.
use crate::{entity::Table, func::*, graph::Graph, values::simplify};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Range {
    least: u64,
    most: u64,
}
impl Range {
    fn all(t: Type) -> Range {
        Range { least: 0, most: t.mask() }
    }
    fn one(n: u64) -> Range {
        Range { least: n, most: n }
    }
    /// What is in both; if there is nothing, nobody comes here, and any answer is right.
    fn and(self, o: Range) -> Range {
        let r = Range { least: self.least.max(o.least), most: self.most.min(o.most) };
        if r.least > r.most {
            self
        } else {
            r
        }
    }
    fn or(self, o: Range) -> Range {
        Range { least: self.least.min(o.least), most: self.most.max(o.most) }
    }
}
/// How far a value is followed to what it is made of, and through how many questions.
const DEEP: u32 = 6;
const QUESTIONS: usize = 64;

pub struct Ranges<'a> {
    f: &'a Func,
    graph: Graph,
    /// What is known in a block beside what is known in the one above it: a question, and its answer.
    answers: Table<Block, Option<(Value, bool)>>,
    /// Of parameters of loops, once they are looked at. Until then, or while it is done, they may be anything.
    parameters: HashMap<Value, Range>,
}

/// The same body with one way less wherever only one is taken.
pub fn decide(old: &Func) -> Func {
    let r = Ranges::of(old);
    let mut new = old.clone();
    let mut changed = false;
    for &b in &r.graph.order {
        if let End::Branch(c, yes, no) = &old.blocks[b].end {
            if let Some(is) = r.answer(*c, b, DEEP) {
                new.blocks[b].end = End::Jump(if is { yes } else { no }.clone());
                changed = true;
            }
        }
    }
    if changed {
        simplify(&new)
    } else {
        new
    }
}
impl<'a> Ranges<'a> {
    pub fn of(f: &'a Func) -> Self {
        let graph = Graph::of(f);
        let mut answers = Table::filled(f.blocks.len(), None);
        for &b in &graph.order {
            if let [from] = graph.before[b][..] {
                if let End::Branch(c, yes, no) = &f.blocks[from].end {
                    if yes.to != no.to {
                        answers[b] = Some((*c, yes.to == b));
                    }
                }
            }
        }
        let mut r = Ranges { f, graph, answers, parameters: HashMap::new() };
        r.loops();
        r
    }
    /// Is `c` surely so, or surely not, on the way from `from` to `to`?
    pub fn answer_on(&self, c: Value, from: Block, to: Block) -> Option<bool> {
        if let Some(n) = self.f.constant(c) {
            return Some(n != 0);
        }
        let last = self.asked_on(from, to).and_then(|(asked, is)| self.follows(asked, is, c));
        last.or_else(|| self.answer(c, from, DEEP))
    }
    /// Looks at the parameters of all loops, those of outer ones first.
    fn loops(&mut self) {
        for b in self.graph.order.clone() {
            let backs: Vec<Block> = self.graph.before[b]
                .iter()
                .copied()
                .filter(|x| self.graph.dominates(b, *x))
                .collect();
            if backs.is_empty() {
                continue;
            }
            for (n, &p) in self.f.blocks[b].parameters.iter().enumerate() {
                if self.f.type_of(p).is_general() {
                    if let Some(r) = self.parameter(b, n, p, &backs) {
                        self.parameters.insert(p, r);
                    }
                }
            }
        }
    }
    fn passed(&self, from: Block, to: Block, n: usize) -> Vec<Value> {
        self.f.blocks[from]
            .end
            .edges()
            .filter(|e| e.to == to)
            .map(|e| e.arguments[n])
            .collect()
    }
    /// The question at the end of `from`, and its answer on the way to `to`.
    fn asked_on(&self, from: Block, to: Block) -> Option<(Value, bool)> {
        match &self.f.blocks[from].end {
            End::Branch(c, yes, no) if yes.to != no.to => Some((*c, yes.to == to)),
            _ => None,
        }
    }
    /// A variable that starts somewhere and has something constant added in each round.
    fn parameter(&mut self, b: Block, n: usize, p: Value, backs: &[Block]) -> Option<Range> {
        let mut start: Option<Range> = None;
        for &from in self.graph.before[b].iter().filter(|x| !backs.contains(x)) {
            for v in self.passed(from, b, n) {
                let r = self.range(v, from, DEEP);
                start = Some(start.map_or(r, |s| s.or(r)));
            }
        }
        let start = start?;
        let mask = self.f.type_of(p).mask();
        let mut all = start;
        for &from in backs {
            for v in self.passed(from, b, n) {
                if v == p {
                    continue;
                }
                let Def::Pure(Pure::Binary(Binary::Add, x, by)) = self.f.values[v].def else {
                    return None;
                };
                let by = self.f.constant(by).filter(|_| x == p)?;
                // What is asked of the next one on the way back, if it never gets larger than there is room for.
                if let (Some((c, is)), true) = (self.asked_on(from, b), by <= mask >> 1) {
                    let next = self.learned(Range::all(self.f.type_of(p)), v, c, is, from, DEEP);
                    let most = all.most.max(next.most);
                    if most.checked_add(by).is_some_and(|n| n <= mask) {
                        all.most = most;
                        continue;
                    }
                }
                // Where it goes on, it is at most this; if there is still room for what is added, it never starts again at 0.
                let here = self.range(p, from, DEEP);
                if by <= mask >> 1 {
                    let next = here.most.checked_add(by).filter(|n| *n <= mask)?;
                    all.most = all.most.max(next);
                } else {
                    let less = (mask - by) + 1;
                    let next = here.least.checked_sub(less)?;
                    all.least = all.least.min(next);
                }
            }
        }
        Some(all)
    }
    /// What `v` can be in block `b`.
    fn range(&self, v: Value, b: Block, deep: u32) -> Range {
        let mut r = self.made(v, b, deep);
        if deep == 0 || self.f.constant(v).is_some() {
            return r;
        }
        let mut at = Some(b);
        let mut left = QUESTIONS;
        while let Some(x) = at.filter(|_| left > 0) {
            if let Some((c, is)) = self.answers[x] {
                left -= 1;
                r = self.learned(r, v, c, is, x, deep);
            }
            at = self.graph.above(x);
        }
        r
    }
    /// `r`, the range of `v`, once more is known: that `c` is so, or not so.
    fn learned(&self, r: Range, v: Value, c: Value, is: bool, b: Block, deep: u32) -> Range {
        use Compare::*;
        let Def::Pure(Pure::Compare(o, x, y)) = self.f.values[c].def else {
            return r;
        };
        if x != v && y != v || x == y {
            return r;
        }
        let other = self.range(if x == v { y } else { x }, b, deep.saturating_sub(3));
        // As `v < other`, `v <= other`, and the other way round.
        let (less, less_equal) = ((LessUnsigned, x == v), (LessEqualUnsigned, x == v));
        let below = |n: u64| Range { least: 0, most: n.saturating_sub(1) };
        let from = |n: u64| Range { least: n, most: u64::MAX };
        let what = match ((o, x == v), is) {
            (a, true) if a == less && a.1 => below(other.most),
            (a, false) if a == less && a.1 => from(other.least),
            (a, true) if a == less_equal && a.1 => Range { least: 0, most: other.most },
            (a, false) if a == less_equal && a.1 => from(other.least.saturating_add(1)),
            ((LessUnsigned, false), true) => from(other.least.saturating_add(1)),
            ((LessUnsigned, false), false) => Range { least: 0, most: other.most },
            ((LessEqualUnsigned, false), true) => from(other.least),
            ((LessEqualUnsigned, false), false) => below(other.most),
            ((Equal, _), true) | ((NotEqual, _), false) => other,
            ((NotEqual, _), true) | ((Equal, _), false) if other.least == other.most => {
                let n = other.least;
                match r {
                    _ if n == r.least && r.least < r.most => from(n + 1),
                    _ if n == r.most && r.least < r.most => below(n),
                    _ => return r,
                }
            }
            _ => return r,
        };
        r.and(what)
    }
    /// What follows from how it is made.
    fn made(&self, v: Value, b: Block, deep: u32) -> Range {
        let t = self.f.type_of(v);
        let all = Range::all(t);
        let p = match self.f.values[v].def {
            Def::Pure(p) => p,
            Def::Parameter(_) => return self.parameters.get(&v).copied().unwrap_or(all),
            Def::Result(_) => return all,
        };
        if let Pure::Const(_, n) = p {
            return Range::one(n);
        }
        if deep == 0 || !t.is_general() {
            return all;
        }
        let of = |x: Value| self.range(x, b, deep - 1);
        match p {
            Pure::Compare(..) => Range { least: 0, most: 1 },
            Pure::Select(_, x, y) => of(x).or(of(y)),
            Pure::Convert(Convert::ZeroExtend, _, x) => of(x),
            Pure::Convert(Convert::Truncate, _, x) => {
                let r = of(x);
                if r.most <= t.mask() {
                    r
                } else {
                    all
                }
            }
            Pure::Unary(Unary::LeadingZeros | Unary::TrailingZeros | Unary::CountOnes, _) => {
                Range { least: 0, most: t.bits() as u64 }
            }
            Pure::Binary(o, x, y) => match (o, self.f.constant(y)) {
                (Binary::Add, Some(n)) if n > t.mask() >> 1 => {
                    let (r, less) = (of(x), t.mask() - n + 1);
                    match r.least.checked_sub(less) {
                        Some(least) => Range { least, most: r.most - less },
                        None => all,
                    }
                }
                (Binary::Add, _) => {
                    let (x, y) = (of(x), of(y));
                    match x.most.checked_add(y.most) {
                        Some(most) if most <= t.mask() => Range { least: x.least + y.least, most },
                        _ => all,
                    }
                }
                (Binary::Sub, _) => {
                    let (x, y) = (of(x), of(y));
                    match x.least.checked_sub(y.most) {
                        Some(least) => Range { least, most: x.most - y.least },
                        None => all,
                    }
                }
                (Binary::Mul, _) => {
                    let (x, y) = (of(x), of(y));
                    match x.most.checked_mul(y.most) {
                        Some(most) if most <= t.mask() => Range { least: x.least * y.least, most },
                        _ => all,
                    }
                }
                (Binary::And, _) => Range { least: 0, most: of(x).most.min(of(y).most) },
                (Binary::ShrUnsigned, Some(n)) => {
                    let (r, n) = (of(x), n % t.bits() as u64);
                    Range { least: r.least >> n, most: r.most >> n }
                }
                (Binary::Shl, Some(n)) => {
                    let (r, n) = (of(x), n % t.bits() as u64);
                    if r.most <= t.mask() >> n {
                        Range { least: r.least << n, most: r.most << n }
                    } else {
                        all
                    }
                }
                _ => all,
            },
            _ => all,
        }
    }
    /// Is `c`, a truth, surely so in block `b`, or surely not?
    fn answer(&self, c: Value, b: Block, deep: u32) -> Option<bool> {
        use Compare::*;
        let mut at = Some(b);
        let mut left = QUESTIONS;
        while let Some(x) = at.filter(|_| left > 0) {
            if let Some((asked, is)) = self.answers[x] {
                left -= 1;
                if let Some(is) = self.follows(asked, is, c) {
                    return Some(is);
                }
            }
            at = self.graph.above(x);
        }
        let Def::Pure(Pure::Compare(o, x, y)) = self.f.values[c].def else {
            return None;
        };
        let bits = self.f.type_of(x).mask();
        if o.is_float() {
            return None;
        }
        let (x, y) = (self.range(x, b, deep), self.range(y, b, deep));
        // Neither looks as if it were below 0: then the sign does not matter.
        let is_small = x.most <= bits >> 1 && y.most <= bits >> 1;
        match o {
            LessUnsigned | LessSigned if o == LessUnsigned || is_small => {
                (x.most < y.least).then_some(true).or((x.least >= y.most).then_some(false))
            }
            LessEqualUnsigned | LessEqualSigned if o == LessEqualUnsigned || is_small => {
                (x.most <= y.least).then_some(true).or((x.least > y.most).then_some(false))
            }
            Equal | NotEqual => {
                let apart = x.most < y.least || y.most < x.least;
                let same = x.least == x.most && x == y;
                (apart || same).then_some(same == (o == Equal))
            }
            _ => None,
        }
    }
    /// What `c` is if `asked` is so, or not so.
    fn follows(&self, asked: Value, is: bool, c: Value) -> Option<bool> {
        use Compare::*;
        if asked == c {
            return Some(is);
        }
        let of = |v: Value| match self.f.values[v].def {
            Def::Pure(Pure::Compare(o, x, y)) if !o.is_float() => Some((o, x, y)),
            _ => None,
        };
        let ((a, ax, ay), (o, x, y)) = (of(asked)?, of(c)?);
        // As something that is so.
        let (a, ax, ay) = if is {
            (a, ax, ay)
        } else {
            match a {
                Equal => (NotEqual, ax, ay),
                NotEqual => (Equal, ax, ay),
                LessUnsigned => (LessEqualUnsigned, ay, ax),
                LessEqualUnsigned => (LessUnsigned, ay, ax),
                LessSigned => (LessEqualSigned, ay, ax),
                _ => (LessSigned, ay, ax),
            }
        };
        let (same, turned) = ((ax, ay) == (x, y), (ax, ay) == (y, x));
        if !same && !turned {
            return None;
        }
        match (a, o) {
            (Equal, Equal | LessEqualUnsigned | LessEqualSigned) => Some(true),
            (Equal, _) => Some(false),
            (NotEqual, Equal) => Some(false),
            (NotEqual, NotEqual) => Some(true),
            (LessUnsigned | LessSigned, Equal) => Some(false),
            (LessUnsigned | LessSigned, NotEqual) => Some(true),
            (LessUnsigned, LessUnsigned | LessEqualUnsigned) | (LessSigned, LessSigned | LessEqualSigned) => Some(same),
            (LessEqualUnsigned, LessEqualUnsigned) | (LessEqualSigned, LessEqualSigned) if same => Some(true),
            (LessEqualUnsigned, LessUnsigned) | (LessEqualSigned, LessSigned) if turned => Some(false),
            _ => None,
        }
    }
}

//! What holds of a body between any two stages.
use crate::{entity::Table, func::*, graph::Graph};

/// What is wrong with `f`; nothing if it is as it should be.
pub fn verify(f: &Func) -> Vec<String> {
    let mut check = Check { f, graph: Graph::of(f), wrong: vec![], own: None };
    check.all();
    check.wrong
}
struct Check<'a> {
    f: &'a Func,
    graph: Graph,
    wrong: Vec<String>,
    /// How many of the steps of the block that is looked at are done, by what they make.
    own: Option<(Block, Table<Value, bool>)>,
}
impl Check<'_> {
    fn say(&mut self, b: Block, text: String) {
        self.wrong.push(format!("{b:?}: {text}"));
    }
    fn all(&mut self) {
        let f = self.f;
        for (v, d) in f.values.iter() {
            let Def::Pure(p) = d.def else { continue };
            // Values that only compute are made of older ones: so there are no circles.
            if p.operands().any(|o| o >= v) {
                self.wrong.push(format!("{v:?} is made of a later value"));
            }
            if f.result_of(&p) != d.ty || !self.fits(&p) {
                self.wrong.push(format!("{v:?}: types do not fit in {p:?}"));
            }
        }
        for b in self.graph.order.clone() {
            self.block(b);
        }
        if !self.graph.before[f.entry()].is_empty() {
            self.wrong.push("somebody jumps to the entry".into());
        }
    }
    fn fits(&self, p: &Pure) -> bool {
        let t = |v: Value| self.f.type_of(v);
        match *p {
            Pure::Const(t, bits) => bits & !t.mask() == 0,
            Pure::Unary(o, a) => {
                use Unary::*;
                t(a).is_float() == !matches!(o, LeadingZeros | TrailingZeros | CountOnes | SwapBytes)
            }
            Pure::Binary(o, a, b) => t(a) == t(b) && t(a).is_float() == o.is_float(),
            Pure::Compare(o, a, b) => t(a) == t(b) && t(a).is_float() == o.is_float(),
            Pure::Select(c, a, b) => t(c) == Type::BOOL && t(a) == t(b),
            Pure::SlotAddress(..) | Pure::SymbolAddress(..) | Pure::ThreadAddress(_) => true,
            Pure::Vector(o, [_, b, c]) => {
                let has_place = (o.digit.is_some() as u8 + o.reversed as u8 + o.keeps as u8) < 2;
                b.is_some() && has_place && (c.is_none() || o.keeps || o.number.is_none())
            }
            Pure::Convert(o, to, a) => {
                let from = t(a);
                match o {
                    Convert::Truncate => !from.is_float() && !to.is_float() && to.bits() < from.bits(),
                    Convert::ZeroExtend | Convert::SignExtend => {
                        !from.is_float() && !to.is_float() && to.bits() > from.bits()
                    }
                    Convert::Bits => from.bits() == to.bits() && from.is_float() != to.is_float(),
                    Convert::SignedToFloat | Convert::UnsignedToFloat => !from.is_float() && to.is_float(),
                    Convert::FloatToSigned | Convert::FloatToUnsigned => from.is_float() && !to.is_float(),
                    Convert::Low => from.is_vector() && to.bytes() < from.bytes() && (to.is_float() || to.is_vector()),
                    Convert::Widen => to.is_vector() && from.bytes() < to.bytes() && !from.is_general(),
                    Convert::FloatToFloat => from.is_float() && to.is_float() && from != to,
                }
            }
        }
    }
    fn block(&mut self, b: Block) {
        let f = self.f;
        self.own = Some((b, Table::filled(f.values.len(), false)));
        for (n, step) in f.blocks[b].steps.iter().enumerate() {
            for v in step.effect.operands() {
                self.is_there(b, v, &format!("step {n}"));
            }
            let address = |v: Value| f.type_of(v) == Type::PTR;
            let good = match &step.effect {
                Effect::Load(_, p) | Effect::Store(p, _) => address(p.base),
                Effect::Hide(v) => address(*v),
                Effect::Atomic(t, p, o) => {
                    let same = |v: &Value| f.type_of(*v) == *t;
                    let fits = match o {
                        Atomic::Load => true,
                        Atomic::Store(v) | Atomic::Swap(v) | Atomic::Add(v) => same(v),
                        Atomic::Exchange(a, b) => same(a) && same(b),
                    };
                    fits && !t.is_float() && address(p.base)
                }
                Effect::Copy { to, from, .. } => address(to.base) && address(from.base),
                Effect::Divide(_, x, y) => f.type_of(*x) == f.type_of(*y) && !f.type_of(*x).is_float(),
                Effect::Call { callee: Callee::Address(v), .. } => address(*v),
                Effect::Call { callee: Callee::Symbol(_), .. } => true,
            };
            if !good {
                self.say(b, format!("step {n}: types do not fit"));
            }
            for &r in &step.results {
                if f.values[r].def != Def::Result(b) {
                    self.say(b, format!("{r:?} says that it is made elsewhere"));
                }
                if let Some((_, own)) = &mut self.own {
                    own[r] = true;
                }
            }
        }
        for v in f.blocks[b].end.operands() {
            self.is_there(b, v, "the end");
        }
        if let End::Branch(v, ..) = f.blocks[b].end {
            if f.type_of(v) != Type::BOOL {
                self.say(b, format!("a branch on {v:?}, which is no truth"));
            }
        }
        for e in f.blocks[b].end.edges() {
            let types = |l: &[Value]| l.iter().map(|v| f.type_of(*v)).collect::<Vec<_>>();
            if types(&e.arguments) != types(&f.blocks[e.to].parameters) {
                self.say(b, format!("{:?} takes something else than what is passed", e.to));
            }
        }
    }
    /// Is `v`, with all that it is made of, there on every way to this place in `b`?
    fn is_there(&mut self, b: Block, v: Value, by: &str) {
        let mut todo = vec![v];
        while let Some(v) = todo.pop() {
            let there = match self.f.values[v].def {
                Def::Pure(p) => {
                    todo.extend(p.operands());
                    true
                }
                Def::Parameter(from) => self.graph.dominates(from, b) && self.f.blocks[from].parameters.contains(&v),
                Def::Result(from) if from == b => self.own.as_ref().is_some_and(|(_, own)| own[v]),
                Def::Result(from) => self.graph.dominates(from, b),
            };
            if !there {
                self.say(b, format!("{by} reads {v:?}, which may not be there yet"));
            }
        }
    }
}

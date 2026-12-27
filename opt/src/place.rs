//! Where each value that only computes is computed: in the block that all who read it lie below, or further out if that is in fewer
//! loops. So what does not change in a loop is made before it, and what only one way needs is made on that way.
use crate::{entity::Table, func::*, graph::Graph};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Compute(Value),
    /// By its number in the block.
    Step(usize),
}
#[derive(Debug)]
pub struct Placed {
    pub graph: Graph,
    /// In how many loops each block is.
    pub depth: Table<Block, u32>,
    /// What each block does, in order; its end comes behind that.
    pub items: Table<Block, Vec<Item>>,
    /// How many places read a value, for those that somebody reads.
    pub uses: Table<Value, u32>,
}
/// Constants and addresses are made anew by whoever reads them, or are part of an instruction.
pub fn is_free(p: &Pure) -> bool {
    match p {
        // A float other than 0 comes by way of a general register.
        Pure::Const(t, bits) => !t.is_float() || *bits == 0,
        _ => matches!(p, Pure::SlotAddress(..) | Pure::SymbolAddress(..)),
    }
}

pub fn place(f: &Func) -> Placed {
    let graph = Graph::of(f);
    let depth = graph.depths();
    let mut p = Placer {
        f,
        below: Table::filled(f.values.len(), None),
        uses: Table::filled(f.values.len(), 0),
        graph,
        depth,
    };
    for b in p.graph.order.clone() {
        for s in &f.blocks[b].steps {
            s.effect.operands().into_iter().for_each(|v| p.read(v, b));
        }
        f.blocks[b].end.operands().into_iter().for_each(|v| p.read(v, b));
    }
    // Whoever reads a value was made after it, so it has its place already.
    let mut home = Table::filled(f.values.len(), None);
    for v in f.values.keys().rev() {
        let (Some(below), Def::Pure(pure)) = (p.below[v], f.values[v].def) else {
            continue;
        };
        let at = if is_free(&pure) {
            below
        } else {
            p.outwards(below, &pure)
        };
        home[v] = Some(at);
        pure.operands().for_each(|o| p.read(o, at));
    }
    let mut items = Table::filled(f.blocks.len(), vec![]);
    for &b in &p.graph.order {
        items[b] = Order {
            f,
            graph: &p.graph,
            home: &home,
            b,
            done: Table::filled(f.values.len(), false),
            items: vec![],
        }
        .all();
    }
    Placed { graph: p.graph, depth: p.depth, items, uses: p.uses }
}
struct Placer<'a> {
    f: &'a Func,
    graph: Graph,
    depth: Table<Block, u32>,
    /// The last block that all who read a value lie below, as far as they are known.
    below: Table<Value, Option<Block>>,
    uses: Table<Value, u32>,
}
impl Placer<'_> {
    fn read(&mut self, v: Value, by: Block) {
        self.uses[v] += 1;
        self.below[v] = Some(match self.below[v] {
            Some(b) => self.graph.meet(b, by),
            None => by,
        });
    }
    /// The block of what `v` needs that lies deepest: before that it cannot be computed.
    fn earliest(&self, p: &Pure) -> Block {
        let mut found = self.f.entry();
        let mut todo: Vec<Value> = p.operands().collect();
        while let Some(v) = todo.pop() {
            match self.f.values[v].def {
                Def::Pure(p) => todo.extend(p.operands()),
                Def::Parameter(b) | Def::Result(b) if self.graph.dominates(found, b) => found = b,
                Def::Parameter(_) | Def::Result(_) => {}
            }
        }
        found
    }
    /// From `below` up as far as it may be, the last of the blocks in the fewest loops.
    fn outwards(&self, below: Block, p: &Pure) -> Block {
        let first = self.earliest(p);
        let (mut best, mut b) = (below, below);
        while b != first {
            let Some(up) = self.graph.above(b) else { break };
            b = up;
            if self.depth[b] < self.depth[best] {
                best = b;
            }
        }
        best
    }
}
/// Puts one block in order: each value before the first who reads it there, and what others read at the end.
struct Order<'a> {
    f: &'a Func,
    graph: &'a Graph,
    home: &'a Table<Value, Option<Block>>,
    b: Block,
    done: Table<Value, bool>,
    items: Vec<Item>,
}
impl Order<'_> {
    fn all(mut self) -> Vec<Item> {
        for (n, s) in self.f.blocks[self.b].steps.iter().enumerate() {
            s.effect.operands().into_iter().for_each(|v| self.compute(v));
            self.items.push(Item::Step(n));
        }
        // What others read comes before what the end reads: a comparison should be the last before its branch.
        let next = self.next_round();
        for (v, home) in self.home.iter() {
            if *home == Some(self.b) && !self.is_for_the_end(v) && !next.contains(&v) {
                self.compute(v);
            }
        }
        // What a variable of a loop is in the next round comes last: by then nobody reads the old one, and both can be in one
        // register.
        for v in next {
            if self.home[v] == Some(self.b) {
                self.compute(v);
            }
        }
        self.f.blocks[self.b].end.operands().into_iter().for_each(|v| self.compute(v));
        self.items
    }
    /// What is passed on the way back to where a loop begins.
    fn next_round(&self) -> Vec<Value> {
        let edges = self.f.blocks[self.b].end.edges().filter(|e| self.graph.dominates(e.to, self.b));
        edges.flat_map(|e| e.arguments.iter().copied()).collect()
    }
    fn is_for_the_end(&self, v: Value) -> bool {
        matches!(self.f.blocks[self.b].end, End::Branch(c, ..) if c == v)
    }
    fn compute(&mut self, v: Value) {
        let Def::Pure(p) = self.f.values[v].def else { return };
        if is_free(&p) || self.home[v] != Some(self.b) || std::mem::replace(&mut self.done[v], true) {
            return;
        }
        p.operands().for_each(|o| self.compute(o));
        self.items.push(Item::Compute(v));
    }
}

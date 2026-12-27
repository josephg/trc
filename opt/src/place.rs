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

/// Before which block each value cannot be computed: that of what it needs that lies deepest.
pub fn first_blocks(f: &Func, g: &Graph) -> Table<Value, Block> {
    let mut first = Table::default();
    // What a value is made of is older.
    for (_, v) in f.values.iter() {
        let b = match v.def {
            Def::Pure(p) => p.operands().fold(f.entry(), |b, o| deeper(g, b, first[o])),
            Def::Parameter(b) | Def::Result(b) => b,
        };
        let _: Value = first.push(b);
    }
    first
}
pub fn place(f: &Func) -> Placed {
    let graph = Graph::of(f);
    let depth = graph.depths();
    let mut p = Placer {
        f,
        below: Table::filled(f.values.len(), None),
        uses: Table::filled(f.values.len(), 0),
        first: first_blocks(f, &graph),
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
    let mut at_home: Table<Block, Vec<Value>> = Table::filled(f.blocks.len(), vec![]);
    for (v, b) in home.iter() {
        if let Some(b) = b {
            at_home[*b].push(v);
        }
    }
    let mut done = Table::filled(f.values.len(), false);
    for &b in &p.graph.order {
        let o = Order {
            f,
            graph: &p.graph,
            home: &home,
            own: &at_home[b],
            b,
            done: &mut done,
            items: vec![],
        };
        items[b] = o.all();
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
    /// Before which block each value cannot be computed: that of what it needs that lies deepest.
    first: Table<Value, Block>,
}
/// Of two blocks on one way down the one that lies deeper.
fn deeper(g: &Graph, a: Block, b: Block) -> Block {
    if g.dominates(a, b) {
        b
    } else {
        a
    }
}
impl Placer<'_> {
    fn read(&mut self, v: Value, by: Block) {
        self.uses[v] += 1;
        self.below[v] = Some(match self.below[v] {
            Some(b) => self.graph.meet(b, by),
            None => by,
        });
    }
    /// From `below` up as far as it may be, the last of the blocks in the fewest loops.
    fn outwards(&self, below: Block, p: &Pure) -> Block {
        let first = p.operands().fold(self.f.entry(), |b, o| deeper(&self.graph, b, self.first[o]));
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
    /// The values whose home it is.
    own: &'a [Value],
    done: &'a mut Table<Value, bool>,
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
        for &v in self.own {
            if !self.is_for_the_end(v) && !next.contains(&v) {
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

//! Makes a body for somebody who has variables that change. Each reads as the value that it was given last on the way here; where
//! ways meet that have different ones, the block gets a parameter. It gets one, too, where all ways bring the same:
//! `values::simplify` takes these away, so nothing has to be known about the graph while blocks are still being filled.
use crate::{
    entity::{keys, Table},
    func::*,
    graph::Graph,
    values,
};
use std::collections::HashMap;

keys! {
    Variable "x";
}
#[derive(Default)]
pub struct Builder {
    pub f: Func,
    types: Table<Variable, Type>,
    /// What a variable is at the end of a block, as far as it is filled.
    last: HashMap<(Block, Variable), Value>,
    /// The variables for which blocks have parameters, behind their own ones.
    asked: Vec<(Block, Variable)>,
}
impl Builder {
    pub fn variable(&mut self, ty: Type) -> Variable {
        self.types.push(ty)
    }
    pub fn write(&mut self, block: Block, x: Variable, v: Value) {
        assert_eq!(self.types[x], self.f.type_of(v), "{x:?} has another type");
        self.last.insert((block, x), v);
    }
    /// What `x` is in `block`, behind all that was added to it until now. One that nobody has set is 0.
    pub fn read(&mut self, block: Block, x: Variable) -> Value {
        if let Some(&v) = self.last.get(&(block, x)) {
            return v;
        }
        let v = if block == self.f.entry() {
            self.f.number(self.types[x], 0)
        } else {
            self.asked.push((block, x));
            self.f.parameter(block, self.types[x])
        };
        self.last.insert((block, x), v);
        v
    }
    /// `p`, or something simpler that is the same.
    pub fn pure(&mut self, p: Pure) -> Value {
        values::make(&mut self.f, p)
    }
    /// The body, when all blocks have their ends.
    pub fn finish(mut self) -> Func {
        let graph = Graph::of(&self.f);
        let mut done = 0;
        // To ask what a block before has may give that one a parameter, which has to be passed as well.
        while let Some(&(block, x)) = self.asked.get(done) {
            done += 1;
            let mut before = graph.before[block].clone();
            before.dedup();
            before.sort();
            before.dedup();
            for from in before {
                let v = self.read(from, x);
                for e in self.f.blocks[from].end.edges_mut().filter(|e| e.to == block) {
                    e.arguments.push(v);
                }
            }
        }
        // Blocks that nobody reaches pass nothing on, and go.
        for b in self.f.blocks.keys() {
            if !graph.is_reached(b) {
                self.f.blocks[b] = BlockData { parameters: vec![], steps: vec![], end: End::Unreachable };
            }
        }
        self.f
    }
}

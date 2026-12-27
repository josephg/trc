//! Writes a body anew with some of its blocks there several times. What such a block makes is another value in each copy; whoever
//! reads it later, inside or outside, gets the one that is right on the way there.
use crate::map::HashMap;
use crate::{
    build::{Builder, Variable},
    entity::Table,
    func::*,
    graph::Graph,
    values::make,
};

pub struct Copier<'a> {
    old: &'a Func,
    graph: &'a Graph,
    b: Builder,
    /// Values made in blocks that are copied.
    variables: HashMap<Value, Variable>,
    is_copied: Table<Block, bool>,
    /// The new block of each that is there once.
    once: HashMap<Block, Block>,
    /// Values that do not depend on any variable.
    fixed: HashMap<Value, Value>,
}
impl<'a> Copier<'a> {
    pub fn new(old: &'a Func, graph: &'a Graph, is_copied: Table<Block, bool>) -> Self {
        let mut b = Builder::default();
        b.f.slots = old.slots.clone();
        (b.f.has_room, b.f.own, b.f.promises) = (old.has_room, old.own, old.promises.clone());
        b.f.data = old.data.clone();
        let mut c = Copier {
            old,
            graph,
            b,
            variables: HashMap::default(),
            is_copied,
            once: HashMap::default(),
            fixed: HashMap::default(),
        };
        for &x in &graph.order {
            let data = &old.blocks[x];
            if c.is_copied[x] {
                let made = data.steps.iter().flat_map(|s| &s.results);
                for &v in data.parameters.iter().chain(made) {
                    let variable = c.b.variable(old.type_of(v));
                    c.variables.insert(v, variable);
                }
            } else {
                let n = c.b.f.block();
                c.once.insert(x, n);
                for &p in &data.parameters {
                    let new = c.b.f.parameter(n, old.type_of(p));
                    c.fixed.insert(p, new);
                }
            }
        }
        c
    }
    pub fn block(&mut self) -> Block {
        self.b.f.block()
    }
    /// All blocks that are there once. `go`: where a way to a copied block leads.
    pub fn rest(&mut self, go: impl Fn(Block, Block) -> Block) {
        for &x in &self.graph.order {
            if !self.is_copied[x] {
                let at = self.once[&x];
                self.write(x, at, &go);
            }
        }
    }
    /// A copy of block `x`, in the empty block `at`. `go`: where a way from it to a copied block leads.
    pub fn write(&mut self, x: Block, at: Block, go: &dyn Fn(Block, Block) -> Block) {
        self.write_decided(x, at, go, None);
    }
    /// The same, if what it asks at its end is known to be so, or not so.
    pub fn write_decided(&mut self, x: Block, at: Block, go: &dyn Fn(Block, Block) -> Block, answer: Option<bool>) {
        let mut names = HashMap::default();
        for s in &self.old.blocks[x].steps {
            let mut e = s.effect.clone();
            for v in e.operands_mut() {
                *v = self.value(*v, at, &mut names);
            }
            for (r, new) in s.results.iter().zip(self.b.f.step(at, e)) {
                match self.variables.get(r) {
                    Some(&variable) => {
                        self.b.write(at, variable, new);
                        names.clear();
                    }
                    None => {
                        self.fixed.insert(*r, new);
                    }
                }
            }
        }
        let mut end = self.old.blocks[x].end.clone();
        if let (End::Branch(_, yes, no), Some(is)) = (&end, answer) {
            end = End::Jump(if is { yes } else { no }.clone());
        }
        match &mut end {
            End::Branch(v, ..) | End::Switch(v, ..) => *v = self.value(*v, at, &mut names),
            End::Return(l) => l.iter_mut().for_each(|v| *v = self.value(*v, at, &mut names)),
            End::Jump(_) | End::Trap(_) | End::Unreachable => {}
        }
        for e in end.edges_mut() {
            let given: Vec<Value> = e.arguments.iter().map(|v| self.value(*v, at, &mut names)).collect();
            if !self.is_copied[e.to] {
                *e = Edge { to: self.once[&e.to], arguments: given };
                continue;
            }
            // What is passed is written on the way, which has a block of its own for that.
            let way = self.b.f.block();
            for (p, v) in self.old.blocks[e.to].parameters.iter().zip(given) {
                self.b.write(way, self.variables[p], v);
            }
            self.b.f.blocks[way].end = End::Jump(Edge { to: go(x, e.to), arguments: vec![] });
            *e = Edge { to: way, arguments: vec![] };
        }
        self.b.f.blocks[at].end = end;
    }
    /// `v` as it is at this place in `at`. `names`: those that are known there.
    fn value(&mut self, v: Value, at: Block, names: &mut HashMap<Value, Value>) -> Value {
        if let Some(&n) = self.fixed.get(&v).or_else(|| names.get(&v)) {
            return n;
        }
        if let Some(&x) = self.variables.get(&v) {
            let n = self.b.read(at, x);
            names.insert(v, n);
            return n;
        }
        let Def::Pure(p) = self.old.values[v].def else {
            panic!("{v:?} is read before it is there")
        };
        let mut is_fixed = true;
        let p = p.map(|o| {
            let n = self.value(o, at, names);
            is_fixed &= self.fixed.contains_key(&o);
            n
        });
        let n = make(&mut self.b.f, p);
        if is_fixed {
            self.fixed.insert(v, n);
        } else {
            names.insert(v, n);
        }
        n
    }
    pub fn finish(self) -> Func {
        self.b.finish()
    }
}

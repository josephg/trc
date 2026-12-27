//! What follows from the blocks alone: who comes from where, which block lies on every way to which, and the loops. Made anew by
//! whoever needs it; it borrows nothing, but whoever changes blocks has to ask again.
use crate::{
    entity::{Key, Table},
    func::{Block, Func},
};

#[derive(Clone, Debug)]
pub struct Graph {
    /// The blocks that are reached, each before those that it lies above, but for the ways back in loops.
    pub order: Vec<Block>,
    pub before: Table<Block, Vec<Block>>,
    above: Table<Block, Option<Block>>,
    /// How far down in the tree of `above`, and where in `order`; `None` for what is not reached.
    place: Table<Block, Option<Place>>,
}
#[derive(Clone, Copy, Debug)]
struct Place {
    depth: u32,
    at: usize,
}
impl Graph {
    pub fn of(f: &Func) -> Graph {
        let n = f.blocks.len();
        let mut seen = Table::filled(n, false);
        // Depth first; a block is done when all behind it are.
        let mut order = vec![];
        let mut open = vec![(f.entry(), 0)];
        seen[f.entry()] = true;
        while let Some((b, next)) = open.pop() {
            match f.blocks[b].end.edges().nth(next) {
                Some(e) => {
                    open.push((b, next + 1));
                    if !std::mem::replace(&mut seen[e.to], true) {
                        open.push((e.to, 0));
                    }
                }
                None => order.push(b),
            }
        }
        order.reverse();
        let mut before = Table::filled(n, vec![]);
        for &b in &order {
            for e in f.blocks[b].end.edges() {
                before[e.to].push(b);
            }
        }
        let mut g = Graph { order, before, above: Table::filled(n, None), place: Table::filled(n, None) };
        g.find_above();
        g
    }
    /// Cooper, Harvey and Kennedy, "A simple, fast dominance algorithm".
    fn find_above(&mut self) {
        for (at, &b) in self.order.iter().enumerate() {
            self.place[b] = Some(Place { depth: 0, at });
        }
        let entry = self.order[0];
        let mut changed = true;
        while std::mem::take(&mut changed) {
            for i in 1..self.order.len() {
                let b = self.order[i];
                let known = self.before[b]
                    .iter()
                    .copied()
                    .filter(|p| *p == entry || self.above[*p].is_some());
                let new = known.reduce(|x, y| self.meet(x, y));
                changed |= new != self.above[b];
                self.above[b] = new;
            }
        }
        for i in 1..self.order.len() {
            let b = self.order[i];
            let depth = self.above[b].and_then(|a| self.place[a]).map_or(0, |p| p.depth + 1);
            if let Some(p) = &mut self.place[b] {
                p.depth = depth;
            }
        }
    }
    fn at(&self, b: Block) -> usize {
        self.place[b].expect("a block that is reached").at
    }
    /// The last block that lies on every way to both.
    pub fn meet(&self, mut x: Block, mut y: Block) -> Block {
        while x != y {
            let later = if self.at(x) > self.at(y) { &mut x } else { &mut y };
            *later = self.above[*later].expect("all lie below the entry");
        }
        x
    }
    pub fn is_reached(&self, b: Block) -> bool {
        self.place[b].is_some()
    }
    /// The last block before `b` that lies on every way to it.
    pub fn above(&self, b: Block) -> Option<Block> {
        self.above[b]
    }
    /// Does `a` lie on every way to `b`, or is it that?
    pub fn dominates(&self, a: Block, b: Block) -> bool {
        let (Some(pa), Some(pb)) = (self.place[a], self.place[b]) else {
            return false;
        };
        let mut x = b;
        for _ in pa.depth..pb.depth {
            x = self.above[x].expect("deeper than another");
        }
        x == a
    }
    /// The loops, outer ones first.
    pub fn loops(&self) -> Vec<Loop> {
        let mut loops: Vec<Loop> = vec![];
        for &head in &self.order {
            let backs: Vec<Block> = self.before[head].iter().copied().filter(|b| self.dominates(head, *b)).collect();
            if backs.is_empty() {
                continue;
            }
            let mut inside = Table::filled(self.above.len(), false);
            inside[head] = true;
            let mut todo = backs;
            while let Some(b) = todo.pop() {
                if !std::mem::replace(&mut inside[b], true) {
                    todo.extend(&self.before[b]);
                }
            }
            loops.push(Loop { head, inside });
        }
        loops
    }
    /// In how many loops each block is.
    pub fn depths(&self) -> Table<Block, u32> {
        let mut depths = Table::filled(self.above.len(), 0);
        for l in self.loops() {
            for b in depths.keys() {
                depths[b] += l.inside[b] as u32;
            }
        }
        depths
    }
}
#[derive(Clone, Debug)]
pub struct Loop {
    /// Whoever comes in comes here.
    pub head: Block,
    pub inside: Table<Block, bool>,
}
impl Loop {
    pub fn len(&self) -> usize {
        self.inside.iter().filter(|x| *x.1).count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
/// For messages: a key by its number.
pub fn number(b: Block) -> usize {
    b.index()
}

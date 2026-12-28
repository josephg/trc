//! Bodies in one pass: a single walk over the tokens reads, resolves, types and writes. See `../../../one-pass/DESIGN.md`
//! for the idea, and `NOTES.md` for where this differs and what the pass needs beyond one walk.

mod asked;
mod check;
mod coerce;
mod drops;
mod emit;
mod exhaust;
mod finish;
mod floor;
mod flow;
mod index;
mod infer;
mod pat;
mod path;
mod sem;
mod solve;
mod tree;
mod walk;

pub use floor::Floor;

use common::code::Checked;
use common::facts::Facts;
use common::lab::Lab;
use common::world::{BodyId, World};

/// Build (a): without a tree. Build (b): with a small tree for each statement, in a buffer that is used again.
pub struct OnePass { pub tree: bool }

pub struct Worker {
    prepared: infer::Prepared,
    kept: check::Kept,
    counts: check::Counts,
}

impl Lab for OnePass {
    type Worker = Worker;

    fn name(&self) -> &'static str { if self.tree { "one-pass-tree" } else { "one-pass" } }

    fn worker(&self, world: &World) -> Worker {
        Worker { prepared: infer::Prepared::new(world), kept: Default::default(), counts: Default::default() }
    }

    fn check(&self, worker: &mut Worker, world: &World, body: BodyId, facts: Option<&mut Facts>) -> Checked {
        let check = check::Check::new(world, &worker.prepared, &mut worker.kept, body, facts, self.tree);
        let (checked, counts) = check.run();
        worker.counts.add(counts);
        checked
    }

    fn notes(&self, worker: &mut Worker) -> Vec<(String, f64)> {
        std::mem::take(&mut worker.counts).list()
    }
}

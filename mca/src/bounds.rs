//! Bounds that hold however well the processor orders the instructions: by its units, and by what depends on what.
//!
//! To show both beside the simulation, and the longest path through one round beside the longest cycle over rounds, is
//! from the papers on OSACA (Laukemann et al., "Automated Instruction Stream Throughput Prediction for Intel and AMD
//! Microarchitectures", PMBS 2018; "Automatic Throughput and Critical Path Analysis of x86 and ARM Assembly Kernels",
//! PMBS 2019; arXiv 2409.08108). That the bound by units is the largest over sets of units of what needs these and no
//! others is from uiCA and Facile (Abel and Reineke, arXiv 2107.14210; Abel, Sharma and Reineke, "Facile", IISWC 2023).
//! This code is our own and was written without a look at theirs.

use crate::model::{Model, ResourceId};
use crate::program::Program;
use crate::registers::Reg;
use crate::sim::pipeline::Way;
use crate::sim::resources::Mask;
use std::collections::HashMap;

/// Which cycles per round are needed at least, and by what.
#[derive(Clone, Debug, Default)]
pub struct Throughput {
    /// Operations taken in.
    pub front_end: f64,
    pub units: f64,
    /// The units that are used most.
    pub busiest: Vec<ResourceId>,
}

impl Throughput {
    pub fn cycles(&self) -> f64 {
        self.front_end.max(self.units)
    }
}

/// What must wait for what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Edge {
    from: usize,
    to: usize,
    cycles: i64,
    /// Over how many rounds.
    rounds: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Path {
    pub cycles: f64,
    /// The numbers of the instructions, in order.
    pub insts: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Bounds {
    pub throughput: Throughput,
    /// The longest chain within one round.
    pub critical_path: Path,
    /// The longest chain that comes back to its start in a later round, in cycles per round.
    pub loop_carried: Path,
}

impl Bounds {
    pub fn new(program: &Program, model: &Model) -> Bounds {
        let edges = edges(program);
        Bounds {
            throughput: throughput(program, model),
            critical_path: critical_path(program, &edges),
            loop_carried: loop_carried(program, &edges),
        }
    }

    /// The larger of what units and dependencies ask for.
    pub fn cycles(&self) -> f64 {
        self.throughput.cycles().max(self.loop_carried.cycles)
    }
}

/// So many sets of units are looked at; code that needs more kinds of them gets a bound that is too low.
const MOST_SETS: usize = 1 << 13;

fn throughput(program: &Program, model: &Model) -> Throughput {
    let uops: u32 = program.items.iter().map(|x| x.what.uops).sum();
    let masks = model.masks();
    let units_in = |mask: Mask| -> f64 {
        let is_in = |x: &&(Mask, u32)| !x.0.is_group() && !(x.0 & mask).is_empty();
        let all: Vec<(Mask, u32)> = masks.iter().copied().zip(model.resources.iter().map(|x| x.units)).collect();
        all.iter().filter(is_in).map(|x| x.1 as f64).sum()
    };
    let single = masks.iter().filter(|x| !x.is_group()).fold(Mask::EMPTY, |all, x| all | *x);
    // How many cycles each set of units is asked for.
    let mut needs: Vec<(Mask, f64)> = vec![];
    for (mask, usage) in program.items.iter().flat_map(|x| &x.what.resources).filter(|x| !x.1.reserved) {
        let units = mask.members() & single;
        match needs.iter_mut().find(|x| x.0 == units) {
            Some(need) => need.1 += usage.cycles as f64,
            None => needs.push((units, usage.cycles as f64)),
        }
    }
    let mut sets: Vec<Mask> = vec![];
    for (units, _) in &needs {
        let unions: Vec<Mask> = sets.iter().map(|x| *x | *units).chain([*units]).collect();
        for union in unions {
            if sets.len() < MOST_SETS && !sets.contains(&union) {
                sets.push(union);
            }
        }
    }
    let load = |set: Mask| {
        let within = needs.iter().filter(|x| (x.0 & !set).is_empty());
        within.map(|x| x.1).sum::<f64>() / units_in(set)
    };
    let best = sets
        .iter()
        .map(|x| (*x, load(*x)))
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
    let (set, units) = best.unwrap_or((Mask::EMPTY, 0.0));
    let is_busy = |x: &(usize, &Mask)| !x.1.is_group() && !(*x.1 & set).is_empty();
    Throughput {
        front_end: uops as f64 / model.dispatch as f64,
        units,
        busiest: masks.iter().enumerate().filter(is_busy).map(|x| ResourceId(x.0)).collect(),
    }
}

/// After so many rounds each dependency has shown itself.
const ROUNDS: u32 = 4;

/// Who made the value of a register.
#[derive(Clone, Copy)]
struct Maker {
    seq: usize,
    write: usize,
}

fn edges(program: &Program) -> Vec<Edge> {
    let count = program.items.len();
    let mut makers: HashMap<Reg, Maker> = HashMap::new();
    let mut edges: Vec<Edge> = vec![];
    let arrivals: Vec<_> = program.arrivals(ROUNDS).collect();
    for (seq, arrival) in arrivals.iter().enumerate() {
        let what = &arrival.what;
        let is_last = seq / count == ROUNDS as usize - 1;
        let mut add = |maker: Maker, cycles: i64| {
            let edge = Edge {
                from: maker.seq % count,
                to: seq % count,
                cycles: cycles.max(0),
                rounds: (seq / count - maker.seq / count) as i64,
            };
            if is_last && !edges.contains(&edge) {
                edges.push(edge);
            }
        };
        for read in what.reads.iter().filter(|x| !x.is_independent) {
            let Some(reg) = read.register else { continue };
            for maker in std::iter::once(reg).chain(reg.parts()).filter_map(|x| makers.get(&x)) {
                let write = &arrivals[maker.seq].what.writes[maker.write];
                let free = arrivals[maker.seq].what.is_move;
                let latency = if free { 0 } else { write.latency as i64 };
                add(*maker, latency - what.advance(read, write.kind) as i64);
            }
        }
        for from in &arrival.from_memory {
            let maker = Maker { seq: from.write.seq.0 as usize, write: from.write.index };
            let latency = arrivals[maker.seq].what.writes[maker.write].latency as i64;
            // Two cycles from the end of a write until it is retired, at least.
            let more = match from.way {
                Way::Forwarded { late } => late as i64,
                Way::Cache { late } => late as i64 + 2,
            };
            add(maker, latency + more);
        }
        for (n, write) in what.writes.iter().enumerate() {
            let Some(reg) = write.register else { continue };
            let wholes = reg.wholes().filter(|_| write.clears_wholes);
            for place in std::iter::once(reg).chain(reg.parts()).chain(wholes) {
                makers.insert(place, Maker { seq, write: n });
            }
        }
    }
    edges
}

fn insts(program: &Program, items: &[usize]) -> Vec<usize> {
    items.iter().map(|x| program.items[*x].insts.start).collect()
}

/// A place in a chain: how long it takes up to here, and where it comes from.
#[derive(Clone, Copy, Default)]
struct Step {
    cycles: f64,
    from: Option<usize>,
}

fn walk_back(steps: &[Step], end: usize) -> Vec<usize> {
    let mut path = vec![end];
    while let Some(from) = path.last().and_then(|x| steps[*x].from).filter(|x| !path.contains(x)) {
        path.push(from);
    }
    path.reverse();
    path
}

fn critical_path(program: &Program, edges: &[Edge]) -> Path {
    let mut steps = vec![Step::default(); program.items.len()];
    for to in 0..steps.len() {
        for edge in edges.iter().filter(|x| x.rounds == 0 && x.to == to) {
            let cycles = steps[edge.from].cycles + edge.cycles as f64;
            if cycles > steps[to].cycles || steps[to].from.is_none() {
                steps[to] = Step { cycles, from: Some(edge.from) };
            }
        }
    }
    let latency = |n: usize| program.items[n].what.latency as f64;
    let ends = (0..steps.len()).map(|n| (n, steps[n].cycles + latency(n)));
    let Some((end, cycles)) = ends.max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return Path::default();
    };
    Path { cycles, insts: insts(program, &walk_back(&steps, end)) }
}

/// If some chain takes longer than `cycles` per round, one such.
fn longer_cycle(count: usize, edges: &[Edge], cycles: f64) -> Option<Vec<usize>> {
    let mut steps = vec![Step::default(); count];
    let mut changed = None;
    for _ in 0..count {
        changed = None;
        for edge in edges {
            let sum = steps[edge.from].cycles + edge.cycles as f64 - cycles * edge.rounds as f64;
            if sum > steps[edge.to].cycles + 1e-9 {
                steps[edge.to] = Step { cycles: sum, from: Some(edge.from) };
                changed = Some(edge.to);
            }
        }
        changed?;
    }
    // After so many steps back it is on the cycle, and not only behind it.
    let mut on_cycle = changed?;
    for _ in 0..count {
        on_cycle = steps[on_cycle].from?;
    }
    Some(walk_back(&steps, on_cycle))
}

fn loop_carried(program: &Program, edges: &[Edge]) -> Path {
    let count = program.items.len();
    let (mut low, mut high) = (0.0, edges.iter().map(|x| x.cycles as f64).sum::<f64>() + 1.0);
    let Some(mut path) = longer_cycle(count, edges, low) else {
        return Path::default();
    };
    while high - low > 1e-3 {
        let middle = (low + high) / 2.0;
        match longer_cycle(count, edges, middle) {
            Some(found) => {
                path = found;
                low = middle;
            }
            None => high = middle,
        }
    }
    path.sort();
    Path { cycles: (high * 100.0).round() / 100.0, insts: insts(program, &path) }
}

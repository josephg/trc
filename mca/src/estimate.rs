//! All that is told about a piece of code on one processor.

use crate::bounds::Bounds;
use crate::decode::Inst;
use crate::extra::{extra, Extra};
use crate::model::Model;
use crate::program::{Finding, NotThere, Program};
use crate::sim::pipeline::{Pipeline, Trace};
use crate::tables::llvm_model;

/// A processor to estimate for.
pub struct Processor {
    pub name: String,
    pub model: Model,
    /// None: as llvm-mca does it.
    pub extra: Option<&'static Extra>,
}

pub const NAMES: [&str; 8] =
    ["haswell", "skylake", "icelake-client", "alderlake", "znver2", "znver3", "znver4", "znver5"];

impl Processor {
    /// None: no such name. `plain`: as llvm-mca does it.
    pub fn new(name: &str, plain: bool) -> Option<Processor> {
        let extra = extra(name)?;
        let model = if plain { llvm_model(extra.model)? } else { extra.model() };
        Some(Processor { name: name.to_string(), model, extra: (!plain).then_some(extra) })
    }
}

pub struct Estimate {
    pub rounds: u32,
    pub trace: Trace,
    pub bounds: Bounds,
    pub findings: Vec<Finding>,
}

impl Estimate {
    /// Of all rounds, with the start and the end, as llvm-mca counts.
    pub fn average(&self) -> f64 {
        self.trace.cycles as f64 / self.rounds as f64
    }

    /// Of one round in the middle of many.
    pub fn cycles(&self) -> f64 {
        let entries = self.trace.times.len() / self.rounds as usize;
        let retired = |round: usize| self.trace.times[(round + 1) * entries - 1].retired as f64;
        let (first, last) = (self.rounds as usize / 2 - 1, self.rounds as usize - 1);
        if self.rounds < 4 {
            return self.average();
        }
        (retired(last) - retired(first)) / (last - first) as f64
    }
}

pub fn estimate(insts: &[Inst], processor: &Processor, rounds: u32) -> Result<Estimate, NotThere> {
    let program = Program::new(insts, &processor.model, processor.extra)?;
    let mut arrivals = program.arrivals(rounds);
    let trace = Pipeline::new(&processor.model, processor.extra.is_none()).run(&mut arrivals);
    let findings = arrivals.findings.into_iter().collect();
    Ok(Estimate { rounds, trace, bounds: Bounds::new(&program, &processor.model), findings })
}

//! What is shown of estimates.

use crate::decode::Inst;
use crate::estimate::{Estimate, Processor};
use crate::program::{Finding, Program};
use crate::sim::pipeline::Port;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The first column has the numbers that all others use.
pub fn listing(insts: &[Inst]) -> String {
    let mut text = String::new();
    for (n, inst) in insts.iter().enumerate() {
        writeln!(text, "{:4}  {inst}", n + 1).expect("a String takes all");
    }
    text
}

/// `line 3`, or `lines 3 and 4`.
fn lines(all: &[usize]) -> String {
    several("line", all.iter().map(|x| (x + 1).to_string()).collect())
}

fn several(what: &str, names: Vec<String>) -> String {
    match &names[..] {
        [] => "code outside of this piece".to_string(),
        [one] => format!("{what} {one}"),
        [rest @ .., last] => format!("{what}s {} and {last}", rest.join(", ")),
    }
}

pub fn finding(finding: &Finding) -> String {
    format!("line {}: {}", finding.inst() + 1, finding.describe("line", |n| (n + 1).to_string()))
}

impl Finding {
    /// `what` and `name`: how to call an instruction by its number.
    pub fn describe(&self, what: &str, name: impl Fn(usize) -> String) -> String {
        let named = |all: &[usize]| several(what, all.iter().map(|x| name(*x)).collect());
        match self {
            Finding::BlockedRead { bytes, writes, .. } if writes.len() > 1 => {
                let count = writes.len();
                format!("reads {bytes} bytes that come from {count} writes, {}, and waits for the cache", named(writes))
            }
            Finding::BlockedRead { bytes, writes, .. } => {
                format!("reads {bytes} bytes, only some of them from {}, and waits for the cache", named(writes))
            }
            Finding::Merge { dirty_by, .. } => {
                format!(
                    "SSE that keeps the high half of its register and waits for it, used by {}",
                    named(&[*dirty_by])
                )
            }
            Finding::Transition { dirty_by, .. } => {
                format!("a change between SSE and AVX while high halves are in use, by {}", named(&[*dirty_by]))
            }
        }
    }
}

/// What the processor is for one row of the table.
pub enum Row<'a> {
    Known {
        estimate: &'a Estimate,
        plain: &'a Estimate,
    },
    /// The number of the instruction that it does not have.
    NotThere(usize),
}

pub fn table(rows: &[(&Processor, Row)], is_loop: bool) -> String {
    let mut text = String::new();
    let what = if is_loop { "cycles per round" } else { "cycles" };
    let columns = ["cycles", "llvm-mca", "units", "front end", "path", "loop"];
    write!(text, "{what:18}").expect("a String takes all");
    columns
        .iter()
        .for_each(|x| write!(text, "{x:>10}").expect("a String takes all"));
    text.push_str("  limit\n");
    for (processor, row) in rows {
        write!(text, "{:18}", processor.name).expect("a String takes all");
        match row {
            Row::NotThere(inst) => writeln!(text, "      does not have line {}", inst + 1),
            Row::Known { estimate, plain } => {
                let bounds = &estimate.bounds;
                let numbers = [
                    if is_loop { estimate.cycles() } else { estimate.average() },
                    if is_loop { plain.cycles() } else { plain.average() },
                    bounds.throughput.units,
                    bounds.throughput.front_end,
                    bounds.critical_path.cycles,
                ];
                numbers
                    .iter()
                    .for_each(|x| write!(text, "{x:10.2}").expect("a String takes all"));
                if is_loop {
                    write!(text, "{:10.2}", bounds.loop_carried.cycles).expect("a String takes all");
                } else {
                    write!(text, "{:>10}", "-").expect("a String takes all");
                }
                writeln!(text, "  {}", limit(processor, estimate, is_loop))
            }
        }
        .expect("a String takes all");
    }
    text
}

fn limit(processor: &Processor, estimate: &Estimate, is_loop: bool) -> String {
    let bounds = &estimate.bounds;
    let chain = |x: &[usize]| format!("chain through {}", lines(x));
    let units = || {
        let busy = &bounds.throughput.busiest;
        busy.iter()
            .map(|x| &processor.model.resources[x.0].name[..])
            .collect::<Vec<_>>()
            .join(" ")
    };
    if !is_loop {
        return chain(&bounds.critical_path.insts);
    }
    if bounds.loop_carried.cycles >= bounds.throughput.cycles() {
        chain(&bounds.loop_carried.insts)
    } else if bounds.throughput.units > bounds.throughput.front_end {
        units()
    } else {
        "front end".to_string()
    }
}

/// How long each instruction has each unit, per round.
pub fn pressure(program: &Program, processor: &Processor, estimate: &Estimate) -> String {
    let count = program.items.len();
    let mut used: BTreeMap<Port, Vec<u32>> = BTreeMap::new();
    for (seq, usage) in estimate.trace.usage.iter().enumerate() {
        for (port, cycles) in usage {
            used.entry(*port).or_insert_with(|| vec![0; count])[seq % count] += cycles;
        }
    }
    let name = |port: &Port| {
        let resource = &processor.model.resources[port.resource.0];
        let unit = if resource.units > 1 {
            format!(".{}", port.unit)
        } else {
            String::new()
        };
        format!("{}{unit}", resource.name)
    };
    let mut text = String::new();
    let mut write = |args: std::fmt::Arguments| text.write_fmt(args).expect("a String takes all");
    for (n, port) in used.keys().enumerate() {
        write(format_args!("[{n}] {}  ", name(port)));
    }
    write(format_args!("\n"));
    let row = |values: Vec<u32>| -> String {
        let cell = |x: u32| {
            if x == 0 {
                "     -".to_string()
            } else {
                format!("{:6.2}", x as f64 / estimate.rounds as f64)
            }
        };
        values.into_iter().map(cell).collect()
    };
    let head: String = (0..used.len()).map(|n| format!("{:>6}", format!("[{n}]"))).collect();
    write(format_args!("{head}\n"));
    write(format_args!("{}  in all\n", row(used.values().map(|x| x.iter().sum()).collect())));
    for n in 0..count {
        write(format_args!("{}  {}\n", row(used.values().map(|x| x[n]).collect()), item(program, n)));
    }
    text
}

fn item(program: &Program, n: usize) -> String {
    let insts = program.items[n].insts.clone();
    let texts: Vec<String> = program.insts[insts.clone()].iter().map(Inst::to_string).collect();
    format!("{:3}  {}", insts.start + 1, texts.join(" + "))
}

/// Each instruction from left to right: D taken in, = waits, e runs, E done, - waits to retire, R retired.
pub fn timeline(program: &Program, estimate: &Estimate, rounds: usize) -> String {
    let shown = (rounds * program.items.len()).min(estimate.trace.times.len());
    let mut text = String::new();
    for (seq, times) in estimate.trace.times[..shown].iter().enumerate() {
        let mut line = " ".repeat(times.dispatched as usize);
        for cycle in times.dispatched..=times.retired {
            line.push(match cycle {
                _ if cycle == times.retired => 'R',
                _ if cycle == times.dispatched => 'D',
                _ if cycle < times.issued => '=',
                _ if cycle < times.executed => 'e',
                _ if cycle == times.executed => 'E',
                _ => '-',
            });
        }
        let n = seq % program.items.len();
        let round = seq / program.items.len();
        writeln!(text, "[{round},{}]  {}", n, item(program, n)).expect("a String takes all");
        writeln!(text, "        {line}").expect("a String takes all");
    }
    text
}

/// What held instructions up, in parts of all cycles.
pub fn waits(processor: &Processor, estimate: &Estimate) -> String {
    let trace = &estimate.trace;
    let part = |x: u32| 100.0 * x as f64 / trace.cycles as f64;
    let mut text = format!(
        "{} instructions, {} operations, {} cycles, {:.2} instructions per cycle\n",
        trace.instructions,
        trace.uops,
        trace.cycles,
        trace.instructions as f64 / trace.cycles as f64
    );
    let mut line =
        |cycles: u32, why: &str| writeln!(text, "{:5.1} %  {why}", part(cycles)).expect("a String takes all");
    line(trace.waits, "of the cycles something was held up:");
    line(trace.waits_for_units, "by units that were busy");
    line(trace.waits_for_registers, "by registers that were not written yet");
    line(trace.waits_for_memory, "by the order of loads and stores");
    for (resource, cycles) in &trace.busy_units {
        line(*cycles, &format!("  {} was busy", processor.model.resources[resource.0].name));
    }
    for (stall, cycles) in &trace.stalls {
        line(*cycles, &format!("nothing more was taken in, full: {stall:?}"));
    }
    text
}

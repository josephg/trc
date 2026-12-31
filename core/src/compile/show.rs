//! What the compiler tells of its work: `--time`, `--map` and `--routines`.
use super::Size;
use crate::{
    cg::{self, Gen},
    fx,
    glob::*,
    link::{self, FnPlace},
    routines, subt,
    util::*,
};
use std::sync::atomic::Ordering::*;
use std::time::Instant;

/// How long the phases took, for `--time`.
pub(super) struct Clock {
    start: Instant,
    last: Instant,
    phases: Vec<(&'static str, f64)>,
}

impl Clock {
    pub fn new() -> Self {
        let now = Instant::now();
        Clock { start: now, last: now, phases: vec![] }
    }
    /// The phase `name` ends now.
    pub fn mark(&mut self, name: &'static str) {
        let now = Instant::now();
        self.phases.push((name, (now - self.last).as_secs_f64() * 1e3));
        self.last = now;
    }
    /// Milliseconds since the start.
    pub fn total(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1e3
    }
    pub fn text(&self) -> String {
        let l: Vec<String> = self.phases.iter().map(|(name, ms)| format!("{name} {ms:.2}")).collect();
        l.join("  ")
    }
}

/// Where the fns of the crate are in the program, for profiles.
pub(super) fn places(g: &G, batches: &[link::Batch], places: &VArr<FnPlace, FnId>) {
    let mut at = 0x1_0000_0400u64;
    for b in batches {
        for f in b.fns() {
            if !g.fns[f].has_body() {
                continue;
            }
            if let Some((_, place)) = places[f].batch() {
                println!("{:x} {}", at + (place - b.start) as u64, g.name(g.fns[f].name));
            }
        }
        at += (b.end - b.start) as u64;
    }
}

/// Prints how long all took and how much there was. `fns`: those of all crates, `written`: the bytes of the program.
pub(super) fn statistics<C: Gen>(
    g: &G,
    clock: &Clock,
    size: &Size,
    cgs: &[C],
    fns: usize,
    written: usize,
    threads: usize,
) {
    subt(&format!("{} sets of tables,", fx::MADE.load(Relaxed)));
    let total = clock.total();
    let lines: usize = g
        .files
        .cuts
        .iter()
        .map(|c| g.src[c.s..c.e].iter().filter(|c| **c == b'\n').count())
        .sum();
    let sum = |of: fn(&cg::Stats) -> usize| cgs.iter().map(|c| of(c.stats())).sum::<usize>();
    eprintln!(
        "{} | total {total:.2} ms | {:.2} Mlines/s, {lines} lines, {} tokens, {fns} fns, {} types | ir {} \
        code {} B out {written} B | {threads} threads | spills {} reg {}/{}",
        clock.text(),
        lines as f64 / total / 1e3,
        size.tokens,
        g.terms.end() as usize,
        sum(|s| s.insts),
        sum(|s| s.bytes),
        sum(|s| s.spills),
        sum(|s| s.reglocals),
        sum(|s| s.locals),
    );
}

/// For each fn `rt_..`: its name, code, signature on wasm, and relocations, whose targets are such fns too, or the
/// panic routine.
pub(super) fn routines<C: Gen>(g: &G, cgs: &[C], batches: &[link::Batch], places: &VArr<FnPlace, FnId>) {
    let all: Vec<FnId> = g
        .own_fns()
        .filter(|f| g.fns[*f].has_body() && g.name(g.fns[*f].name).starts_with("rt_"))
        .collect();
    println!("{} {}", g.target.arch as u32, all.len());
    for &f in &all {
        let Some((batch, start)) = places[f].batch() else {
            continue;
        };
        let batch = batches[batch.row()];
        let code = &cgs[batch.worker as usize];
        // Up to the next one.
        let end = batch
            .fns()
            .filter(|x| g.fns[*x].has_body())
            .filter_map(|x| places[x].batch())
            .map(|x| x.1)
            .filter(|x| *x > start)
            .min()
            .unwrap_or(batch.end);
        let bytes = code.code().part(start as usize, end as usize);
        let hex: String = bytes.iter().map(|x| format!("{x:02x}")).collect();
        let relocs: Vec<String> = code.relocs()[batch.first_reloc as usize..batch.end_reloc as usize]
            .iter()
            .filter(|r| (start..end).contains(&r.at))
            .map(|r| {
                let target = routine_target(g, &all, r)
                    .unwrap_or_else(|| panic!("a routine may only call others: {:x} in {}", r.target, name_of(g, f)));
                format!("{}:{target}", r.at - start)
            })
            .collect();
        println!(
            "{} {} {} {} {} {}",
            name_of(g, f),
            hex,
            code.sig_at(start),
            relocs.join(","),
            code.sites().up_of(start),
            code.unw().word_of(start)
        );
    }
}
fn name_of(g: &G, f: FnId) -> &str {
    g.name(g.fns[f].name)
}
/// What a routine refers to: which of `all`, or one of the two numbers that stand for something else.
fn routine_target(g: &G, all: &[FnId], r: &cg::Reloc) -> Option<u32> {
    if let cg::RelocTarget::Code(code) = r.refers_to() {
        let place = match code.as_instance() {
            Some(i) => {
                let name = routines::NAMES[routine_of(g.inst(i as usize).f).unwrap() as usize];
                all.iter().position(|x| name_of(g, *x)[3..] == *name)
            }
            None => all.iter().position(|x| Some(*x) == code.as_fn()),
        };
        return place.map(|i| i as u32);
    }
    let of_wasm = || g.target.arch == crate::target::Arch::Wasm32 && r.target >> 29 == crate::wasm::RSIG >> 29;
    if r.target == cg::RPANIC {
        Some(NONE)
    } else {
        of_wasm().then_some(cg::INDIRECT)
    }
}

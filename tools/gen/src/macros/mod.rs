//! Profile `macros`: programs of which most is made by macros, to measure expansion. Each module defines macros for operands,
//! statements, items, types and patterns (`defs.rs`), a token muncher, a list with callbacks and a macro that makes macros, and
//! calls each `uses` times (traits made by a macro once; made macros four times each). The hand-written form is the same text
//! with everything expanded (`expand.rs`), so both have the same fns and print the same. `cfg!`, `line!`, `column!`, `file!`,
//! `module_path!` and labels in macros are not generated, but tested by `tests/spec_macros`.
//!
//! This is a stress test: with `--lines 20000 --uses 8 --seed 1` it has 188 calls and 23 definitions per 1000 lines, where
//! real code has 32 and 0.9 (SPEC 13.4). For decisions there is `--profile real --macros`.
pub mod defs;
pub mod expand;
mod gen;

pub struct Cfg {
    pub seed: u64,
    /// Code lines of the modules, in the form with macros.
    pub lines: usize,
    /// Calls of each macro.
    pub uses: usize,
    pub handwritten: bool,
}

pub fn program(cfg: &Cfg) -> String {
    let s = gen::program(cfg);
    if cfg.handwritten { expand::expand(&s) } else { s }
}

//! Profile `macros`: programs of which most is made by macros, to measure expansion. Each module defines macros for operands,
//! statements, items, types and patterns (`defs.rs`), a token muncher, a list with callbacks and a macro that makes macros, and
//! calls each `uses` times. The hand-written form is the same text with everything expanded (`expand.rs`).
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

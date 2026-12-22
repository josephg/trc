//! The `drop` profile: programs with owning types, and the same programs with every clean-up written out as a call.
//!
//! Module `base` (`base.txt`) has the types that own something: `Own` (for `Box`), `List` (`Vec`), `Text` (`String`),
//! `Shared` (`Rc`), `Buf`, `Handle` and `Guard`, over malloc and free, and `Opt`, `Res` and `Fault`. All other modules
//! have structs and enums that contain these and each other, methods, fns and generic items.
//!
//! Both forms are written at the same time (`gen::Gen`): a line belongs to one of them or to both. In the hand-written
//! form nothing implements Drop and all types are `Copy`, as in C: `release` frees a value and what it contains, and
//! is called where Drop would run, on every way out, with flags for values moved on some paths only. Traits and type
//! parameters stay, so both forms have the same instances but for `drop` and drop glue. Whatever is cleaned up is
//! recorded by `trace`, so equal output means that everything was dropped once and in the same order. The last two
//! lines of the output are the trace and the number of values not freed, which is 0.
//!
//! `--instances` and `--uses` are about the generic items. Use `i` of an item has type argument `i % instances`; the
//! 16 arguments alternate between types that need dropping and types that do not.
//!
//! Termination: fns only call fns generated before them, and the cost of each is bounded, as in profile `closures`.
//!
//! **Assumptions about the mix.** SPEC 13.4 has only the number of Drop impls. The other numbers under "real" were
//! measured for this profile, by `experiments/measure/drops.py` in the MIR of 16 crates of the corpus (289 k code
//! lines). This profile is meant to show the cost of dropping, so it has several times as much of most things. Per
//! 1000 code lines, "drop" being the mean of `--lines 20000 --instances 1 --uses 8 --seed 1`, 2 and 3 with drivers:
//!
//! | | real | drop |
//! |---|---|---|
//! | places where something may drop | 29 | 225 |
//! | fns with such a place | 10 | 38 |
//! | variables / parameters / temporaries dropped somewhere | 11 / 4.4 / 6.6 | 108 / 18 / 85 |
//! | variables / parameters of types that need dropping | 31 / 11 | 113 / 22 |
//! | moves of such values, in MIR | 117 | 105 |
//! | Drop impls | 0.24 (SPEC) | 0.8 |
//!
//! Not measured, so guesses: which types (of the owning fields 30% texts, 22% lists), what is done with the values, that
//! one fn in seven is generic (methods of generic types included), and that one type in 14 implements Drop itself.
//!
//! Not generated, but tested by `tests/spec_drop`: variables initialised on some paths only, temporaries in tail
//! expressions, and closures that own something.

mod gen;

pub use gen::program;

#[derive(Clone)]
pub struct Cfg {
    pub seed: u64,
    /// Code lines of the generated modules in the form with Drop, without drivers and `base`.
    pub lines: usize,
    /// Distinct type arguments of each generic item, 1..=MAX_INSTANCES.
    pub instances: usize,
    /// Uses of each generic item.
    pub uses: usize,
    pub handwritten: bool,
}

pub const MAX_INSTANCES: usize = 16;

//! The `traits` profile: programs built around traits, and the same programs with every trait and type parameter
//! resolved by hand.
//!
//! Unlike the `generics` profile, which substitutes names in text, this one keeps types and calls symbolic: a body is
//! a rope (`R`) of text, types and calls, each call naming the trait and the self type it was made for. The trait
//! form prints them as source. The hand-written form runs a small monomorphiser over them (`render::Hand`): starting
//! from `main`, it selects an impl for each call (`World::prove`), and prints each instance as an inherent method, or
//! as a plain fn if the self type is not nominal. So it contains exactly the instances a compiler has to make.
//!
//! Structure of a program: module `vocab` has traits that nearly every type implements (they stand for `Default`,
//! `Hash`, `Ord`, `Clone`, `Iterator`, `From`); module `kinds` has the types used as type arguments; all other
//! modules have types, their impls of the vocabulary, *local* traits with few impls, fns with bounds, and plain code.
//! `drive_N` in each module calls whatever nothing else calls, once per use, with the type arguments of that use.
//!
//! Generation only sees the parameters `T` and `U` of a use, never the types standing for them; so `--instances`
//! changes nothing but type arguments.
//!
//! Termination: every trait has a level. Bodies of its impls only call things of lower levels, so that dispatch
//! through a bound can never lead back to the caller, except on smaller types.
//!
//! **Assumptions about the mix** (guesses about ordinary Rust, except where SPEC 13 is named; "here" is measured on
//! three programs of 20 kLOC per level, without drivers):
//! - Trait impls outnumber inherent ones (68% of impls in SPEC 13.2, 81% here), mostly because of a few traits
//!   implemented by almost all types. Local traits have 2 impls in the median and 7 at most. There are ~3 per kLOC,
//!   against 0.9 in the corpus: on purpose, since a program with the real density would hardly measure them.
//! - Methods of impls are short: accessors, field-wise folds, forwarding; required methods 1-6 lines, provided ones
//!   somewhat longer; bodies of free fns and inherent methods follow the line distribution of SPEC 13.2.
//! - About 40% of the free fns and 15% of the inherent methods have own type parameters, nearly always bounded, mostly
//!   by one to three traits; a quarter of the bounds are written as where-clauses.
//! - Of the methods of local traits, 64% (level 2: 74%) take `&self`, 18% (13%) `&mut self`, 3% (2%) `self`, and 13%
//!   (9%) have no receiver; 25% (40%) are provided. A third of the impls override a given one of those.
//! - Calls with a receiver use method syntax in most cases, paths for the rest.
//! - One trait method in ten shares its name with another trait's or an inherent method (calls then use a path).

mod gen;
mod model;
mod render;
mod vocab;

pub use gen::program;

#[derive(Clone)]
pub struct Cfg {
    pub seed: u64,
    /// Code lines of the generated modules, without drivers, `vocab`, `kinds` and extras.
    pub lines: usize,
    /// 1 or 2; see `USAGE` in main.rs.
    pub level: u8,
    /// Distinct type arguments `T` and `U` stand for, 1..=MAX_INSTANCES.
    pub instances: usize,
    /// Uses of each generic item; use `i` has type arguments `i % instances`.
    pub uses: usize,
    pub handwritten: bool,
    /// Impls added to each local trait, for types nothing else uses.
    pub extra_impls: usize,
    /// Traits added to the scope of each module.
    pub extra_traits: usize,
    /// Control for the two above: the same text, but the impls belong to traits that are never called, and the
    /// traits are not imported.
    pub decoys: bool,
}

pub const MAX_INSTANCES: usize = 16;

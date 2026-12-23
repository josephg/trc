//! Generator of synthetic Mini programs (docs/SPEC.md §13.3).

pub mod ast;
pub mod body;
pub mod closures;
pub mod drop;
pub mod emit;
pub mod fuzz;
pub mod generics;
pub mod kinds;
pub mod macros;
pub mod modern;
pub mod names;
pub mod numbers;
pub mod prints;
pub mod real;
pub mod rng;
pub mod stats;
pub mod traits;
pub mod world;

pub use emit::program;
pub use fuzz::{fuzz, fuzz_batch};
pub use world::Cfg;

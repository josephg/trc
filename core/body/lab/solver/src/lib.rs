//! The solver of `designs/traits/lab-tuned`, as it is there. See `take-traits.sh`.
#![recursion_limit = "256"]
#![allow(private_interfaces, dead_code)]
pub mod builtin;
pub mod env;
pub mod lives;
pub mod marks;
pub mod open;
pub mod overlap;
pub mod shared;
pub mod solve;
pub mod table;
pub mod term;
pub mod world;

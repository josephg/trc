//! Answers questions about traits and associated types, by the rules of rustc's two solvers. No part of the compiler
//! uses it yet; `designs/CORE.md` says what it is for.
//!
//! What it knows of the project it asks through the trait `Items`. Types, lifetimes and goals are terms (`term.rs`).
//! Questions without inference variables are answered once for the project (`known.rs`).
#![deny(unsafe_code)]

pub mod arena;
pub mod env;
mod few;
pub mod erased;
pub mod heads;
pub mod ids;
pub mod items;
pub mod known;
pub mod lifetimes;
pub mod open;
pub mod overlap;
mod readers;
pub mod reads;
pub mod shared;
mod show;
pub mod solve;
pub mod tables;
pub mod term;
pub mod terms;
pub mod trial;
mod variance;

pub use derust_holding::Generation;

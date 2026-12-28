//! Reads the bodies of functions, constants and closures in one pass: names, types, calls and drops, and writes their
//! instructions. No part of the compiler uses it yet; `designs/CORE.md` says what it is for.
//!
//! It began as the lab of `designs/joined-tuned`. `lab/judge.py` compares it with rustc and with that lab.
#![forbid(unsafe_code)]

/// A number that names one thing of one kind.
macro_rules! id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => { $(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub struct $name(pub u32);
        impl $name {
            pub fn new(index: usize) -> Self { $name(index as u32) }
            pub fn index(self) -> usize { self.0 as usize }
        }
    )* };
}

mod asked;
mod check;
pub mod code;
mod coerce;
mod drops;
mod emit;
mod exhaust;
pub mod facts;
mod finish;
mod flow;
mod index;
mod infer;
pub mod load;
mod pat;
mod path;
mod sem;
mod solve;
pub mod token;
mod tree;
pub mod ty_parse;
pub mod types;
mod walk;
pub mod world;

use code::Checked;
use facts::Facts;
use world::{BodyId, World};

/// What a thread keeps from body to body.
pub struct Worker<'w> {
    kept: check::Kept<'w>,
}

impl<'w> Worker<'w> {
    pub fn new(world: &'w World) -> Self {
        Worker { kept: check::Kept::new(world) }
    }
    /// From here on a body does not say what it relied on.
    pub fn note_nothing(&mut self) {
        self.kept.note_nothing()
    }
    pub fn check(&mut self, world: &'w World, body: BodyId, facts: Option<&mut Facts>) -> Checked {
        check::Check::new(world, &mut self.kept, body, facts).run()
    }
}

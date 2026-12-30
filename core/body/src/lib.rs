//! Reads the bodies of functions, constants and closures in one pass: names, types, calls and drops, and writes their
//! instructions. No part of the compiler uses it yet; `designs/CORE.md` says what it is for.
//!
//! It began as the lab of `designs/joined-tuned`. `lab/judge.py` compares it with rustc and with that lab.
#![forbid(unsafe_code)]

/// A number that names one thing of one kind.
macro_rules! id {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => { $(
        $(#[$doc])*
        #[derive(Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub struct $name(pub u32);
        impl $name {
            pub fn new(index: usize) -> Self { $name(index as u32) }
            pub fn index(self) -> usize { self.0 as usize }
        }
    )* };
}

/// The same for a number that may be absent: an `Option` of it needs no more room.
macro_rules! id_or_none {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => { $(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(std::num::NonZeroU32);
        impl $name {
            pub fn new(index: usize) -> Self { $name(std::num::NonZeroU32::MIN.saturating_add(index as u32)) }
            pub fn index(self) -> usize { self.0.get() as usize - 1 }
        }
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { self.index().fmt(f) }
        }
    )* };
}

mod casts;
mod check;
pub mod code;
mod coerce;
mod coroutine;
pub mod door;
mod drops;
mod emit;
mod exhaust;
pub mod facts;
mod finish;
mod flow;
mod forever;
mod guards;
pub mod index;
mod infer;
pub mod items;
pub mod lints;
mod nodes;
mod parse;
mod pat;
mod path;
mod paths;
pub mod problem;
mod sem;
mod solve;
pub mod token;
pub mod told;
mod tree;
pub mod ty_parse;
pub mod types;
mod walk;
mod write;

use code::Checked;
use door::Door;
use facts::Facts;
use items::BodyId;
use problem::Problem;

/// What a thread keeps from body to body.
pub struct Worker<'w, W> {
    kept: check::Kept<'w, W>,
}

impl<'w, W: Door> Worker<'w, W> {
    pub fn new(door: &'w W) -> Self {
        Worker { kept: check::Kept::new(door) }
    }
    /// See `Kept::take_code`.
    pub fn take_code(&mut self, spare: code::Code) -> code::Code {
        self.kept.take_code(spare)
    }
    /// From here on a body does not say what it relied on.
    pub fn note_nothing(&mut self) {
        self.kept.note_nothing()
    }
    /// How much the code of a body comes with for a borrow checker: `FnCode::told`, `Code::ways` and what goes with
    /// them. At first nothing.
    pub fn tell(&mut self, tells: told::Tells) {
        self.kept.tell(tells)
    }
    /// Everything that is wrong with a body or missing for it, with its place in the text, also what only follows from
    /// something else.
    pub fn problems(&mut self, body: BodyId) -> Vec<(Problem, u32)> {
        check::Check::new(&mut self.kept, body, None, None).problems()
    }
    /// Reads a body. What comes back is lent until the next one. `facts`: where to write what is found of each
    /// expression, for a comparison with rustc.
    pub fn check(&mut self, body: BodyId, facts: Option<&mut Facts>) -> Checked<'_> {
        let refused = check::Check::new(&mut self.kept, body, None, facts).run();
        self.kept.checked(refused)
    }
    /// The same for a body whose macros somebody has expanded. The reader takes the tokens of `text`; in their place
    /// come lists that serve for the next body.
    pub fn check_text(&mut self, body: BodyId, text: &mut token::Text) -> Checked<'_> {
        let refused = check::Check::new(&mut self.kept, body, Some(text), None).run();
        self.kept.checked(refused)
    }
    /// `Tok::at` of a token of the body that was read last, as `FnCode::at` counts them.
    pub fn place(&self, token: u32) -> u32 {
        self.kept.place(token)
    }
}

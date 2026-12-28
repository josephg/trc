//! What the labs share: the input, the output, and what runs and prints it. See ../README.md.

/// A number that names one thing of one kind.
#[macro_export]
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

pub mod code;
pub mod facts;
pub mod interp;
pub mod lab;
pub mod macros;
pub mod ticks;
pub mod token;
pub mod ty_parse;
pub mod types;
pub mod world;
mod fill;

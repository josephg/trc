// Attributes and derives that the compiler knows, taken from the prelude by their path.
#![no_implicit_prelude]
use ::core::prelude::v1::{derive, Clone, Copy, Debug, Hash, PartialEq};
use ::std::prelude::rust_2021::{Eq, Some, Option};
use ::std::println;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Pair(i32, Option<u8>);

fn main() {
    let a = Pair(1, Some(2));
    println!("{a:?} {}", a == a.clone());
}

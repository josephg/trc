// Macros of the library that are imported by name, where nothing is in scope by itself.
#![no_implicit_prelude]
extern crate std;
use ::std::println;
use ::std::vec as list;
fn main() { let l = list![1, 2]; println!("{:?}", l); }

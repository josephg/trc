// Attributes of the crate say nothing in a module.
#![doc = "x"]
#![doc = "y"]
#![cfg_attr(all(), recursion_limit = "300")]
#![allow(warnings)]
mod a { #![no_std] #![recursion_limit = "1"] pub fn f() -> usize { vec![1].len() } }
macro_rules! count { () => { 0 }; ($a:tt $($t:tt)*) => { 1 + count!($($t)*) }; }
fn main() { println!("{} {}", a::f(), count!(a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a a )); }

// edition: 2018
// `std::panic!` of a value, in a crate that is no_std and names std.
#![no_std]
extern crate std;
use std::prelude::v1::*;
fn main() { let r = std::panic::catch_unwind(|| { std::panic!(123) }); std::println!("{:?}", r.unwrap_err().downcast_ref::<i32>());
 let r = std::panic::catch_unwind(|| { std::panic!(String::from("s")) }); std::println!("{:?}", r.unwrap_err().downcast_ref::<String>()); }

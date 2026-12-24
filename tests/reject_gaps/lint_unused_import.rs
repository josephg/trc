#![deny(unused_imports)]
use std::fmt;
use std::cell::Cell;
fn main() { println!("{}", Cell::new(1).get()); }

#![deny(single_use_lifetimes)]
fn f<'a>(x: &'a u8) -> u8 { *x }
fn main() { f(&1); }

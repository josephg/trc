// E0373
#![allow(warnings)]
fn s3(mut n: u8) -> impl FnMut() { || n += 1 } //~ ERROR
fn main() {}

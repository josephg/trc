// E0373
#![allow(warnings)]
fn r7() -> impl Fn() -> u8 { let n = 1; || n } //~ ERROR
fn main() {}

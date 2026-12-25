// E0597
#![allow(warnings)]
fn r6(n: u8) -> impl Fn() -> u8 { let c = || n; c } //~ ERROR
fn main() {}

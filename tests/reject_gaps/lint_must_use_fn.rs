#![deny(unused_must_use)]
#[must_use] fn f() -> u8 { 1 }
fn main() { f(); }

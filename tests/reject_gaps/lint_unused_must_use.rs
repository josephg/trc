#![deny(unused_must_use)]
fn f() -> Result<(), u8> { Err(1) }
fn main() { f(); }

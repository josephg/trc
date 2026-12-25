#![allow(dead_code)]
trait Base { type A; fn f(&self) -> u8; }
type Not = dyn Base; //~ ERROR
fn main() {}

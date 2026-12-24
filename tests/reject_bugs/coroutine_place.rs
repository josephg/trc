#![feature(coroutines)]
#[coroutine] fn f() {}
fn main() { f(); }

#![feature(coroutines)]
fn main() { let f = || { yield 1; }; f(); }

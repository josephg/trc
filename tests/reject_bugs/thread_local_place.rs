#![feature(thread_local)]
#[thread_local] const A: u32 = 1;
fn main() {}

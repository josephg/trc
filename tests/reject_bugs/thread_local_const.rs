#![feature(thread_local)]
#[thread_local] static A: u32 = 1;
const fn f() -> u32 { A }
fn main() { f(); }

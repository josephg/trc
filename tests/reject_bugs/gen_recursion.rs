// flags: --edition 2024
#![feature(gen_blocks)]
gen fn f(n: u32) -> u32 { yield n; for x in f(n - 1) { yield x; } }
fn main() { f(1).next(); }

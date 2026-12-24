// flags: --edition 2024
#![feature(gen_blocks)]
gen fn f() -> u8 { yield 1; return 2; }
fn main() { f().next(); }

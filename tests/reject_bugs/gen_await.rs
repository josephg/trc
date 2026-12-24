// flags: --edition 2024
#![feature(gen_blocks)]
async fn a() {}
fn main() { let _g = gen { yield 1; a().await; }; }

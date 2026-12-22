#![feature(try_blocks, try_blocks_heterogeneous)] fn f() -> Option<u8> { let x: Option<u8> = try { let c = || { Some(1)?; }; 1 }; x } fn main() { f(); }

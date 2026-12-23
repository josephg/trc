#![feature(try_blocks, try_blocks_heterogeneous)] fn main() { let _x = try { let s: Result<u8, u8> = try { None::<u8>?; 1 }; 1 }; }

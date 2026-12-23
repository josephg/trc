#![feature(try_blocks, try_blocks_heterogeneous)] fn main() { let _x: Result<u8, u8> = try { Err(3u16)?; 1 }; }

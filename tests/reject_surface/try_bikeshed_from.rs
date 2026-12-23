#![feature(try_blocks, try_blocks_heterogeneous)] fn main() { let _x = try bikeshed Result<u8, u8> { Err(3u16)?; 1 }; }

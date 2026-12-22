#![feature(try_blocks, try_blocks_heterogeneous)] fn main() { let _x: Option<u8> = try { Err::<(), u8>(3)?; 1 }; }

#![feature(try_blocks, try_blocks_heterogeneous)] fn main() { let _x: Option<u8> = 'a: try { break 'a None; }; }

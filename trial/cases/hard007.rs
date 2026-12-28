use lab::*; fn main() { let x = Default::default(); let y = x; let z = x; let _: (u32, u32) = (y, z); show!(y, z); }

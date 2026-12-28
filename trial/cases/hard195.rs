use lab::*; fn main() { show!(late(2)); const K: u8 = 3; struct P { x: u8 } fn late(n: u8) -> u8 { n * K } let p = P { x: K }; show!(p.x); }

use lab::*; fn main() { let x = 1u8; let x = (x, x + 1); { let x = "in"; show!(x); } let x = x.1; show!(x); }

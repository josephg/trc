use lab::*; fn main() { let mut x = 1; let y = x + { x = 10; x }; show!(y, x); }

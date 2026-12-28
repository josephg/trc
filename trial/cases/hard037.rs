use lab::*; fn main() { let mut x = 1; let y = x + if x == 1 { x = 10; 1 } else { 1 }; show!(y, x); }

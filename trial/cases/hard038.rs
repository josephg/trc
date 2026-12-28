use lab::*; fn main() { let mut x = 1; x += { x = 10; 1 }; show!(x); }

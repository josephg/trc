use lab::*; fn main() { let mut x = 1; let y = x + { x += 1; x + { x += 1; x } } * x; show!(y, x); }

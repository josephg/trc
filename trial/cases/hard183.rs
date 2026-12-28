use lab::*; fn main() { let mut x = 5; { x += 1 } - 1; if x > 2 { x += 1 } -x; show!(x); }

use lab::*; fn main() { let n = 3; let x = 1 + match n { 3 => 10, _ => 0 } * 2; show!(x); }

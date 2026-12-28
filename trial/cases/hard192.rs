use lab::*; fn main() { let mut a = 10; let mut b = 0; while { a -= 1; a > 5 } { b += a; } show!(a, b); }

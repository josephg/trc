static mut M: i32 = 1; const fn g() { unsafe { M = 2; } } const A: () = g(); fn main() { let _ = A; }

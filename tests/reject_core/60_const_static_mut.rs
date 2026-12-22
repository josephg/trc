static mut M: i32 = 1; const fn g() -> i32 { unsafe { M } } const A: i32 = g(); fn main() { let _ = A; }

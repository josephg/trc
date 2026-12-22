extern "C" { fn abs(x: i32) -> i32; } const A: i32 = unsafe { abs(-1) }; fn main() { let _ = A; }

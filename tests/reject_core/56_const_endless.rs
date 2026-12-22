const fn g() -> i32 { loop {} } const A: i32 = g(); fn main() { let _ = A; }

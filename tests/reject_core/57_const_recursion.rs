const fn g(n: i32) -> i32 { g(n + 1) } const A: i32 = g(0); fn main() { let _ = A; }

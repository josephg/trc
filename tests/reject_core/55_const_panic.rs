const fn g(n: i32) -> i32 { if n == 3 { panic!("no") } n } const A: i32 = g(3); fn main() { let _ = A; }

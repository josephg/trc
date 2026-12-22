const fn g(f: fn() -> i32) -> i32 { f() } fn main() { g(|| 1); }

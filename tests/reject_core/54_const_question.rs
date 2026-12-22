const fn g(n: Option<i32>) -> Option<i32> { Some(n? + 1) } fn main() { g(None); }

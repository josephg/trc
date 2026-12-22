trait F { fn b(&self) -> impl Copy; } fn g<T: F>(t: T) -> i32 { t.b() } fn main() {}

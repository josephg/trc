const fn f(a: &[i32], i: usize) -> i32 { a[i] } const A: i32 = f(&[1], 1); fn main() { let _ = A; }

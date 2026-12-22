const fn f(a: &[i32]) -> &[i32] { &a[1..] } fn main() { f(&[1]); }

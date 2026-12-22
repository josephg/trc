#[derive(Clone)] struct S(i32); const fn f(a: &S) -> S { a.clone() } fn main() { f(&S(1)); }

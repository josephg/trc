#[derive(PartialEq)] struct S(i32); const fn f(a: &S, b: &S) -> bool { *a == *b } fn main() { f(&S(1), &S(2)); }

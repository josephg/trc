struct S; impl S { fn m(&self) -> i32 { 1 } } const A: i32 = S.m(); fn main() { let _ = A; }

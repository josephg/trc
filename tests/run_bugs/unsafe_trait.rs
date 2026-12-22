unsafe trait T { fn f(&self) -> i32; } struct S; unsafe impl T for S { fn f(&self) -> i32 { 3 } } fn main() { assert!(S.f() == 3); }

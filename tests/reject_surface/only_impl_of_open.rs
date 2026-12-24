trait T { fn new() -> Self; } struct S; impl T for S { fn new() -> S { S } } fn g<X: T>() -> u8 { X::new(); 1 } fn main() { g(); }

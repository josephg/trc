// rustc: error[E0107]: associated function takes 0 generic arguments but 1 generic argument was supplied
struct S; impl S { fn f() -> u8 { 3 } fn g(&self) {} } fn main() { S::f::<u8>(); }

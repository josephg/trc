// rustc: error[E0107]: function takes 0 generic arguments but 1 generic argument was supplied
fn f() -> u8 { 3 } fn main() { f::<u8>(); }

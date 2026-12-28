use lab::*; fn main() { { let f = || 3; show!(f()); fn f() -> i32 { 2 } } }

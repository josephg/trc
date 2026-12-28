use lab::*; fn main() { let f = || 1; { show!(f()); fn f() -> i32 { 2 } } let _ = f(); }

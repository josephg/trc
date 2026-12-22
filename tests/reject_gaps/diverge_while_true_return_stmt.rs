// rustc: error[E0308]: mismatched types
fn f() -> i32 { while true { return 2; }; }

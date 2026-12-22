// rustc: error[E0308]: mismatched types
fn f() -> i32 { if true { return 2; }; }

// rustc: error[E0308]: mismatched types
fn f() -> i32 { for i in 0..5 { return i; } }

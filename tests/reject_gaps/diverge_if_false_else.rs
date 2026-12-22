// rustc: error[E0308]: mismatched types
fn f() -> i32 { if false { } else { return 2; } }

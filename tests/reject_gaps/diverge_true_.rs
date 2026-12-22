// rustc: error[E0308]: mismatched types
fn f() -> i32 { true && return 2; }

// rustc: error[E0308]: mismatched types
fn f(c: bool) -> u8 { loop { if true { return 1; } break; }; }

// rustc: error[E0308]: mismatched types
fn f(c: bool) -> u8 { return 1; loop { break; }; while c {} }

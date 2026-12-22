// rustc: error[E0308]: mismatched types
fn f(c: bool) -> u8 { if c { } else if { return 2 } { } else { }; }

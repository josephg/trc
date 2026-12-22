// rustc: error[E0308]: mismatched types
fn f() -> (u8, u16) { (return (1, 2), true) }

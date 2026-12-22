// rustc: error[E0425]: cannot find function `foo` in this scope
fn f() -> (u8, u16) { (return (1, 2), foo()) }

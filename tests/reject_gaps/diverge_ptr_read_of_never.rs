// rustc: error[E0599]: no method named `read` found for type `!` in the current scope
fn f() -> i8 { let x = unsafe { { return 2 }.read() }; 1 }

fn a(x: *const !) -> ! { unsafe { let _ = *x; } } //~ ERROR E0308
fn b(x: *const !) -> ! { unsafe { let _: () = *x; panic!() } } //~ ERROR E0308
fn c(x: *const !) -> ! { unsafe { match *x { _ => {} }; } } //~ ERROR E0308
fn d(x: *const !) -> ! { unsafe { let _y = &raw const *x; } } //~ ERROR E0308
fn main() {}

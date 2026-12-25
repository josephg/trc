// E0597
#![allow(warnings)]
fn f33() { let m = std::cell::RefCell::new(Some(1)); if let Ok(_) = m.try_borrow() { } } //~ ERROR
fn main() {}

// E0597
#![allow(warnings)]
fn f20() { use std::cell::RefCell; fn g() -> usize { let x = RefCell::new(vec![1]); x.borrow().len() } g(); } //~ ERROR
fn main() {}

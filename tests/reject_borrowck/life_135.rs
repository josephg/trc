// E0521
#![allow(warnings)]
fn h(f: &dyn Fn(&u8)) {}
fn f() { let mut v: std::cell::RefCell<Vec<&u8>> = Default::default(); h(&|x| v.borrow_mut().push(x)); } //~ ERROR
fn main() {}

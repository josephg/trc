// E0597
#![allow(warnings)]
fn f30() { let mut s = std::cell::RefCell::new(vec![1]); match s.borrow().first() { Some(_) => { s = Default::default(); } None => {} } } //~ ERROR
fn main() {}

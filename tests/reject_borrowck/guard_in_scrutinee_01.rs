// E0505
#![allow(warnings)]
use std::cell::{RefCell, Ref}; use std::sync::Mutex;
pub fn eat<T>(_: T) {}
fn k(s: RefCell<String>) { let r = s.borrow(); eat(s); async { }; } //~ ERROR
fn main() {}

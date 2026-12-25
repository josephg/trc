// E0505
#![allow(warnings)]
use std::cell::{RefCell, Ref}; use std::sync::Mutex;
pub fn eat<T>(_: T) {}
fn s(s: RefCell<Option<u8>>) { match *s.borrow() { Some(_) => { eat(s) } None => {} } || 1; } //~ ERROR
fn main() {}

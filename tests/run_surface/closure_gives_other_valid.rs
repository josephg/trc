#![allow(warnings)]
pub fn foo(_: impl FnOnce(&u32) -> &u32) {} pub fn foo2<F: for<'z> FnOnce(&'z isize) -> &'z isize>(_: F) {} pub fn foo3(_: impl Fn(&u32, &u32) -> u8) {} pub fn it<I: Iterator<Item = u8>>(i: I) {}
fn e() { let x = 2; let c = |a: &u32| -> &u32 { &x }; }
fn f(v: &mut Vec<String>) { v.sort_by_key(|s| s.len()); let mut w = vec![1, 2]; w.sort_by_key(|x| *x); }
fn h(v: &Vec<String>) -> Option<&String> { let n = 3; v.iter().max_by_key(|s| s.len() + n) }
fn main() {}

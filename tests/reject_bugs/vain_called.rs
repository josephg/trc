#![allow(trivial_bounds)]
fn f<'a>(_: &'a String) where &'a mut String: Copy {}
fn main() { f(&String::new()); }

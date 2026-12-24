#![allow(trivial_bounds)]
trait T {}
fn f<'a>(_: &'a String) where &'a String: T {}
fn main() { f(&String::new()); }

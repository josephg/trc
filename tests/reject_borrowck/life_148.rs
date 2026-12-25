// lifetimes
#![allow(warnings)]
trait Tr {}
fn f<'a>(a: &'a (dyn Tr + 'a)) -> *const (dyn Tr + 'static) { a as *const _ } //~ ERROR
fn main() {}

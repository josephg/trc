// lifetimes
#![allow(warnings)]
trait Tr {}
fn f<'a>(a: *mut (dyn Tr + 'a)) -> *mut (dyn Tr + 'static) { a as _ } //~ ERROR
fn main() {}

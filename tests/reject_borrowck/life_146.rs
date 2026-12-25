// lifetimes
#![allow(warnings)]
trait Tr {}
fn f<'a, 'b>(a: *mut (dyn Tr + 'a)) -> *mut (dyn Tr + 'b) { a as *mut (dyn Tr + 'b) } //~ ERROR
fn main() {}

// lifetimes
#![allow(warnings)]
trait Tr<'a> {}
fn f<'a, 'b>(a: *mut dyn Tr<'a>) -> *mut dyn Tr<'b> { a as _ } //~ ERROR
fn main() {}

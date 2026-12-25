// lifetimes
#![allow(warnings)]
trait U<'a> {}
fn f(x: &dyn for<'a> U<'a>, y: &u8) -> &'static u8 { y } //~ ERROR
fn main() {}

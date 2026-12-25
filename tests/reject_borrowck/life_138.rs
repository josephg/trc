// lifetimes
#![allow(warnings)]
trait T {}
fn g<'a>(x: &'a mut Box<dyn T + 'static>) -> &'a mut Box<dyn T + 'a> { x } //~ ERROR
fn main() {}

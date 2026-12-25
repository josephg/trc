// lifetimes
#![allow(warnings)]
trait A {}
fn h(x: &dyn A) -> &(dyn A + 'static) { x } //~ ERROR
fn main() {}

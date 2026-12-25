// E0310
#![allow(warnings)]
trait U {
fn go(self) where Self: Sized { n(self) } } //~ ERROR
fn n<F: 'static>(f: F) {}
fn main() {}

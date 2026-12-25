// E0521
#![allow(warnings)]
trait S {
fn q(&self) {} }
impl dyn S {
fn is(&self) -> bool { true } }
fn f(x: &(dyn S + Send)) -> bool { <dyn S>::is(x) } //~ ERROR
fn main() {}

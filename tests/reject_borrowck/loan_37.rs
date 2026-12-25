// E0597
#![allow(warnings)]
fn f37() { fn g<T: 'static>(_: T) {} let x = 1; g(&x); } //~ ERROR
fn main() {}

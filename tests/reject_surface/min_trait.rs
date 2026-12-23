// a trait that may ask for a lifetime
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait S {}
trait X { fn f(); }
impl<T> X for T { default fn f() {} }
impl<T: S> X for T { fn f() {} }
fn main() {}

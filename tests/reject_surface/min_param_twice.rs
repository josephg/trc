// the same type twice
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait X { fn f(); }
impl<T> X for T { default fn f() {} }
impl<T> X for (T, T) { fn f() {} }
fn main() {}

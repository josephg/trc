// the same lifetime twice
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait X { fn f(); }
impl<T> X for T { default fn f() {} }
impl<'a> X for (&'a u8, &'a u8) { fn f() {} }
fn main() {}

// only for `'static`
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait X { fn f(); }
impl<T> X for &'_ T { default fn f() {} }
impl X for &'static u8 { fn f() {} }
fn main() {}

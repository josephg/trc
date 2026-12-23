// the same length twice
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait X { fn f(); }
impl<T> X for T { default fn f() {} }
impl<const N: usize> X for ([u8; N], [u8; N]) { fn f() {} }
fn main() {}

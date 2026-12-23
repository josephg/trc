// nothing is specialized
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait X { fn f(); }
impl<T> X for T { fn f() {} }
impl X for usize {}
fn main() {}

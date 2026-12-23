// a supertrait of a marker
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait H { fn h(&self); }
#[unsafe(rustc_allow_lifetime_dependent_specialization)] trait M: H {}
trait X { fn f(); }
impl<T> X for T { default fn f() {} }
impl<T: M> X for T { fn f() {} }
fn main() {}

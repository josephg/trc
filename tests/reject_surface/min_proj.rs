// an associated type
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
trait Id { type This; }
impl<T> Id for T { type This = T; }
trait X { fn f(); }
impl<T: Id> X for T { default fn f() {} }
impl<I, V: Id<This = (I,)>> X for V { fn f() {} }
fn main() {}

// impls of a trait to specialize on must hold for all lifetimes themselves
#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
#[rustc_specialization_trait] trait S { fn f(); }
impl<T> S for (T, T) { fn f() {} }
fn main() {}

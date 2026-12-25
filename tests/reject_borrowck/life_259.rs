// lifetimes
#![allow(warnings)]
pub trait Foo {}
impl<T: Fn(&())> Foo for T {}
fn baz<T: Foo>(_: T) {}
fn f() { baz(|_| ()); } //~ ERROR
fn main() {}

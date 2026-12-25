// E0310
#![allow(warnings)]
trait B {} trait R { type Item;
fn g(&self) where Self::Item: B { s::<Self::Item>() } } //~ ERROR
fn s<T: 'static>() {}
fn main() {}

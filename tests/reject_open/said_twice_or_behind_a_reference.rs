// edition: 2021
use std::fmt::Debug;
trait Bar { fn f(self); } impl Bar for i32 { fn f(self) {} }
fn a(b: Box<dyn Bar>) { b.f(); } //~ ERROR E0161
type F = dyn Iterator<Item = u32, Item = u32>; //~ ERROR E0719
fn b<T: Iterator<Item = u8, Item = u8>>(_: T) {} //~ ERROR E0719
struct Foo<X = Box<Self>>(X); //~ ERROR E0735
struct Bad<T: ?Sized + ?Sized> { inner: T } //~ ERROR E0203
fn c(_: &dyn Debug + Send) {} //~ ERROR ambiguous `+` in a type
fn d() -> &'static dyn Debug + Send { &1 } //~ ERROR ambiguous `+` in a type
fn main() { let _: &'static mut dyn Debug + Send; } //~ ERROR ambiguous `+` in a type

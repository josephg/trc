// Where a tuple or struct may end in something without a size.
mod m0 { fn a<S: ?Sized>(_: &(u8, S), _: Box<(u8, S)>, _: *const (u8, (u8, S)), _: fn(&(u8, S))) {} }
mod m1 { trait T { fn a<S: ?Sized>(&self, _: &(u8, S), _: Box<(u8, S)>); fn b(_: &(u8, Self)); fn c<S: ?Sized>(_: (u8, S)); } }
mod m2 { struct W<S: ?Sized>(u8, S); fn a<S: ?Sized + Clone>(x: W<S>) -> (u8, S) { (x.0, x.1) } }
mod m3 { use std::ops::Deref; fn a<S: Deref>(_: &(u8, S::Target)) where S::Target: Sized {} fn b<S: Deref<Target: Copy>>(x: &S) -> (u8, S::Target) { (1, **x) } }
mod m4 { struct W<S: ?Sized>(u8, S); trait R { type O: ?Sized; } impl<S: ?Sized> R for W<S> { type O = (u8, S); } fn f<X: R<O = u8> + ?Sized>() -> X::O { 1 } }
fn main() { println!("ok"); }

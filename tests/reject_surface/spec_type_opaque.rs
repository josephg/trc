#![feature(specialization)]
#![allow(incomplete_features)]
trait T { type O; }
impl<X> T for X { default type O = u8; }
fn f<X>() -> <X as T>::O { 3u8 }
fn main() {}

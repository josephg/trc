#![feature(specialization)]
#![allow(incomplete_features)]
trait T { type O; }
impl<X> T for X { type O = u8; }
impl T for u8 { type O = bool; }
fn main() {}

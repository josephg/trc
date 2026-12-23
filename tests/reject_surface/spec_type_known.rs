#![feature(specialization)]
#![allow(incomplete_features)]
trait T { type O; }
impl<X> T for X { default type O = u8; }
impl T for u8 { type O = bool; }
fn main() { let _x: <u8 as T>::O = 3u8; }

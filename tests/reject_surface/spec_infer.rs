#![feature(specialization)]
#![allow(incomplete_features)]
// The variable is a `u8` as soon as the special impl is taken.
trait T { fn f(&self) -> u32; }
impl<X> T for X { default fn f(&self) -> u32 { 1 } }
impl T for u8 { fn f(&self) -> u32 { 2 } }
fn main() { let x = 5; assert!(x.f() == 1); let _y: i32 = x; }

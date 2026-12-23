// E0658: `min_specialization` is for fns only
#![feature(min_specialization)]
trait T { type A; }
impl<X> T for X { default type A = u8; }
fn main() {}

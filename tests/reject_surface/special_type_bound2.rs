#![feature(specialization)]
trait A { type D: Iterator<Item = u8>; }
impl<T> A for T { default type D = std::ops::Range<u16>; }
fn main() {}

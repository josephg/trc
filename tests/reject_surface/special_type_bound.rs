#![feature(specialization)]
trait B {}
trait A { type D: B; }
impl<T> A for T { default type D = (); }
fn main() {}

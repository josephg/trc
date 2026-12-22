// E0277
#![feature(unsize)]
use std::marker::Unsize; fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} trait A {} trait B: A {} fn main() { g::<dyn A, dyn B>(); }

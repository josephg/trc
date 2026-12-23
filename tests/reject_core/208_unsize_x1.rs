// E0277
#![feature(unsize)]
use std::marker::Unsize; fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} trait A {} fn main() { g::<u8, dyn A>(); }

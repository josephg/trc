// E0271
#![feature(unsize)]
use std::marker::Unsize; fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} trait A { type T; } impl A for u8 { type T = u16; } fn main() { g::<u8, dyn A<T = u8>>(); }

// E0277
#![feature(unsize)]
use std::marker::Unsize; struct F<X, T: ?Sized>(X, T); fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} fn main() { g::<F<u8, [u8; 2]>, F<u16, [u8]>>(); }

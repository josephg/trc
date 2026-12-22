// E0277
#![feature(unsize)]
use std::marker::Unsize; fn g<P: ?Sized + Unsize<Q>, Q: ?Sized>() {} fn main() { g::<[u8; 2], [u16]>(); }

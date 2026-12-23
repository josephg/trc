fn main() { let p: Pin<Box<N>> = Box::pin(N(1)); let x = *p; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

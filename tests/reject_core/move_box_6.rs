fn f(r: &mut Box<Q>) -> N { r.0 } fn main() {}
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

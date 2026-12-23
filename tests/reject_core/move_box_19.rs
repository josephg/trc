fn main() { let b = Box::new(R(D(1), D(2))); let c = &b; let R(x, y) = **c; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

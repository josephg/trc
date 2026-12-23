fn main() { let mut b = Box::new(N(1)); let r: &mut Box<N> = &mut b; let x = **r; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

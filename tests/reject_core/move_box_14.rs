fn main() { let b = Box::new(D(1)); let x = *b; let y = *b; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

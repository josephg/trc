fn main() { let b: Box<[D; 2]> = Box::new([D(1), D(2)]); let x = b[0]; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

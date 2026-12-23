fn main() { let v = [Box::new(N(1))]; let i = 0; let x = *v[i]; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);

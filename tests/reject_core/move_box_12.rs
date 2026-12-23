fn main() { let p = My(Box::new(N(1))); let x = *p; }
use std::{ops::Deref, pin::Pin}; struct N(u8); struct D(i32); impl Drop for D { fn drop(&mut self) {} } struct Q(N, N); struct R(D, D);
struct My(Box<N>); impl Deref for My { type Target = N; fn deref(&self) -> &N { &self.0 } }

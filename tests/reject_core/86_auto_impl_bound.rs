// E0277
use std::cell::*; use std::marker::*; use std::panic::*; fn s<T: Send>() {} fn y<T: Sync>() {} fn u<T: Unpin>() {} fn w<T: UnwindSafe>() {} fn v<T: Send>(_: T) {} struct A<T>(T); unsafe impl<T: Copy> Send for A<T> {} fn main() { struct N; s::<A<N>>(); }

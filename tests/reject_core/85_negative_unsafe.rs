// E0198
use std::cell::*; use std::marker::*; use std::panic::*; fn s<T: Send>() {} fn y<T: Sync>() {} fn u<T: Unpin>() {} fn w<T: UnwindSafe>() {} fn v<T: Send>(_: T) {} struct A; unsafe impl !Send for A {} fn main() {}

use std::future::Future;
fn m<F: Future>(_: impl FnMut() -> F) {}
fn main() { let mut n = 1; m(async || n += 1); }

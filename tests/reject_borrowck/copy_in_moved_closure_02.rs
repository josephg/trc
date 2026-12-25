// E0373
use std::thread;
fn f(n: usize) { thread::scope(|s| { let l = n + 1; s.spawn(|| { let f = &l; *f }); }); } //~ ERROR
fn main() {}

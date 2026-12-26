// E0373
use std::thread;
fn g(n: usize) { thread::scope(|s| { let l = n + 1; s.spawn(|| { let f = move || l; f() }); }); } //~ ERROR
fn main() {}

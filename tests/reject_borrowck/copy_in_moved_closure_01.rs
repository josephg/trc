// E0373
use std::thread;
fn c(n: usize) { thread::scope(|s| { let l = n + 1; s.spawn(|| { let r = (|| { let f = |x: usize| x < l; f(1) })(); r }); }); } //~ ERROR
fn main() {}

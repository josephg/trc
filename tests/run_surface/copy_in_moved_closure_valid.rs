use std::thread;
fn a(n: usize) { let l = n + 1; thread::scope(|s| { for i in 0..3 { s.spawn(move || { let r = (|| { let f = |x: usize| (x < l).then_some(x + i); f(1) })(); r }); } }); }
fn b(n: usize) { thread::scope(|s| { let l = n + 1; let _v: Vec<_> = (0..3).map(|i| { s.spawn({ move || { let r = (|| { let f = |x: usize| (x < l).then_some(x + i); f(1) })(); r } }) }).collect(); }); }
fn d(n: usize) { thread::scope(|s| { let l = n + 1; s.spawn(move || { let f = |x: usize| x < l; f(1) }); }); }
fn e(n: usize) { thread::scope(|s| { let l = n + 1; s.spawn(move || { let f = &l; *f }); }); }
fn main() {}

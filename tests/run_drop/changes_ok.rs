// Changes that the borrow checker has to accept.
#![allow(static_mut_refs)]
struct P { a: i32, v: Vec<i32> }
fn id<T>(t: T) -> T { t }
static mut M: i32 = 1;
fn late_ok() { let x; if id(true) { x = 1; } else { x = 2; } id(x); let y; loop { y = 1; break; } id(y); loop { let z; z = 1; id(z); if id(true) { break; } } }
fn mutref_ok() { let mut x = 1; let r = &mut x; *r = 2; let s = &mut *r; *s = 3; let b = |q: &mut i32| *q += 1; b(r); let mut c = || *r += 1; c(); }
fn param_ok() { fn f(mut a: i32, b: &mut i32, (mut c, _d): (i32, i32)) { a += 1; *b += a; c += 1; id(c); } let mut x = 1; f(1, &mut x, (1, 2)); }
fn pattern_ok() { let mut p = P { a: 1, v: vec![] }; match &mut p { P { a, v } => { *a = 1; v.push(1); } } let P { ref mut a, .. } = p; *a = 2; if let Some(x) = p.v.iter_mut().next() { *x = 1; } for x in &mut p.v { *x += 1; } for mut x in [1, 2] { x += 1; id(x); } }
fn raw_ok() { let mut x = 1; let r = &raw mut x; unsafe { *r = 2; let t = &mut *r; *t = 1; } }
fn stat_ok() { unsafe { M = 2; let p = &raw mut M; *p = 3; } }
fn main() { late_ok(); mutref_ok(); param_ok(); pattern_ok(); raw_ok(); stat_ok(); println!("done"); }

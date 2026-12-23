// Async blocks and the futures of async fns capture what their unreachable code uses.
#![allow(warnings)]
use std::future::Future; use std::pin::pin; use std::task::{Context, Poll, Waker};
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } } }
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
struct P { a: D, b: D }
fn p() -> P { P { a: D(8), b: D(9) } }
fn t1() { let v = P { a: D(1), b: D(2) }; { let f = async move { return p(); v }; let _r = run(f); print!("called "); } print!("t1 "); }
fn t2() { let v = P { a: D(1), b: D(2) }; { let f = async { if true { return p(); } else { return p(); } v }; let _r = run(f); print!("called "); } print!("t2 "); }
fn t3() { let v = P { a: D(1), b: D(2) }; { let f = async { return D(3); v.b }; let _r = run(f); print!("called "); } print!("t3 "); }
fn t4() { let v = P { a: D(1), b: D(2) }; { let f = async move { return 1; let w = &v; 2 }; let _r = run(f); print!("called "); } print!("t4 "); }
fn t5() { let v = P { a: D(1), b: D(2) }; { let f = async { return 1; let w = v; 2 }; let _r = run(f); print!("called "); } print!("t5 "); }
fn t6() { let v = P { a: D(1), b: D(2) }; { let f = async { return 1; let P { a, .. } = v; 2 }; let _r = run(f); print!("called "); } print!("t6 "); }
fn t7() { let v = P { a: D(1), b: D(2) }; { let f = async { return 1; async { v }.await; 2 }; let _r = run(f); print!("called "); } print!("t7 "); }
fn t8() { let v = P { a: D(1), b: D(2) }; { let f = || { return 1; (|| v)(); 2 }; let _r = f(); print!("called "); } print!("t8 "); }
fn t9() { let v = P { a: D(1), b: D(2) }; { let f = || { return Some(1); { let w; w = v; } None }; let _r = f(); print!("called "); } print!("t9 "); }
fn t10() { let v = P { a: D(1), b: D(2) }; { let f = || -> Option<P> { return None; Some(v) }; let _r = f(); print!("called "); } print!("t10 "); }
fn t11() { let (v, n) = (P { a: D(1), b: D(2) }, 3); { let f = || -> P { return p(); if n > 2 { v } else { p() } }; let _r = f(); print!("called "); } print!("t11 "); }
fn t12() { let v = P { a: D(1), b: D(2) }; { let f = || -> P { loop { return p(); break v; } }; let _r = f(); print!("called "); } print!("t12 "); }
fn t13() { let v = P { a: D(1), b: D(2) }; { let f = || -> P { return p(); return v; }; let _r = f(); print!("called "); } print!("t13 "); }
fn t14() { let v = P { a: D(1), b: D(2) }; { let f = || -> P { return p(); match 1 { 1 => v, _ => p() } }; let _r = f(); print!("called "); } print!("t14 "); }
fn t15() { let v = P { a: D(1), b: D(2) }; { let f = || { return 1; v; 2 }; let _r = f(); print!("called "); } print!("t15 "); }
fn t16() { let v = [D(1), D(2)]; { let f = || { return 1; for x in v { } 2 }; let _r = f(); print!("called "); } print!("t16 "); }
fn t17() { let v = P { a: D(1), b: D(2) }; { let f = || { return 1; let _ = v; 2 }; let _r = f(); print!("called "); } print!("t17 "); }
fn t18() { let v = P { a: D(1), b: D(2) }; { let f = || { return 1; let _ = v.a.0; let w = P { a: D(5), ..v }; 2 }; let _r = f(); print!("called "); } print!("t18 "); }
fn main() { t1(); println!(); t2(); println!(); t3(); println!(); t4(); println!(); t5(); println!(); t6(); println!(); t7(); println!(); t8(); println!(); t9(); println!(); t10(); println!(); t11(); println!(); t12(); println!(); t13(); println!(); t14(); println!(); t15(); println!(); t16(); println!(); t17(); println!(); t18(); println!(); }

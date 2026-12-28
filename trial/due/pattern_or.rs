// From dropfuzz --unwind, seed 6, made small: two alternatives with a variable each, in a closure that may move what it holds.
use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) }
struct P { a: D, b: D } enum E { A(D), B(P, i32) } fn once<T>(f: impl FnOnce() -> T) -> T { f() }
fn f(e: E, k: u8) -> D { match E::B(P { a: mk(2), b: D(50) }, 1) { E::B(v, _) => once(|| -> D { match e { E::B(P { b: mut w, .. }, 1..=50) | E::B(P { a: mut w, .. }, _) => { if k > 1 { v; } } mut x => {} } mk(53) }), y => mk(4) } }
fn plain(e: E, k: u8) -> u8 { match e { E::B(P { b: mut w, .. }, 1..=50) | E::B(P { a: mut w, .. }, _) => { if k > 1 { w = mk(7); } w.0 } mut x => 0 } }
fn b(n: i32) -> E { E::B(P { a: mk(11), b: mk(12) }, n) }
fn main() { for k in 1..3 { show!(f(E::A(mk(23)), k).0); show!(f(b(3), k).0); show!(f(b(70), k).0); show!(plain(b(3), k), plain(b(70), k), plain(E::A(mk(9)), k)); } }

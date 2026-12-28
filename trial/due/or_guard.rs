// From dropfuzz --unwind, seed 6: an or-pattern whose guard is there several times, and panics.
use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) }
struct P { a: D, b: D } enum E { A(D), B(P, u8), C }
fn two(e: E, k: u8) -> u8 { match e { E::B(P { a: v, .. }, 1..=5) | E::B(P { b: v, .. }, _) if mk(9).0 > k => v.0, E::A(v) => v.0 + 100, _ => 0 } }
fn three(e: E, k: u8) -> u8 { match e { E::B(P { b: mut v, .. }, 1..=5) | E::A(mut v) | E::B(P { a: mut v, .. }, _) if mk(9).0 > k => { v = mk(8); v.0 } E::A(ref r) => r.0, E::B(p, _) => p.a.0 + 50, _ => 0 } }
fn fresh(k: u8) -> u8 { match E::A(mk(3)) { E::B(P { b: mut v, .. }, 1..=5) | E::A(mut v) | E::B(P { a: mut v, .. }, _) if mk(9).0 > k => { v = mk(8); v.0 } E::A(ref r) => r.0, _ => 0 } }
fn once<T>(f: impl FnOnce() -> T) -> T { f() }
fn held(p: P, k: u8) -> u8 { once(|| match E::A(mk(3)) { E::B(P { b: mut v, .. }, 1..=5) | E::A(mut v) | E::B(P { a: mut v, .. }, _) if mk(9).0 > k => { v = p.b; v.0 } E::A(ref r) => { drop(p.a); r.0 } _ => 0 }) }
fn given(p: P, e: E, k: u8) -> u8 { once(|| match e { E::B(P { b: mut v, .. }, 1..=5) | E::A(mut v) | E::B(P { a: mut v, .. }, _) if mk(9).0 > k => { v = p.b; v.0 } E::A(ref r) => { let _z = p.a; r.0 } E::B(mut v, _) if k == 21 => { v = P { a: mk(5), b: mk(6) }; v.a.0 } mut v => { let _w = mk(7); 1 } }) }
fn b(n: u8) -> E { E::B(P { a: mk(1), b: mk(2) }, n) }
fn main() {
    for k in [0, 20] { show!(two(b(3), k), two(b(7), k), two(E::A(mk(4)), k), two(E::C, k)); }
    for k in [0, 20] { show!(three(b(3), k), three(b(7), k), three(E::A(mk(4)), k), three(E::C, k)); }
    for k in [0, 20] { show!(fresh(k)); }
    for k in [0, 20] { show!(held(P { a: mk(11), b: mk(12) }, k)); }
    for k in [0, 20, 21] { for n in [3, 7] { show!(given(P { a: mk(11), b: mk(12) }, b(n), k)); } show!(given(P { a: mk(11), b: mk(12) }, E::A(mk(13)), k)); }
}

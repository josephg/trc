use lab::*; struct D(u8);
impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> u8 { self.0 } fn set(&mut self, n: u8) -> u8 { self.0 = n; n } fn eat(self) -> u8 { show!("eat"); tick(); self.0 } }
fn mk(n: u8) -> D { tick(); D(n) }
struct P { a: D, b: u8, c: D }
enum E { A(D), B(u8, bool), C }
trait Size { fn size(&self) -> u8; fn more(&self) -> u8 { self.size() % 100 + 1 } }
impl Size for D { fn size(&self) -> u8 { self.0 } }
impl Size for u8 { fn size(&self) -> u8 { *self % 50 } fn more(&self) -> u8 { 3 } }
impl<T: Size> Size for Option<T> { fn size(&self) -> u8 { match self { Some(x) => x.size(), None => 0 } } }
fn size<T: Size>(t: T) -> u8 { tick(); t.more() }
fn p<T: Show>(t: T) -> T { show!(t); tick(); t }
fn pick<T>(b: bool, x: T, y: T) -> T { tick(); if b { x } else { y } }
fn app<A, B>(f: impl Fn(A) -> B, a: A) -> B { tick(); f(a) }
fn risk(n: u8) -> u8 { show!("risk"); tick(); n % 9 + 247 }
fn once<A>(f: impl FnOnce() -> A) -> A { f() }
fn f0(a0: E, a1: &'static str, a2: P) -> Vec<usize> {
    ({ let mut v1: Vec<usize> = Vec::new(); v1.push(a1.len()); v1 })
}
fn f1(a0: E, a1: u8, a2: &'static str) -> D {
    let mut v6: D = pick(pick(true, true, true), mk(3u8), (P { a: D(2), b: 2, c: D(12) }).c);
    mk(v6.set(v6.get() % 9 + 4u8))
}
fn f2(a0: i32) -> u8 {
    let mut v11: u8 = ({ show!(false); 2u8 });
    v11
}
fn f3() -> u8 {
    (match Some(5u8) { Some(v12) => 6u8, None => 7u8 })
}
fn f4(a0: u8) -> u8 {
    ((({ if false { return 2u8; } 0u8 }) + 8u8) % 60)
}
fn f5() -> Option<bool> {
    Some((match Some(D(4)) { Some(v13) => false, None => false }))
}
fn main() {
    show!("f0"); let _ = f0((match Some(E::A(D(6))) { Some(v2) => E::C, None => E::B(7, true) }), "yy", P { a: D(8), b: 8, c: D(18) });
    show!("f0"); let _ = f0((match E::A(D(3)) { E::A(v3) => E::B(7, true), E::B(v4, v5) if v5 => E::C, _ => E::B(1, false) }), "x", P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0(E::A(D(1)), pick(true, "yy", ""), P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0(E::B(8u8, false), "", P { a: D(2), b: 2, c: D(12) });
    show!("f1"); let _ = f1((match E::A(D(0)) { E::A(v7) => E::B(1, false), E::B(v8, v9) if v9 => E::B(1, false), _ => E::A(D(3)) }), 4u8, "x");
    show!("f1"); let _ = f1(pick(false, E::C, E::B(1, false)), 1u8, "x");
    show!("f1"); let _ = f1(E::A(D(3)), 3u8, "x");
    show!("f1"); let _ = f1(E::C, (match Some(E::A(D(6))) { Some(v10) => 4u8, None => 1u8 }), "x");
    show!("f2"); let _ = f2(7);
    show!("f2"); let _ = f2(p(1));
    show!("f2"); let _ = f2(2);
    show!("f2"); let _ = f2(((7usize) as i32));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((P { a: D(2), b: 2, c: D(12) }).b);
    show!("f4"); let _ = f4(((0u8 + 7u8) % 60));
    show!("f4"); let _ = f4(((7u8 + 8u8) % 60));
    show!("f4"); let _ = f4((if false { 6u8 } else { let _ = D(5); 8u8 }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

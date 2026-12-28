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
fn f0() -> (u8, i32) {
    if let Some(v3) = ({ if let Some(v1) = pick(pick(true, false, false), None::<u8>, Some(0u8)) { if true { return (5u8, 7); }
    let v2: u8 = 2u8; } Some(D(4)) }) { if true { if false { let v4: D = v3; } else { let _ = E::B(4, false); } } }
    (5u8, 4)
}
fn f1(a0: bool, a1: E) -> D {
    if let Some(v5) = pick(a0, Some(D(5)), Some(D(8))) { let mut v6: Option<usize> = Some(0usize);
    let mut v7: usize = 8usize; }
    D(5)
}
fn f2(a0: Option<u8>) -> u8 {
    size(D(2))
}
fn f3(a0: D, a1: u8) -> usize {
    0usize
}
fn f4(a0: E, a1: D) -> &'static str {
    app(|_| "yy", 4u8)
}
fn f5(a0: bool) -> E {
    E::A(D(8u8))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(true, E::A(D(3)));
    show!("f1"); let _ = f1(true, E::A(D(6)));
    show!("f1"); let _ = f1((false && false), E::A(D(0)));
    show!("f1"); let _ = f1((match Some((E::C, 8u8)) { Some(v8) => false, None => true }), E::B(7, true));
    show!("f2"); let _ = f2(pick(true, None::<u8>, None::<u8>));
    show!("f2"); let _ = f2(({ let mut v9: D = D(7); Some(8u8) }));
    show!("f2"); let _ = f2(Some(5u8));
    show!("f2"); let _ = f2(app(|_| Some(2u8), 2u8));
    show!("f3"); let _ = f3((if true { D(7) } else { let mut v10: u8 = 7u8; D(2) }), 5u8);
    show!("f3"); let _ = f3(D(0u8), (if false { 7u8 } else { for v11 in 0..4u8 { let v12: usize = 1usize;
if true { continue }     if false { show!("x");
    let mut v13: Option<D> = Some(D(7)); } else { show!(8); } } 5u8 }));
    show!("f3"); let _ = f3(D(0u8), once(|| 0u8));
    show!("f3"); let _ = f3((P { a: D(2), b: 2, c: D(12) }).c, ((8u8 + 0u8) % 60));
    show!("f4"); let _ = f4(once(|| E::A(D(0))), ({ let v15 = |v14: u8| { true }; let _ = v15(2u8); let _ = v15(1); D(3) }));
    show!("f4"); let _ = f4(E::A(D(4)), D(7u8));
    show!("f4"); let _ = f4(E::B(6u8, true), D(4));
    show!("f4"); let _ = f4(E::B(7u8, false), D(5));
    show!("f5"); let _ = f5((match Some((P { a: D(6), b: 6, c: D(16) }, 4)) { Some(v16) => false, None => true }));
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v17) => true, E::B(v18, v19) if v19 => true, _ => true }));
    show!("f5"); let _ = f5(app(|_| true, 8u8));
    show!("f5"); let _ = f5((3 < 8));
}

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
fn f0(a0: Option<u8>, a1: (u8, &'static str)) -> P {
    ({ (match Some((2, 0u8)) { Some(v1) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(6), b: 6, c: D(16) } }) })
}
fn f1() -> u8 {
    show!((match Some((5u8, P { a: D(6), b: 6, c: D(16) })) { Some(v3) => "", None => "yy" }));
    8u8
}
fn f2(a0: u8) -> P {
    (match None::<E> { Some(v4) => P { a: D(1), b: 1, c: D(11) }, None => P { a: D(4), b: 4, c: D(14) } })
}
fn f3() -> &'static str {
    let v13 = |v12: u8| { show!(((5 + 8) % 60)); D(1) }; let _ = v13(0u8); let _ = v13(6);
    "x"
}
fn f4() -> (P, usize) {
    let _ = (match E::B(risk(0u8), false) { E::A(v14) => Vec::<D>::new(), E::B(v15, v16) if v16 => Vec::<D>::new(), _ => Vec::<D>::new() });
    (P { a: D(6), b: 6, c: D(16) }, 5usize)
}
fn f5() -> D {
    D(0u8)
}
fn main() {
    show!("f0"); let _ = f0(pick(true, Some(7u8), Some(3u8)), (4u8, "yy"));
    show!("f0"); let _ = f0(Some(4u8), (6u8, "x"));
    show!("f0"); let _ = f0(pick(false, Some(2u8), Some(4u8)), (4u8, ""));
    show!("f0"); let _ = f0((match Some("yy") { Some(v2) => Some(1u8), None => Some(8u8) }), (8u8, "yy"));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match E::C { E::A(v5) => 5u8, E::B(v6, v7) if v7 => v6, _ => 0u8 }));
    show!("f2"); let _ = f2(pick(true, 6u8, 3u8));
    show!("f2"); let _ = f2((match E::C { E::A(v8) => 8u8, E::B(v9, v10) if v10 => 2u8, _ => 8u8 }));
    show!("f2"); let _ = f2((match Some(Some(D(8))) { Some(v11) => 4u8, None => 8u8 }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

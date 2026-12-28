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
fn f0() -> u8 {
    let mut v1: P = P { c: (P { a: D(0), b: 0, c: D(10) }).c, b: 0u8, a: D(4) };
    1u8
}
fn f1() -> Option<u8> {
    let v6: u8 = (match E::A(D(3)) { E::A(v2) => ({ if !(!true) { let mut v5: D = D(5);
    let _ = Vec::<&'static str>::new(); } else { show!(true); } show!(""); Some(2u8) })?, E::B(v3, v4) if v4 => v3, _ => 6u8 });
    None::<u8>
}
fn f2() -> i32 {
    (if (if false { true } else { let v7: E = E::B(4, false); if false { let _ = Vec::<E>::new(); } else { if false { return 0; } } false }) { 6 } else { let mut v8: usize = 1usize; 8 })
}
fn f3(a0: u8, a1: D, a2: D) -> D {
    let v9: (bool, Vec<&'static str>) = ({ (false, Vec::<&'static str>::new()) });
    a2
}
fn f4() -> E {
    E::B(pick(false, 6u8, 8u8), true)
}
fn f5(a0: &'static str, a1: D, a2: P) -> &'static str {
    show!(1);
    let mut v11: u8 = once(|| risk(p(2u8)));
    show!(((match (match None::<Vec<u8>> { Some(v12) => Some((D(3), E::A(D(6)))), None => Some((D(7), E::C)) }) { Some(v13) => 8, None => 2 }) < 0));
    a0
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(5u8, (P { a: D(3), b: 3, c: D(13) }).c, D(7));
    show!("f3"); let _ = f3(pick(true, 3u8, 1u8), D(6), D(4));
    show!("f3"); let _ = f3((match Some(D(7)) { Some(v10) => 6u8, None => 1u8 }), D(1), D(7));
    show!("f3"); let _ = f3((if false { let _ = (4u8, 1); 1u8 } else { 6u8 }), D(4), D(0));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(app(|_| "", 0u8), mk(2u8), P { a: D(6), b: 6, c: D(16) });
    show!("f5"); let _ = f5(p("yy"), once(|| D(1)), P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5("x", once(|| D(4)), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5((match Some(E::A(D(6))) { Some(v14) => "x", None => "x" }), D(1), P { a: D(6), b: 6, c: D(16) });
}

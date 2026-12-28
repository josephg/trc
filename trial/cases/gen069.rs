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
fn f0() -> D {
    show!(((({ 6u8 }) + app(|_| (match E::A(D(6)) { E::A(v1) => 5u8, E::B(v2, v3) if v3 => v2, _ => 0u8 }), 1u8)) % 60));
    let _ = ({ (p("yy"), p("yy")) });
    D((match E::B(4, false) { E::A(v4) => 6u8, E::B(v5, v6) if v6 => 8u8, _ => 7u8 }))
}
fn f1(a0: bool, a1: P, a2: D) -> Vec<usize> {
    (match (Some(6u8)).map(|v7| true) { Some(v8) => Vec::<usize>::new(), None => Vec::<usize>::new() })
}
fn f2(a0: Option<D>, a1: u8) -> P {
    P { c: D(1u8), b: a1, a: D(8) }
}
fn f3() -> (usize, E) {
    let mut v10: &'static str = p("yy");
    (5usize, E::B(7, true))
}
fn f4() -> u8 {
    let mut v11: i32 = ((pick(((7u8) < (3u8)), 7, 2)) * 7 % 20);
    7u8
}
fn f5(a0: P) -> bool {
    for v12 in 0..4u8 { let _ = (match E::B(7, true) { E::A(v13) => P { a: D(3), b: 3, c: D(13) }, E::B(v14, v15) if v15 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(6), b: 6, c: D(16) } }); }
    false
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((true || true), P { a: D(0), b: 0, c: D(10) }, D(0));
    show!("f1"); let _ = f1(true, (match Some(false) { Some(v9) => P { a: D(5), b: 5, c: D(15) }, None => P { a: D(7), b: 7, c: D(17) } }), D(0));
    show!("f1"); let _ = f1((4 == 7), P { a: D(7), b: 7, c: D(17) }, D(2));
    show!("f1"); let _ = f1((true && true), P { a: D(8), b: 8, c: D(18) }, D(0));
    show!("f2"); let _ = f2(Some(D(2)), (P { a: D(2), b: 2, c: D(12) }).b);
    show!("f2"); let _ = f2(Some(D(8)), (P { a: D(5), b: 5, c: D(15) }).b);
    show!("f2"); let _ = f2(pick(true, Some(D(4)), None::<D>), 5u8);
    show!("f2"); let _ = f2(({ Some(D(4)) }), risk(5u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ let v16: u8 = 5u8; P { a: D(6), b: 6, c: D(16) } }));
    show!("f5"); let _ = f5(P { c: D(2), b: 4u8, a: D(4) });
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v17) => P { a: D(4), b: 4, c: D(14) }, E::B(v18, v19) if v19 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(1), b: 1, c: D(11) } }));
    show!("f5"); let _ = f5(P { a: D(4), b: 4, c: D(14) });
}

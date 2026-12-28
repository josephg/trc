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
fn f0() -> usize {
    (4 as usize)
}
fn f1(a0: D) -> D {
    let v5: (bool, Vec<bool>) = (match (match E::A(D(0)) { E::A(v1) => Some(Some(2)), E::B(v2, v3) if v3 => Some(Some(3)), _ => Some(Some(4)) }) { Some(v4) => (true, Vec::<bool>::new()), None => (true, Vec::<bool>::new()) });
    D(5)
}
fn f2(a0: usize, a1: u8) -> i32 {
    5
}
fn f3(a0: (u8, u8), a1: D, a2: usize) -> u8 {
    (match app(|_| Some(""), 3u8) { Some(v13) => ({ show!(true); 4u8 }), None => 7u8 })
}
fn f4(a0: &'static str, a1: u8, a2: P) -> D {
    mk(pick(true, 1u8, a1))
}
fn f5() -> u8 {
    if (((3 + 2) % 60) < (if false { 1 } else { if pick(true, false, true) { return 2u8; } 7 })) {  }
    1u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match Some(Vec::<D>::new()) { Some(v6) => D(3), None => D(4) }));
    show!("f1"); let _ = f1(({ let v7: u8 = 0u8; D(0) }));
    show!("f1"); let _ = f1(mk(0u8));
    show!("f1"); let _ = f1(({ let v8: u8 = 4u8; D(1) }));
    show!("f2"); let _ = f2(("yy").len(), 1u8);
    show!("f2"); let _ = f2((match E::C { E::A(v9) => 7usize, E::B(v10, v11) if v11 => 1usize, _ => 8usize }), 7u8);
    show!("f2"); let _ = f2(({ show!(5u8); 3usize }), 1u8);
    show!("f2"); let _ = f2((match Some(true) { Some(v12) => 1usize, None => 1usize }), 6u8);
    show!("f3"); let _ = f3((match None::<D> { Some(v14) => (1u8, 0u8), None => (1u8, 2u8) }), D(4), 1usize);
    show!("f3"); let _ = f3((match E::A(D(0)) { E::A(v15) => (7u8, 1u8), E::B(v16, v17) if v17 => (8u8, 2u8), _ => (5u8, 7u8) }), D(2), 1usize);
    show!("f3"); let _ = f3((match None::<(&'static str, D)> { Some(v18) => (2u8, 8u8), None => (5u8, 7u8) }), D(2), 4usize);
    show!("f3"); let _ = f3((6u8, 6u8), D(5), 5usize);
    show!("f4"); let _ = f4("", (match E::A(D(3)) { E::A(v19) => 1u8, E::B(v20, v21) if v21 => v20, _ => 0u8 }), P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4(p(""), (match E::A(D(0)) { E::A(v22) => 2u8, E::B(v23, v24) if v24 => 3u8, _ => 8u8 }), P { a: D(2), b: 2, c: D(12) });
    show!("f4"); let _ = f4((match Some(P { a: D(7), b: 7, c: D(17) }) { Some(v25) => "x", None => "yy" }), 4u8, P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v26) => "yy", E::B(v27, v28) if v28 => "", _ => "x" }), 6u8, P { a: D(4), b: 4, c: D(14) });
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

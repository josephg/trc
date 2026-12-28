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
fn f0() -> (bool, u8) {
    let v4: Option<&'static str> = (match E::B(size(D(1)), false) { E::A(v1) => Some(""), E::B(v2, v3) if v3 => Some("x"), _ => Some("yy") });
    (true, 4u8)
}
fn f1(a0: D, a1: &'static str, a2: Option<P>) -> &'static str {
    let v9: E = (match Some(Some(E::B(7, true))) { Some(v5) => E::B(pick(true, 1u8, 4u8), ({ let v6: bool = app(|_| !true, 0u8); v6 })), None => (if true { let v7: D = D(3); let mut v8: D = D(4); E::C } else { E::A(D(3)) }) });
    a1
}
fn f2(a0: D, a1: D, a2: (u8, usize)) -> D {
    let v19: &'static str = f1(a1, (match E::B(5u8, true) { E::A(v16) => "x", E::B(v17, v18) if v18 => "", _ => "yy" }), Some(P { a: D(2), b: 2, c: D(12) }));
    a0
}
fn f3() -> Vec<i32> {
    ({ let mut v21: Vec<i32> = Vec::new(); v21.push(pick(false, 5, 0)); v21 })
}
fn f4(a0: D, a1: u8, a2: (P, P)) -> Option<i32> {
    pick(((6usize) < (5usize)), None::<i32>, Some(0))
}
fn f5(a0: &'static str, a1: u8, a2: P) -> D {
    ({ show!(3u8); D(3) })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(mk(8u8), p("yy"), Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f1"); let _ = f1(mk(8u8), (match E::C { E::A(v10) => "", E::B(v11, v12) if v12 => "x", _ => "yy" }), Some(P { a: D(1), b: 1, c: D(11) }));
    show!("f1"); let _ = f1((P { a: D(0), b: 0, c: D(10) }).c, (match E::B(7, true) { E::A(v13) => "yy", E::B(v14, v15) if v15 => "yy", _ => "" }), Some(P { a: D(1), b: 1, c: D(11) }));
    show!("f1"); let _ = f1(D(5u8), "yy", None::<P>);
    show!("f2"); let _ = f2(D(7u8), (match None::<Option<usize>> { Some(v20) => D(7), None => D(8) }), (8u8, 8usize));
    show!("f2"); let _ = f2((if true { D(8) } else { D(4) }), D(8), (3u8, 0usize));
    show!("f2"); let _ = f2(pick(true, D(3), D(4)), D(2), (3u8, 7usize));
    show!("f2"); let _ = f2(D(7), D(1u8), (5u8, 7usize));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v22) => D(3), E::B(v23, v24) if v24 => D(1), _ => D(0) }), 5u8, (P { a: D(2), b: 2, c: D(12) }, P { a: D(6), b: 6, c: D(16) }));
    show!("f4"); let _ = f4(pick(true, D(1), D(6)), 4u8, (P { a: D(5), b: 5, c: D(15) }, P { a: D(0), b: 0, c: D(10) }));
    show!("f4"); let _ = f4(f2(D(7), D(5), (4u8, 8usize)), 0u8, (P { a: D(2), b: 2, c: D(12) }, P { a: D(1), b: 1, c: D(11) }));
    show!("f4"); let _ = f4(mk(4u8), 3u8, (P { a: D(1), b: 1, c: D(11) }, P { a: D(4), b: 4, c: D(14) }));
    show!("f5"); let _ = f5(app(|_| "", 5u8), (match None::<Vec<P>> { Some(v25) => 2u8, None => 6u8 }), P { a: D(7), b: 7, c: D(17) });
    show!("f5"); let _ = f5(({ let mut v26: P = P { a: D(2), b: 2, c: D(12) }; let _ = E::B(4, false); "" }), 1u8, P { a: D(6), b: 6, c: D(16) });
    show!("f5"); let _ = f5(p(""), (match E::C { E::A(v27) => 4u8, E::B(v28, v29) if v29 => 7u8, _ => 1u8 }), P { a: D(4), b: 4, c: D(14) });
    show!("f5"); let _ = f5(p("x"), app(|_| 2u8, 2u8), P { a: D(4), b: 4, c: D(14) });
}

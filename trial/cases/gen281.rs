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
fn f0() -> bool {
    let mut v4: &'static str = (if (match E::B(7, true) { E::A(v1) => false, E::B(v2, v3) if v3 => v3, _ => true }) { p("") } else { "" });
    false
}
fn f1(a0: D, a1: u8, a2: E) -> Vec<u8> {
    (match pick(true, Some(true), Some(false)) { Some(v5) => Vec::<u8>::new(), None => Vec::<u8>::new() })
}
fn f2(a0: i32, a1: u8, a2: E) -> (E, &'static str) {
    pick(pick(false, true, false), (E::C, ""), (E::B(7, true), ""))
}
fn f3(a0: P, a1: D, a2: D) -> E {
    if (((8u8 + 3u8) % 60) < (if true { 4u8 } else { show!(8usize); if false { return E::C; } 1u8 })) { if let Some(v14) = Some("x") { let v16 = |v15: u8| { 8 }; let _ = v16(0u8); let _ = v16(1); } }
    E::C
}
fn f4(a0: u8, a1: P, a2: Option<E>) -> Vec<P> {
    let mut v21: &'static str = (match (match Some(8u8) { Some(v17) => E::A(D(6)), None => E::B(1, false) }) { E::A(v18) => "x", E::B(v19, v20) if v20 => "yy", _ => "" });
    Vec::<P>::new()
}
fn f5(a0: P, a1: (i32, &'static str)) -> Vec<usize> {
    if f0() { return ({ let mut v22: u8 = 1u8; Vec::<usize>::new() }); }
    Vec::<usize>::new()
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(D(3u8), (match Some((7u8, 6)) { Some(v6) => 3u8, None => 7u8 }), E::B(1, false));
    show!("f1"); let _ = f1(once(|| D(5)), risk(7u8), E::C);
    show!("f1"); let _ = f1((match E::C { E::A(v7) => D(4), E::B(v8, v9) if v9 => D(5), _ => D(0) }), 0u8, E::A(D(3)));
    show!("f1"); let _ = f1(once(|| D(2)), (match Some(0) { Some(v10) => 7u8, None => 6u8 }), E::C);
    show!("f2"); let _ = f2(0, (match Some(P { a: D(2), b: 2, c: D(12) }) { Some(v11) => 2u8, None => 4u8 }), E::B(4, false));
    show!("f2"); let _ = f2((match Some(Some(7u8)) { Some(v12) => 8, None => 2 }), 8u8, E::C);
    show!("f2"); let _ = f2((if true { 6 } else { let _ = Vec::<u8>::new(); 0 }), 4u8, E::B(1, false));
    show!("f2"); let _ = f2(4, (match None::<bool> { Some(v13) => 0u8, None => 3u8 }), E::B(1, false));
    show!("f3"); let _ = f3(P { c: D(1), b: 8u8, a: D(3) }, D(7), D(5));
    show!("f3"); let _ = f3(P { c: D(8), b: 4u8, a: D(2) }, D(3), D(6));
    show!("f3"); let _ = f3(once(|| P { a: D(7), b: 7, c: D(17) }), mk(2u8), D(7));
    show!("f3"); let _ = f3(P { c: D(4), b: 5u8, a: D(5) }, D(4), D(8));
    show!("f4"); let _ = f4(((6u8) * 5u8 % 20), P { c: D(3), b: 0u8, a: D(1) }, Some(E::C));
    show!("f4"); let _ = f4(risk(5u8), P { c: D(1), b: 3u8, a: D(4) }, Some(E::A(D(6))));
    show!("f4"); let _ = f4(risk(1u8), P { c: D(8), b: 1u8, a: D(8) }, Some(E::B(7, true)));
    show!("f4"); let _ = f4(7u8, P { c: D(3), b: 0u8, a: D(3) }, Some(E::B(4, false)));
    show!("f5"); let _ = f5(P { c: D(4), b: 1u8, a: D(4) }, (3, ""));
    show!("f5"); let _ = f5(P { a: D(7), b: 7, c: D(17) }, ({ let _ = D(6); (1, "") }));
    show!("f5"); let _ = f5(P { a: D(4), b: 4, c: D(14) }, (6, "x"));
    show!("f5"); let _ = f5(P { c: D(2), b: 2u8, a: D(7) }, (8, "yy"));
}

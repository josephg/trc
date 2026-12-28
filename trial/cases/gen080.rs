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
fn f0(a0: E) -> D {
    (if ((3u8) == (7u8)) { D(1) } else { D(2) })
}
fn f1(a0: (P, bool)) -> (u8, D) {
    (1u8, D(6))
}
fn f2(a0: bool, a1: D) -> D {
    let v7: P = P { c: D((match E::A(D(6)) { E::A(v4) => 7u8, E::B(v5, v6) if v6 => v5, _ => 1u8 })), b: 1u8, a: a1 };
    D(2)
}
fn f3(a0: &'static str) -> D {
    ({ for v8 in 0..2u8 { if false { break }     let v9: &'static str = a0; } show!(7u8); D(0) })
}
fn f4(a0: (&'static str, &'static str)) -> i32 {
    ((4 + 4) % 60)
}
fn f5(a0: Option<usize>) -> u8 {
    let _ = (P { c: mk(1u8), b: p(2u8), a: D(1u8) }).a;
    1u8
}
fn main() {
    show!("f0"); let _ = f0(E::A(D(3)));
    show!("f0"); let _ = f0(E::B(3u8, true));
    show!("f0"); let _ = f0(E::A(D(1)));
    show!("f0"); let _ = f0(E::B(3u8, true));
    show!("f1"); let _ = f1(({ let mut v1: P = P { a: D(1), b: 1, c: D(11) }; (P { a: D(3), b: 3, c: D(13) }, true) }));
    show!("f1"); let _ = f1(({ (P { a: D(0), b: 0, c: D(10) }, false) }));
    show!("f1"); let _ = f1((P { a: D(6), b: 6, c: D(16) }, false));
    show!("f1"); let _ = f1(({ let v3 = |v2: u8| { Some(6) }; let _ = v3(8u8); let _ = v3(7); let _ = Vec::<P>::new(); (P { a: D(7), b: 7, c: D(17) }, false) }));
    show!("f2"); let _ = f2(false, app(|_| D(7), 3u8));
    show!("f2"); let _ = f2(((1usize) < (4usize)), D(8));
    show!("f2"); let _ = f2(((8u8) == (6u8)), D(8));
    show!("f2"); let _ = f2(!true, mk(4u8));
    show!("f3"); let _ = f3(pick(true, "yy", ""));
    show!("f3"); let _ = f3((if false { let v11 = |v10: u8| { let v12: P = P { a: D(2), b: 2, c: D(12) }; E::A(D(3)) }; let _ = v11(3u8); let _ = v11(8); "" } else { "x" }));
    show!("f3"); let _ = f3((if true { let _ = E::B(7, true); let mut v13: u8 = 5u8; "" } else { show!(2); let mut v14: u8 = 1u8; "x" }));
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v15) => "yy", E::B(v16, v17) if v17 => "", _ => "x" }));
    show!("f4"); let _ = f4(({ ("", "x") }));
    show!("f4"); let _ = f4(({ ("", "") }));
    show!("f4"); let _ = f4(pick(true, ("", "yy"), ("x", "")));
    show!("f4"); let _ = f4(("yy", "yy"));
    show!("f5"); let _ = f5(Some(3usize));
    show!("f5"); let _ = f5(app(|_| Some(7usize), 0u8));
    show!("f5"); let _ = f5((Some(2u8)).map(|v18| 8usize));
    show!("f5"); let _ = f5(Some(3usize));
}

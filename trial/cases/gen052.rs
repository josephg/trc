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
fn f0() -> &'static str {
    show!((match (if (false && false) { E::B(7u8, false) } else { show!(((risk(pick(true, 0u8, 6u8))) as i32)); E::B(1, false) }) { E::A(v1) => risk((match E::C { E::A(v4) => 7u8, E::B(v5, v6) if v6 => 4u8, _ => 6u8 })), E::B(v2, v3) if v3 => 1u8, _ => 6u8 }));
    ""
}
fn f1() -> (D, E) {
    let mut v9: E = E::A((match (Some(4u8)).map(|v7| false) { Some(v8) => D(8), None => D(2) }));
    (D(3), E::B(1, false))
}
fn f2(a0: &'static str, a1: P) -> usize {
    ((3usize + 0usize) % 60)
}
fn f3() -> u8 {
    (once(|| P { a: D(8), b: 8, c: D(18) })).b
}
fn f4(a0: u8, a1: (u8, D), a2: D) -> D {
    mk((match E::B(4, false) { E::A(v13) => a0, E::B(v14, v15) if v15 => 3u8, _ => a0 }))
}
fn f5(a0: P, a1: Option<bool>) -> D {
    mk(((5u8 + 4u8) % 60))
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
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v10) => "x", E::B(v11, v12) if v12 => "yy", _ => "yy" }), P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(pick(false, "", "x"), P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(f0(), P { c: D(4), b: 6u8, a: D(2) });
    show!("f2"); let _ = f2(({ let _ = (D(2), D(6)); "" }), P { a: D(4), b: 4, c: D(14) });
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let _ = Vec::<D>::new(); 2u8 }), (0u8, D(2)), D(8));
    show!("f4"); let _ = f4(((3u8) * 8u8 % 20), (3u8, D(2)), D(4));
    show!("f4"); let _ = f4(pick(false, 3u8, 7u8), (2u8, D(7)), D(7));
    show!("f4"); let _ = f4(f3(), (6u8, D(1)), D(2));
    show!("f5"); let _ = f5(P { c: D(8), b: 3u8, a: D(3) }, None::<bool>);
    show!("f5"); let _ = f5((if false { let _ = Vec::<P>::new(); let v16: E = E::B(4, false); P { a: D(1), b: 1, c: D(11) } } else { let _ = D(2); let _ = E::C; P { a: D(2), b: 2, c: D(12) } }), None::<bool>);
    show!("f5"); let _ = f5(({ show!(0usize); for v17 in 0..3u8 { let v18: Option<D> = Some(D(6));
if true { break }     let _ = P { a: D(5), b: 5, c: D(15) }; } P { a: D(1), b: 1, c: D(11) } }), Some(false));
    show!("f5"); let _ = f5(P { c: D(2), b: 2u8, a: D(0) }, Some(false));
}

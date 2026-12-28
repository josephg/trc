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
fn f0(a0: &'static str) -> (&'static str, E) {
    let v2: Vec<D> = ({ let mut v1: Vec<D> = Vec::new(); v1.push(mk(3u8)); v1 });
    let _ = (match ({ Some(5u8) }).map(|v3| 8) { Some(v4) => D((match E::A(D(6)) { E::A(v5) => 5u8, E::B(v6, v7) if v7 => v6, _ => 5u8 })), None => D(7) });
    ("x", E::C)
}
fn f1(a0: bool, a1: Option<D>, a2: P) -> Option<bool> {
    (Some(None::<bool>))?
}
fn f2() -> u8 {
    pick(true, 7u8, 5u8)
}
fn f3(a0: u8, a1: u8) -> Vec<u8> {
    let _ = pick((({ show!(a0); let _ = ({ show!((match Some(Vec::<E>::new()) { Some(v12) => 6, None => 7 })); E::A(D(6)) }); 3 }) < 0), D(2), D(7));
    Vec::<u8>::new()
}
fn f4(a0: D) -> P {
    P { c: D(5), b: 4u8, a: D(3) }
}
fn f5(a0: u8) -> Option<u8> {
    Some((Some(6u8))?)
}
fn main() {
    show!("f0"); let _ = f0((match Some(true) { Some(v8) => "", None => "" }));
    show!("f0"); let _ = f0(p(""));
    show!("f0"); let _ = f0(p(""));
    show!("f0"); let _ = f0(p(""));
    show!("f1"); let _ = f1(((3usize) == (7usize)), None::<D>, P { a: D(7), b: 7, c: D(17) });
    show!("f1"); let _ = f1(pick(true, true, true), None::<D>, P { a: D(6), b: 6, c: D(16) });
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v9) => false, E::B(v10, v11) if v11 => false, _ => false }), None::<D>, P { a: D(6), b: 6, c: D(16) });
    show!("f1"); let _ = f1(app(|_| true, 6u8), Some(D(1)), P { a: D(5), b: 5, c: D(15) });
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ 4u8 }), ({ let mut v13: E = E::C; show!(4usize); 0u8 }));
    show!("f3"); let _ = f3(({ let mut v14: u8 = 7u8; show!(0u8); 6u8 }), 0u8);
    show!("f3"); let _ = f3(6u8, ((8u8 + 5u8) % 60));
    show!("f3"); let _ = f3((Some(D(3))).more(), f2());
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v15) => D(7), E::B(v16, v17) if v17 => D(0), _ => D(2) }));
    show!("f4"); let _ = f4(mk(4u8));
    show!("f4"); let _ = f4(D(7));
    show!("f4"); let _ = f4((match Some(E::C) { Some(v18) => D(2), None => D(4) }));
    show!("f5"); let _ = f5(risk(8u8));
    show!("f5"); let _ = f5(p(0u8));
    show!("f5"); let _ = f5((match Some(D(2)) { Some(v19) => 5u8, None => 6u8 }));
    show!("f5"); let _ = f5(app(|_| 3u8, 6u8));
}

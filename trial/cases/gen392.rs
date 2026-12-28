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
fn f0(a0: i32) -> Option<u8> {
    app(|_| (match Some(7) { Some(v1) => None::<u8>, None => None::<u8> }), 1u8)
}
fn f1(a0: u8) -> &'static str {
    show!(a0);
    show!(app(|_| 2, 1u8));
    if let Some(v6) = (if false { Some(8u8) } else { None::<u8> }).map(|v2| (match E::C { E::A(v3) => 1u8, E::B(v4, v5) if v5 => a0, _ => 8u8 })) { let v7: usize = 8usize;
    let mut v8: i32 = 2; }
    "yy"
}
fn f2() -> D {
    let v10 = |v9: u8| { p("") }; let _ = v10(0u8); let _ = v10(1);
    (if true { D(3) } else { D(6) })
}
fn f3(a0: Option<D>, a1: Option<P>) -> Vec<&'static str> {
    let mut v11: (bool, bool) = ({ (true, (true && false)) });
    ({ let mut v12: Vec<&'static str> = Vec::new(); v12.push(p("")); v12 })
}
fn f4(a0: D) -> P {
    once(|| P { a: D(1), b: 1, c: D(11) })
}
fn f5(a0: E, a1: Option<bool>) -> Vec<bool> {
    ({ let mut v19: Vec<bool> = Vec::new(); v19.push((match E::C { E::A(v20) => true, E::B(v21, v22) if v22 => false, _ => false })); v19 })
}
fn main() {
    show!("f0"); let _ = f0(((5 + 1) % 60));
    show!("f0"); let _ = f0(((6 + 6) % 60));
    show!("f0"); let _ = f0(pick(true, 7, 8));
    show!("f0"); let _ = f0(((8usize) as i32));
    show!("f1"); let _ = f1(({ 3u8 }));
    show!("f1"); let _ = f1(((0u8) * 0u8 % 20));
    show!("f1"); let _ = f1(pick(true, 8u8, 5u8));
    show!("f1"); let _ = f1(((2u8 + 3u8) % 60));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(Some(D(2)), Some(P { a: D(8), b: 8, c: D(18) }));
    show!("f3"); let _ = f3(None::<D>, Some(P { a: D(2), b: 2, c: D(12) }));
    show!("f3"); let _ = f3(({ None::<D> }), Some(P { a: D(1), b: 1, c: D(11) }));
    show!("f3"); let _ = f3(Some(D(5)), Some(P { a: D(0), b: 0, c: D(10) }));
    show!("f4"); let _ = f4(once(|| D(5)));
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v13) => D(6), E::B(v14, v15) if v15 => D(1), _ => D(5) }));
    show!("f4"); let _ = f4((match E::C { E::A(v16) => D(3), E::B(v17, v18) if v18 => D(1), _ => D(4) }));
    show!("f4"); let _ = f4(mk(8u8));
    show!("f5"); let _ = f5(E::A(D(0)), (match E::C { E::A(v23) => Some(true), E::B(v24, v25) if v25 => None::<bool>, _ => Some(true) }));
    show!("f5"); let _ = f5(E::B(8u8, true), Some(true));
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v26) => E::C, E::B(v27, v28) if v28 => E::B(1, false), _ => E::C }), None::<bool>);
    show!("f5"); let _ = f5(E::B(7u8, true), Some(false));
}

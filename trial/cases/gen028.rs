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
fn f0(a0: Option<u8>) -> P {
    if let Some(v1) = Some(E::B(4u8, true)) { let mut v2: i32 = (((4u8) as usize) as i32);
    let mut v7: D = (match v1 { E::A(v3) => v3, E::B(v4, v5) if v5 => app(|_| D(v4), 0u8), _ => (match Some(E::B(4, false)) { Some(v6) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(4), b: 4, c: D(14) } }).c }); }
    let v9 = |v8: u8| { mk(v8) }; let _ = v9(8u8); let _ = v9(6);
    let mut v13: D = mk((match E::B(4, false) { E::A(v10) => P { a: D(0), b: 0, c: D(10) }, E::B(v11, v12) if v12 => P { a: D(6), b: 6, c: D(16) }, _ => P { a: D(4), b: 4, c: D(14) } }).b);
    P { a: D(0), b: 0, c: D(10) }
}
fn f1() -> u8 {
    (f0(Some(1u8))).b
}
fn f2() -> u8 {
    7u8
}
fn f3(a0: E, a1: Vec<D>) -> &'static str {
    p("")
}
fn f4() -> u8 {
    4u8
}
fn f5(a0: (&'static str, P), a1: u8, a2: (D, D)) -> Option<E> {
    let v16 = |v15: u8| { (match None::<P> { Some(v17) => ({ "x" }), None => app(|_| "x", 1u8) }) }; let _ = v16(3u8); let _ = v16(1);
    let mut v18: P = P { c: pick((true && true), D(0), D(4)), b: a1, a: D(2) };
    Some(E::B(7, true))
}
fn main() {
    show!("f0"); let _ = f0(Some(0u8));
    show!("f0"); let _ = f0(({ Some(3u8) }));
    show!("f0"); let _ = f0(Some(0u8));
    show!("f0"); let _ = f0((Some(0u8)).map(|v14| v14));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(E::C, (if false { Vec::<D>::new() } else { show!(3); Vec::<D>::new() }));
    show!("f3"); let _ = f3(E::A(D(8)), pick(true, Vec::<D>::new(), Vec::<D>::new()));
    show!("f3"); let _ = f3(E::A(D(0)), Vec::<D>::new());
    show!("f3"); let _ = f3((if false { show!("yy"); E::A(D(6)) } else { show!(3); E::C }), Vec::<D>::new());
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match Some(0u8) { Some(v19) => ("", P { a: D(7), b: 7, c: D(17) }), None => ("x", P { a: D(6), b: 6, c: D(16) }) }), 7u8, (D(8), D(0)));
    show!("f5"); let _ = f5(("", P { a: D(6), b: 6, c: D(16) }), (P { a: D(2), b: 2, c: D(12) }).b, (D(4), D(2)));
    show!("f5"); let _ = f5(("", P { a: D(1), b: 1, c: D(11) }), 1u8, (D(8), D(0)));
    show!("f5"); let _ = f5((match Some(5u8) { Some(v20) => ("x", P { a: D(2), b: 2, c: D(12) }), None => ("x", P { a: D(6), b: 6, c: D(16) }) }), 0u8, (D(8), D(6)));
}

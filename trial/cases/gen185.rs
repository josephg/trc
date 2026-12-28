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
fn f0(a0: D) -> D {
    a0
}
fn f1(a0: P, a1: usize) -> bool {
    let v6: u8 = once(|| (match (Some(6u8)).map(|v4| "") { Some(v5) => 0u8, None => 5u8 }));
    true
}
fn f2(a0: E) -> P {
    show!(once(|| risk(3u8)));
    let mut v11: P = P { c: pick(pick(true, false, false), D(3u8), D(5u8)), b: ((pick(false, 8u8, 0u8) + 1u8) % 60), a: D(6) };
    P { a: D(8), b: 8, c: D(18) }
}
fn f3(a0: &'static str) -> i32 {
    app(|_| ((3 + 1) % 60), 3u8)
}
fn f4() -> P {
    P { c: ({ if let Some(v13) = Some(D(8)) { let v15 = |v14: u8| { show!(2); E::B(7, true) }; let _ = v15(8u8); let _ = v15(3);
    let mut v16: D = v13; } D(8) }), b: 2u8, a: D(0) }
}
fn f5(a0: Option<D>, a1: D, a2: bool) -> D {
    let v20: usize = ((app(|_| ("yy").len(), 8u8) + pick((match E::B(4, false) { E::A(v17) => false, E::B(v18, v19) if v19 => false, _ => true }), 5usize, ({ 5usize }))) % 60);
    a1
}
fn main() {
    show!("f0"); let _ = f0(D(8u8));
    show!("f0"); let _ = f0((match E::A(D(0)) { E::A(v1) => D(2), E::B(v2, v3) if v3 => D(3), _ => D(4) }));
    show!("f0"); let _ = f0(D(3u8));
    show!("f0"); let _ = f0(once(|| D(4)));
    show!("f1"); let _ = f1(P { a: D(2), b: 2, c: D(12) }, ("").len());
    show!("f1"); let _ = f1(({ let mut v7: Option<u8> = None::<u8>; P { a: D(1), b: 1, c: D(11) } }), 7usize);
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v8) => P { a: D(2), b: 2, c: D(12) }, E::B(v9, v10) if v10 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(8), b: 8, c: D(18) } }), 8usize);
    show!("f1"); let _ = f1(P { a: D(0), b: 0, c: D(10) }, once(|| 0usize));
    show!("f2"); let _ = f2(E::B(7, true));
    show!("f2"); let _ = f2(({ E::A(D(0)) }));
    show!("f2"); let _ = f2(E::A(D(8)));
    show!("f2"); let _ = f2(E::B(8u8, true));
    show!("f3"); let _ = f3(({ let mut v12: E = E::C; "" }));
    show!("f3"); let _ = f3(p("x"));
    show!("f3"); let _ = f3(pick(false, "yy", "x"));
    show!("f3"); let _ = f3(p(""));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(Some(D(4)), mk(0u8), false);
    show!("f5"); let _ = f5(pick(false, Some(D(1)), None::<D>), D(6), true);
    show!("f5"); let _ = f5(Some(D(7)), app(|_| D(8), 8u8), true);
    show!("f5"); let _ = f5(Some(D(3)), D(2u8), true);
}

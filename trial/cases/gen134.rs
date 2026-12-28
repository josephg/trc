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
fn f0(a0: Vec<u8>, a1: P) -> P {
    let mut v1: E = E::B(({ a1.b }), true);
    P { a: D(8), b: 8, c: D(18) }
}
fn f1(a0: &'static str, a1: Vec<&'static str>, a2: E) -> (bool, E) {
    ((0 < 2), E::C)
}
fn f2(a0: &'static str, a1: D) -> bool {
    (({ false }) && true)
}
fn f3(a0: usize, a1: P) -> P {
    if false { return a1; }
    P { a: D(0), b: 0, c: D(10) }
}
fn f4(a0: P, a1: Option<D>, a2: bool) -> Vec<u8> {
    ({ let mut v11: Vec<u8> = Vec::new(); v11.push(({ 4u8 })); v11 })
}
fn f5() -> u8 {
    let v13 = |v12: u8| { let mut v14: D = mk(v12); (6 * 2 % 20) }; let _ = v13(8u8); let _ = v13(2);
    show!(pick(({ true }), 0u8, ({ let mut v15: i32 = 4; 4u8 })));
    8u8
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v2: Vec<u8> = Vec::new(); v2.push(7u8); v2 }), P { c: D(4), b: 6u8, a: D(0) });
    show!("f0"); let _ = f0(({ let mut v3: Vec<u8> = Vec::new(); v3.push(1u8); v3 }), P { c: D(7), b: 6u8, a: D(8) });
    show!("f0"); let _ = f0(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0(pick(true, Vec::<u8>::new(), Vec::<u8>::new()), P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1(p("x"), Vec::<&'static str>::new(), E::C);
    show!("f1"); let _ = f1(p("x"), ({ let mut v4: Vec<&'static str> = Vec::new(); v4.push(""); v4 }), E::C);
    show!("f1"); let _ = f1((if false { let _ = Some(4); "" } else { for v5 in 0..4u8 { let v7 = |v6: u8| { let _ = P { a: D(4), b: 4, c: D(14) }; let _ = P { a: D(4), b: 4, c: D(14) }; D(8) }; let _ = v7(8u8); let _ = v7(0);
    let _ = E::C; } let mut v8: P = P { a: D(8), b: 8, c: D(18) }; "" }), Vec::<&'static str>::new(), E::A(D(0)));
    show!("f1"); let _ = f1(pick(false, "", ""), Vec::<&'static str>::new(), E::B(4, false));
    show!("f2"); let _ = f2(once(|| "x"), D(5u8));
    show!("f2"); let _ = f2(p("x"), (match None::<P> { Some(v9) => D(6), None => D(2) }));
    show!("f2"); let _ = f2("", app(|_| D(4), 6u8));
    show!("f2"); let _ = f2(app(|_| "", 0u8), D(5));
    show!("f3"); let _ = f3(("").len(), f0(Vec::<u8>::new(), P { a: D(8), b: 8, c: D(18) }));
    show!("f3"); let _ = f3(once(|| 3usize), f0(Vec::<u8>::new(), P { a: D(7), b: 7, c: D(17) }));
    show!("f3"); let _ = f3(once(|| 8usize), (match Some(None::<D>) { Some(v10) => P { a: D(1), b: 1, c: D(11) }, None => P { a: D(6), b: 6, c: D(16) } }));
    show!("f3"); let _ = f3(((0u8) as usize), f0(Vec::<u8>::new(), P { a: D(7), b: 7, c: D(17) }));
    show!("f4"); let _ = f4(P { c: D(1), b: 8u8, a: D(1) }, None::<D>, true);
    show!("f4"); let _ = f4(P { c: D(8), b: 2u8, a: D(2) }, Some(D(4)), false);
    show!("f4"); let _ = f4(P { a: D(0), b: 0, c: D(10) }, pick(true, Some(D(1)), None::<D>), false);
    show!("f4"); let _ = f4(P { c: D(4), b: 1u8, a: D(1) }, Some(D(1)), true);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

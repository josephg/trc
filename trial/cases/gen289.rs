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
fn f0(a0: u8, a1: u8, a2: E) -> D {
    let v1: ((u8, P), E) = ((risk(a0), P { a: D(7), b: 7, c: D(17) }), E::B(4, false));
    D(1)
}
fn f1(a0: Option<i32>, a1: Option<P>, a2: D) -> &'static str {
    ({ let mut v2: u8 = 4u8; "" })
}
fn f2(a0: &'static str, a1: u8, a2: D) -> (E, bool) {
    let v9: &'static str = a0;
    for v10 in 0..2u8 { let v12 = |v11: u8| { (match E::B(3u8, false) { E::A(v13) => Some(E::B(4, false)), E::B(v14, v15) if v15 => Some(E::C), _ => Some(E::B(7, true)) }) }; let _ = v12(1u8); let _ = v12(0); }
    (E::B(1, false), false)
}
fn f3(a0: &'static str, a1: Vec<bool>, a2: (u8, u8)) -> Option<usize> {
    (match Some(E::B(1, false)) { Some(v16) => Some(6usize), None => None::<usize> })
}
fn f4(a0: D, a1: Option<i32>) -> &'static str {
    p("x")
}
fn f5(a0: (bool, D)) -> Option<D> {
    Some((if true { let mut v21: u8 = 6u8; let _ = (3u8, P { a: D(0), b: 0, c: D(10) }); D(4) } else { let v22: i32 = 7; show!(8u8); D(2) }))
}
fn main() {
    show!("f0"); let _ = f0((P { a: D(6), b: 6, c: D(16) }).b, 8u8, E::A(D(0)));
    show!("f0"); let _ = f0(pick(true, 1u8, 0u8), 3u8, E::C);
    show!("f0"); let _ = f0(((7u8 + 4u8) % 60), 3u8, E::A(D(6)));
    show!("f0"); let _ = f0(((5usize) as u8), ({ show!("yy"); 8u8 }), E::B(4, false));
    show!("f1"); let _ = f1((Some(6u8)).map(|v3| 6), None::<P>, D(7));
    show!("f1"); let _ = f1(Some(4), (match Some(D(0)) { Some(v4) => None::<P>, None => Some(P { a: D(3), b: 3, c: D(13) }) }), D(8));
    show!("f1"); let _ = f1((Some(0u8)).map(|v5| 5), Some(P { a: D(1), b: 1, c: D(11) }), D(7));
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v6) => Some(8), E::B(v7, v8) if v8 => Some(1), _ => Some(2) }), Some(P { a: D(7), b: 7, c: D(17) }), D(8));
    show!("f2"); let _ = f2(p("x"), ((7u8 + 4u8) % 60), D(5));
    show!("f2"); let _ = f2(p(""), ((7u8) * 0u8 % 20), D(1));
    show!("f2"); let _ = f2("x", p(0u8), D(6));
    show!("f2"); let _ = f2(app(|_| "x", 8u8), 6u8, D(7));
    show!("f3"); let _ = f3((if true { let _ = None::<D>; "yy" } else { "yy" }), Vec::<bool>::new(), (3u8, 8u8));
    show!("f3"); let _ = f3(p(""), (match E::C { E::A(v17) => Vec::<bool>::new(), E::B(v18, v19) if v19 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), (7u8, 8u8));
    show!("f3"); let _ = f3(p(""), Vec::<bool>::new(), (8u8, 4u8));
    show!("f3"); let _ = f3(app(|_| "", 5u8), Vec::<bool>::new(), (5u8, 7u8));
    show!("f4"); let _ = f4(D(5u8), (Some(8u8)).map(|v20| 2));
    show!("f4"); let _ = f4(D(1u8), Some(2));
    show!("f4"); let _ = f4(once(|| D(4)), Some(5));
    show!("f4"); let _ = f4(f0(6u8, 3u8, E::B(4, false)), Some(5));
    show!("f5"); let _ = f5((true, D(2)));
    show!("f5"); let _ = f5((match None::<&'static str> { Some(v23) => (false, D(6)), None => (true, D(3)) }));
    show!("f5"); let _ = f5(pick(false, (true, D(8)), (true, D(7))));
    show!("f5"); let _ = f5((false, D(7)));
}

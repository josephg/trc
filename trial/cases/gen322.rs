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
fn f0(a0: D, a1: u8) -> u8 {
    (((a1 * 0u8 % 20) + app(|_| a1, 3u8)) % 60)
}
fn f1(a0: (u8, i32)) -> (D, D) {
    (D(8u8), D(7))
}
fn f2(a0: u8, a1: E) -> D {
    let _ = P { c: (match a1 { E::A(v3) => D(7u8), E::B(v4, v5) if v5 => (if v5 { D(7) } else { D(2) }), _ => D(5) }), b: a0, a: D(5) };
    D(1)
}
fn f3() -> P {
    P { c: D(5u8), b: 6u8, a: D(1) }
}
fn f4(a0: (u8, usize)) -> i32 {
    show!(p("x"));
    let mut v13: i32 = (match ({ ({ if let Some(v8) = app(|_| Some(E::C), 8u8) { let mut v9: D = (P { a: D(1), b: 1, c: D(11) }).a; } E::C }) }) { E::A(v10) => 2, E::B(v11, v12) if v12 => 1, _ => 0 });
    v13
}
fn f5(a0: Option<bool>, a1: Vec<E>) -> Option<u8> {
    if true { return ({ None::<u8> }); }
    show!((((once(|| 2usize)) < (match E::B(4, false) { E::A(v14) => 5usize, E::B(v15, v16) if v16 => 8usize, _ => 8usize })) || (true || ({ true }))));
    let _ = a0;
    (Some(2u8)).map(|v17| app(|_| 5u8, 1u8))
}
fn main() {
    show!("f0"); let _ = f0(D(4u8), once(|| 2u8));
    show!("f0"); let _ = f0(mk(5u8), (2 as u8));
    show!("f0"); let _ = f0((P { a: D(2), b: 2, c: D(12) }).c, p(7u8));
    show!("f0"); let _ = f0((match Some(E::B(4, false)) { Some(v1) => D(5), None => D(0) }), 5u8);
    show!("f1"); let _ = f1((match None::<(u8, u8)> { Some(v2) => (8u8, 0), None => (6u8, 6) }));
    show!("f1"); let _ = f1(app(|_| (3u8, 4), 2u8));
    show!("f1"); let _ = f1((1u8, 0));
    show!("f1"); let _ = f1((5u8, 2));
    show!("f2"); let _ = f2(((5usize) as u8), E::A(D(1)));
    show!("f2"); let _ = f2(p(8u8), (match Some(8u8) { Some(v6) => E::B(7, true), None => E::A(D(3)) }));
    show!("f2"); let _ = f2(((3u8 + 3u8) % 60), E::A(D(6)));
    show!("f2"); let _ = f2((P { a: D(7), b: 7, c: D(17) }).b, (match None::<u8> { Some(v7) => E::C, None => E::B(1, false) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(false, (4u8, 7usize), (8u8, 1usize)));
    show!("f4"); let _ = f4((0u8, 4usize));
    show!("f4"); let _ = f4((2u8, 6usize));
    show!("f4"); let _ = f4((6u8, 6usize));
    show!("f5"); let _ = f5((match None::<&'static str> { Some(v18) => Some(true), None => Some(true) }), Vec::<E>::new());
    show!("f5"); let _ = f5(None::<bool>, (match Some(false) { Some(v19) => Vec::<E>::new(), None => Vec::<E>::new() }));
    show!("f5"); let _ = f5(Some(true), Vec::<E>::new());
    show!("f5"); let _ = f5(None::<bool>, (if true { let mut v20: Vec<(&'static str, bool)> = Vec::<(&'static str, bool)>::new(); Vec::<E>::new() } else { Vec::<E>::new() }));
}

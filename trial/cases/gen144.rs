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
fn f0(a0: Vec<u8>, a1: D, a2: u8) -> E {
    let v1: bool = ({ ({ true }) });
    ({ show!(""); E::C })
}
fn f1() -> &'static str {
    p("")
}
fn f2() -> D {
    let _ = (match ({ let _ = (if (match Some(Some(3u8)) { Some(v8) => (false || false), None => (match None::<Vec<D>> { Some(v9) => false, None => true }) }) { E::C } else { let mut v10: usize = 0usize; E::C }); Some(3u8) }).map(|v7| 4u8) { Some(v11) => E::B(1, false), None => E::C });
    D(4)
}
fn f3() -> E {
    E::A(mk(4u8))
}
fn f4(a0: u8, a1: E) -> D {
    show!(p(""));
    let v12: (usize, usize) = (3usize, 4usize);
    D(4)
}
fn f5(a0: E) -> bool {
    (true && false)
}
fn main() {
    show!("f0"); let _ = f0(Vec::<u8>::new(), (if true { let _ = Vec::<&'static str>::new(); D(2) } else { for v2 in 0..3u8 { for v3 in 0..4u8 { show!(3usize);
    let _ = Some(P { a: D(6), b: 6, c: D(16) }); }
    let _ = E::A(D(6)); } let v4: (D, (usize, &'static str)) = (D(5), (2usize, "x")); D(2) }), 6u8);
    show!("f0"); let _ = f0(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), D(0), 7u8);
    show!("f0"); let _ = f0(({ let mut v5: Vec<u8> = Vec::new(); v5.push(4u8); v5 }), mk(8u8), 4u8);
    show!("f0"); let _ = f0(({ let mut v6: Vec<u8> = Vec::new(); v6.push(5u8); v6 }), once(|| D(7)), 5u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((P { a: D(6), b: 6, c: D(16) }).b, E::A(D(8)));
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v13) => 7u8, E::B(v14, v15) if v15 => v14, _ => 7u8 }), E::C);
    show!("f4"); let _ = f4(app(|_| 0u8, 1u8), (if true { let v16: Vec<D> = Vec::<D>::new(); E::C } else { if true { if false { let mut v17: E = E::A(D(6));
    let _ = D(0); } } else { let _ = None::<D>; } E::C }));
    show!("f4"); let _ = f4(pick(false, 0u8, 3u8), E::B(7, true));
    show!("f5"); let _ = f5(once(|| E::C));
    show!("f5"); let _ = f5(({ let mut v18: Vec<bool> = Vec::<bool>::new(); E::C }));
    show!("f5"); let _ = f5(E::A(D(0)));
    show!("f5"); let _ = f5(E::A(D(1)));
}

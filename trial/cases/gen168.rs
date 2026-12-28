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
fn f0(a0: u8, a1: (u8, D)) -> D {
    let _ = pick(!({ true }), None::<bool>, Some(true));
    D(4)
}
fn f1(a0: i32) -> usize {
    ((once(|| 3usize) + ("").len()) % 60)
}
fn f2(a0: i32, a1: &'static str, a2: Option<usize>) -> D {
    let _ = (P { c: once(|| D(1)), b: risk(3u8), a: app(|_| D(7), 1u8) }).c;
    D(5)
}
fn f3(a0: usize) -> P {
    let _ = (match Some(Some(P { a: D(4), b: 4, c: D(14) })) { Some(v5) => P { a: D(4), b: 4, c: D(14) }, None => P { c: D(7), b: 7u8, a: D(5) } }).c;
    let v6: Option<P> = pick(((!true) && true), ({ if (true && true) { return P { a: D(8), b: 8, c: D(18) }; } Some(P { a: D(1), b: 1, c: D(11) }) }), None::<P>);
    P { a: D(3), b: 3, c: D(13) }
}
fn f4(a0: u8, a1: &'static str) -> &'static str {
    if ((3usize) < (5usize)) { return a1; }
    for v8 in 0..3u8 { if (match Some(D(6)) { Some(v9) => false, None => false }) { let v13: E = E::A(D((match E::B(1, false) { E::A(v10) => 8u8, E::B(v11, v12) if v12 => 0u8, _ => v8 }))); } else { for v14 in 0..4u8 { for v15 in 0..2u8 { if (match E::C { E::A(v16) => true, E::B(v17, v18) if v18 => v18, _ => true }) { break }     let v22: Option<Option<u8>> = Some(((Some(5u8)).map(|v20| a0)).map(|v19| (match Some(Some(D(1))) { Some(v21) => 8u8, None => v15 }))); }
    let v23: u8 = pick(((5u8) < a0), v14, (if true { v8 } else { a0 })); } }
    let v25: Option<Vec<D>> = Some(pick(({ let mut v24: u8 = v8; true }), pick(true, Vec::<D>::new(), Vec::<D>::new()), Vec::<D>::new())); }
    a1
}
fn f5(a0: (u8, E)) -> P {
    (match E::B(1u8, false) { E::A(v29) => P { a: D(7), b: 7, c: D(17) }, E::B(v30, v31) if v31 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(5), b: 5, c: D(15) } })
}
fn main() {
    show!("f0"); let _ = f0((1 as u8), (5u8, D(0)));
    show!("f0"); let _ = f0(app(|_| 1u8, 1u8), (match Some(3) { Some(v1) => (2u8, D(3)), None => (0u8, D(5)) }));
    show!("f0"); let _ = f0((if false { 8u8 } else { 6u8 }), (5u8, D(8)));
    show!("f0"); let _ = f0(pick(false, 2u8, 7u8), (2u8, D(1)));
    show!("f1"); let _ = f1(once(|| 4));
    show!("f1"); let _ = f1(8);
    show!("f1"); let _ = f1(7);
    show!("f1"); let _ = f1(pick(true, 0, 1));
    show!("f2"); let _ = f2(6, p("yy"), Some(2usize));
    show!("f2"); let _ = f2(pick(false, 3, 6), "x", Some(3usize));
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v2) => 3, E::B(v3, v4) if v4 => 6, _ => 4 }), "", Some(6usize));
    show!("f2"); let _ = f2((5 * 3 % 20), p("x"), Some(0usize));
    show!("f3"); let _ = f3(("").len());
    show!("f3"); let _ = f3(p(8usize));
    show!("f3"); let _ = f3(pick(false, 8usize, 4usize));
    show!("f3"); let _ = f3((match Some(Vec::<u8>::new()) { Some(v7) => 7usize, None => 1usize }));
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v26) => 1u8, E::B(v27, v28) if v28 => v27, _ => 3u8 }), "x");
    show!("f4"); let _ = f4(((5u8 + 1u8) % 60), "x");
    show!("f4"); let _ = f4(7u8, app(|_| "x", 3u8));
    show!("f4"); let _ = f4(({ 5u8 }), p("yy"));
    show!("f5"); let _ = f5((5u8, E::A(D(0))));
    show!("f5"); let _ = f5(({ let v32: u8 = 8u8; let _ = (5, 3); (4u8, E::C) }));
    show!("f5"); let _ = f5((3u8, E::B(7, true)));
    show!("f5"); let _ = f5((6u8, E::C));
}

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
fn f0(a0: u8, a1: u8, a2: D) -> (u8, P) {
    (a0, ({ let mut v1: (Option<E>, &'static str) = (None::<E>, "yy"); P { a: D(4), b: 4, c: D(14) } }))
}
fn f1(a0: u8, a1: (bool, u8), a2: E) -> bool {
    !(match Some(P { a: D(2), b: 2, c: D(12) }) { Some(v5) => false, None => false })
}
fn f2(a0: P, a1: (D, u8)) -> u8 {
    3u8
}
fn f3() -> usize {
    let v17: D = pick(((4usize) == (match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v16) => 7usize, None => 1usize })), D(p(5u8)), D(0));
    8usize
}
fn f4(a0: D, a1: Vec<u8>, a2: D) -> u8 {
    let _ = Some(a2);
    pick((match Some("x") { Some(v18) => true, None => true }), 1u8, 0u8)
}
fn f5(a0: (E, &'static str)) -> E {
    show!((match ({ E::A(D(6)) }) { E::A(v22) => (match E::A(v22) { E::A(v25) => f3(), E::B(v26, v27) if v27 => 7usize, _ => ((2usize) * 4usize % 20) }), E::B(v23, v24) if v24 => ({ let v28: (Vec<P>, Vec<P>) = ({ let _ = Vec::<i32>::new(); (Vec::<P>::new(), Vec::<P>::new()) }); "yy" }).len(), _ => 5usize }));
    E::A(D(6))
}
fn main() {
    show!("f0"); let _ = f0(((6u8 + 8u8) % 60), 8u8, D(3));
    show!("f0"); let _ = f0(((4u8 + 0u8) % 60), 1u8, D(5));
    show!("f0"); let _ = f0(risk(5u8), ((2u8 + 6u8) % 60), D(6));
    show!("f0"); let _ = f0(risk(6u8), (match E::B(7, true) { E::A(v2) => 6u8, E::B(v3, v4) if v4 => v3, _ => 5u8 }), D(0));
    show!("f1"); let _ = f1((match E::B(1, false) { E::A(v6) => 3u8, E::B(v7, v8) if v8 => 1u8, _ => 7u8 }), (true, 7u8), E::C);
    show!("f1"); let _ = f1(pick(true, 0u8, 6u8), (true, 1u8), E::A(D(6)));
    show!("f1"); let _ = f1(size(D(4)), (true, 5u8), E::A(D(6)));
    show!("f1"); let _ = f1(({ 4u8 }), (match E::B(4, false) { E::A(v9) => (true, 6u8), E::B(v10, v11) if v11 => (false, 6u8), _ => (true, 2u8) }), E::B(4, false));
    show!("f2"); let _ = f2((match Some(E::A(D(3))) { Some(v12) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(4), b: 4, c: D(14) } }), (D(5), 7u8));
    show!("f2"); let _ = f2(pick(true, P { a: D(7), b: 7, c: D(17) }, P { a: D(5), b: 5, c: D(15) }), (D(8), 3u8));
    show!("f2"); let _ = f2(P { c: D(8), b: 4u8, a: D(2) }, (D(0), 1u8));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v13) => P { a: D(3), b: 3, c: D(13) }, E::B(v14, v15) if v15 => P { a: D(6), b: 6, c: D(16) }, _ => P { a: D(6), b: 6, c: D(16) } }), (D(4), 2u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(app(|_| D(6), 0u8), pick(true, Vec::<u8>::new(), Vec::<u8>::new()), D(2));
    show!("f4"); let _ = f4(D(7), ({ let mut v19: Vec<u8> = Vec::new(); v19.push(8u8); v19 }), D(3));
    show!("f4"); let _ = f4(once(|| D(2)), (match Some(D(6)) { Some(v20) => Vec::<u8>::new(), None => Vec::<u8>::new() }), D(0));
    show!("f4"); let _ = f4(D(0u8), ({ let mut v21: Vec<u8> = Vec::new(); v21.push(5u8); v21 }), D(7));
    show!("f5"); let _ = f5((match E::C { E::A(v29) => (E::B(1, false), "x"), E::B(v30, v31) if v31 => (E::B(1, false), ""), _ => (E::B(4, false), "yy") }));
    show!("f5"); let _ = f5(pick(false, (E::A(D(0)), ""), (E::A(D(3)), "x")));
    show!("f5"); let _ = f5((E::C, ""));
    show!("f5"); let _ = f5((E::A(D(6)), "x"));
}

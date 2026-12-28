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
fn f0(a0: P, a1: (i32, D)) -> bool {
    if (false || true) { return (true || false); }
    true
}
fn f1(a0: P, a1: E) -> bool {
    let mut v6: (u8, P) = ((match a1 { E::A(v3) => 1u8, E::B(v4, v5) if v5 => 4u8, _ => 7u8 }), P { a: D(3), b: 3, c: D(13) });
    if ({ ({ let mut v7: &'static str = pick(f0(P { c: D(7), b: 1u8, a: D(2) }, (0, D(8))), "x", ""); false }) }) { if false { return false; }
    let _ = E::C; }
    false
}
fn f2(a0: (D, D)) -> D {
    once(|| app(|_| D(0), 6u8))
}
fn f3() -> u8 {
    let v13 = |v12: u8| { let v15 = |v14: u8| { let v17 = |v16: u8| { show!("x"); Some(false) }; let _ = v17(4u8); let _ = v17(6); D(5) }; let _ = v15(3u8); let _ = v15(0); E::A(D(0)) }; let _ = v13(5u8); let _ = v13(2);
    3u8
}
fn f4(a0: D, a1: usize, a2: i32) -> Vec<D> {
    let _ = (match pick(({ false }), E::A(a0), (match E::A(D(6)) { E::A(v18) => E::B(4, false), E::B(v19, v20) if v20 => E::C, _ => E::C })) { E::A(v21) => E::B(1u8, true), E::B(v22, v23) if v23 => E::A(D(3)), _ => E::C });
    Vec::<D>::new()
}
fn f5(a0: Vec<E>, a1: i32) -> u8 {
    let _ = (match (match Some(Vec::<bool>::new()) { Some(v24) => once(|| E::A(D(6))), None => E::B(5u8, true) }) { E::A(v25) => ((match None::<D> { Some(v28) => v28, None => D(3) }), 1u8), E::B(v26, v27) if v27 => (D(2u8), v26), _ => (D(2), 5u8) });
    0u8
}
fn main() {
    show!("f0"); let _ = f0((match Some(1u8) { Some(v1) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(5), b: 5, c: D(15) } }), (2, D(4)));
    show!("f0"); let _ = f0(P { c: D(5), b: 4u8, a: D(1) }, (5, D(7)));
    show!("f0"); let _ = f0(P { a: D(1), b: 1, c: D(11) }, (match None::<u8> { Some(v2) => (5, D(6)), None => (1, D(6)) }));
    show!("f0"); let _ = f0(P { c: D(5), b: 2u8, a: D(8) }, (5, D(8)));
    show!("f1"); let _ = f1(P { c: D(0), b: 3u8, a: D(8) }, E::C);
    show!("f1"); let _ = f1(pick(true, P { a: D(6), b: 6, c: D(16) }, P { a: D(2), b: 2, c: D(12) }), E::B(1, false));
    show!("f1"); let _ = f1(P { c: D(4), b: 3u8, a: D(7) }, E::B(7, true));
    show!("f1"); let _ = f1((match E::C { E::A(v8) => P { a: D(7), b: 7, c: D(17) }, E::B(v9, v10) if v10 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(2), b: 2, c: D(12) } }), E::C);
    show!("f2"); let _ = f2((D(4), D(5)));
    show!("f2"); let _ = f2((D(1), D(6)));
    show!("f2"); let _ = f2((match Some(Some(E::A(D(6)))) { Some(v11) => (D(7), D(5)), None => (D(0), D(8)) }));
    show!("f2"); let _ = f2((D(8), D(7)));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ D(7) }), (if true { 3usize } else { let _ = E::C; 7usize }), 3);
    show!("f4"); let _ = f4(D(2u8), ("").len(), 0);
    show!("f4"); let _ = f4(mk(3u8), ("yy").len(), 6);
    show!("f4"); let _ = f4(mk(5u8), ((3usize + 0usize) % 60), 6);
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v29) => Vec::<E>::new(), E::B(v30, v31) if v31 => Vec::<E>::new(), _ => Vec::<E>::new() }), 2);
    show!("f5"); let _ = f5(({ let mut v32: Vec<E> = Vec::new(); v32.push(E::A(D(6))); v32 }), (match E::B(7, true) { E::A(v33) => 7, E::B(v34, v35) if v35 => 7, _ => 3 }));
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v36) => Vec::<E>::new(), E::B(v37, v38) if v38 => Vec::<E>::new(), _ => Vec::<E>::new() }), 4);
    show!("f5"); let _ = f5(once(|| Vec::<E>::new()), pick(true, 7, 6));
}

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
fn f0() -> Option<E> {
    let mut v14: i32 = (match (match (match Some(0usize) { Some(v1) => E::B(7, true), None => E::B(1, false) }) { E::A(v2) => pick(true, E::C, E::C), E::B(v3, v4) if v4 => (match E::A(D(3)) { E::A(v5) => E::B(1, false), E::B(v6, v7) if v7 => E::C, _ => E::C }), _ => pick(false, E::C, E::C) }) { E::A(v8) => (match app(|_| E::B(1, false), 2u8) { E::A(v11) => ((8u8) as i32), E::B(v12, v13) if v13 => (if v13 { 4 } else { 2 }), _ => 2 }), E::B(v9, v10) if v10 => 5, _ => 6 });
    Some(E::C)
}
fn f1(a0: P, a1: u8, a2: &'static str) -> (i32, E) {
    (2, E::C)
}
fn f2(a0: Option<u8>, a1: Vec<E>, a2: (D, D)) -> bool {
    for v15 in 0..3u8 { let mut v16: P = P { a: D(1), b: 1, c: D(11) };
    let mut v17: u8 = v15; }
    false
}
fn f3() -> Vec<E> {
    ({ let mut v25: Vec<E> = Vec::new(); v25.push(pick(true, E::B(7, true), E::A(D(3)))); v25 })
}
fn f4(a0: u8, a1: D, a2: P) -> bool {
    if ((true || true) || (!false)) { if f2(None::<u8>, Vec::<E>::new(), (D(0), D(2))) { let _ = (p(4), a1);
    let mut v26: (D, D) = (D(4), D(0)); }
    if true { let _ = ("", P { a: D(5), b: 5, c: D(15) }); } } else { let mut v27: i32 = 0; }
    false
}
fn f5(a0: P, a1: usize) -> (bool, P) {
    ((5 < 6), a0)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(P { c: D(3), b: 8u8, a: D(7) }, 8u8, "yy");
    show!("f1"); let _ = f1(P { c: D(0), b: 5u8, a: D(1) }, 5u8, "x");
    show!("f1"); let _ = f1(P { a: D(0), b: 0, c: D(10) }, 7u8, "yy");
    show!("f1"); let _ = f1(pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(2), b: 2, c: D(12) }), 3u8, "");
    show!("f2"); let _ = f2(Some(3u8), (match None::<usize> { Some(v18) => Vec::<E>::new(), None => Vec::<E>::new() }), (D(3), D(3)));
    show!("f2"); let _ = f2((if false { let mut v19: (E, (D, D)) = (E::C, (D(7), D(1))); Some(0u8) } else { let _ = Vec::<P>::new(); let _ = E::B(7, true); Some(7u8) }), Vec::<E>::new(), (D(0), D(1)));
    show!("f2"); let _ = f2(pick(true, None::<u8>, None::<u8>), Vec::<E>::new(), (D(7), D(0)));
    show!("f2"); let _ = f2(Some(8u8), (if true { Vec::<E>::new() } else { for v20 in 0..4u8 { let mut v21: bool = false;
    let v23 = |v22: u8| { let mut v24: bool = true; let _ = Vec::<usize>::new(); (1u8, 6) }; let _ = v23(0u8); let _ = v23(8); } Vec::<E>::new() }), (D(8), D(3)));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((2u8 + 8u8) % 60), D(6), P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v28) => 7u8, E::B(v29, v30) if v30 => 8u8, _ => 6u8 }), D(8), P { a: D(8), b: 8, c: D(18) });
    show!("f4"); let _ = f4(pick(false, 2u8, 0u8), D(2), P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4((match E::B(7, true) { E::A(v31) => 6u8, E::B(v32, v33) if v33 => v32, _ => 5u8 }), D(5), P { a: D(3), b: 3, c: D(13) });
    show!("f5"); let _ = f5(P { a: D(8), b: 8, c: D(18) }, ("x").len());
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v34) => P { a: D(7), b: 7, c: D(17) }, E::B(v35, v36) if v36 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(0), b: 0, c: D(10) } }), 1usize);
    show!("f5"); let _ = f5(P { c: D(5), b: 4u8, a: D(4) }, 1usize);
    show!("f5"); let _ = f5(({ P { a: D(2), b: 2, c: D(12) } }), 2usize);
}

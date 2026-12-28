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
fn f0() -> Option<D> {
    Some(D(7u8))
}
fn f1() -> Vec<D> {
    if ({ true }) { if ({ let _ = ({ let mut v6: (P, u8) = ((match ({ let mut v1: usize = 2usize; if (6 < 5) { let v2: P = P { a: D(7), b: 7, c: D(17) };
    let v4 = |v3: u8| { D(4) }; let _ = v4(4u8); let _ = v4(6); } None::<u8> }) { Some(v5) => P { a: D(1), b: 1, c: D(11) }, None => P { a: D(4), b: 4, c: D(14) } }), 4u8); None::<u8> }); false }) { show!(0u8);
    if let Some(v7) = Some(E::A(D(0))) { if let Some(v8) = None::<D> { let v9: P = P { a: D(7), b: 7, c: D(17) };
    let v11 = |v10: u8| { "x" }; let _ = v11(4u8); let _ = v11(7); }
    let _ = E::C; } } else {  }
    for v12 in 0..3u8 { let v14 = |v13: u8| { D(8) }; let _ = v14(4u8); let _ = v14(1);
    let _ = D(3); } }
    Vec::<D>::new()
}
fn f2() -> (D, &'static str) {
    (({ let mut v15: bool = false; D(5) }), "")
}
fn f3(a0: D) -> usize {
    let _ = pick(!true, ({ if let Some(v17) = Some(({ let mut v16: Vec<&'static str> = Vec::new(); v16.push(""); v16 })) { if (match E::A(D(0)) { E::A(v18) => true, E::B(v19, v20) if v20 => true, _ => false }) { return 6usize; }
    let mut v21: bool = true; } let mut v22: D = a0; P { a: D(7), b: 7, c: D(17) } }), P { a: D(4), b: 4, c: D(14) });
    7usize
}
fn f4(a0: D, a1: D, a2: E) -> E {
    let mut v26: E = (if app(|_| (match Some(Vec::<P>::new()) { Some(v23) => false, None => false }), 0u8) { ({ E::A(D(7)) }) } else { let v25: u8 = ({ (if false { let _ = (P { a: D(6), b: 6, c: D(16) }, 0u8); 5u8 } else { let v24: D = D(6); 1u8 }) }); E::B(4, false) });
    E::A(D(0))
}
fn f5(a0: Option<D>, a1: P) -> u8 {
    if let Some(v31) = (match (match Some(8u8) { Some(v29) => Some(Some(E::C)), None => None::<Option<E>> }) { Some(v30) => Some(Some(6u8)), None => Some(Some(4u8)) }) { let mut v33: bool = (((6 + (match Some(None::<D>) { Some(v32) => 0, None => 4 })) % 60) < 7);
    show!(6u8); }
    4u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(D(3));
    show!("f3"); let _ = f3(D(6u8));
    show!("f3"); let _ = f3(pick(false, D(1), D(7)));
    show!("f3"); let _ = f3(({ D(3) }));
    show!("f4"); let _ = f4(({ let mut v27: D = D(4); D(2) }), D(7), E::C);
    show!("f4"); let _ = f4((P { a: D(7), b: 7, c: D(17) }).a, (match Some(2) { Some(v28) => D(5), None => D(6) }), E::C);
    show!("f4"); let _ = f4(app(|_| D(3), 5u8), mk(2u8), E::A(D(0)));
    show!("f4"); let _ = f4(mk(1u8), D(7u8), E::C);
    show!("f5"); let _ = f5((match Some(Some(P { a: D(8), b: 8, c: D(18) })) { Some(v34) => Some(D(0)), None => None::<D> }), P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5((match E::C { E::A(v35) => Some(D(6)), E::B(v36, v37) if v37 => Some(D(4)), _ => Some(D(1)) }), P { a: D(7), b: 7, c: D(17) });
    show!("f5"); let _ = f5(({ Some(D(6)) }), (if true { let _ = Some(""); P { a: D(6), b: 6, c: D(16) } } else { P { a: D(0), b: 0, c: D(10) } }));
    show!("f5"); let _ = f5(Some(D(3)), once(|| P { a: D(3), b: 3, c: D(13) }));
}

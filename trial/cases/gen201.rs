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
fn f0() -> u8 {
    let mut v1: bool = (((pick(true, 5u8, 3u8)) < (risk(0u8))) && true);
    4u8
}
fn f1(a0: u8) -> D {
    mk((match Some(E::B(7, true)) { Some(v2) => 2u8, None => a0 }))
}
fn f2(a0: Option<D>, a1: D, a2: i32) -> Option<usize> {
    for v6 in 0..3u8 { let mut v11: Option<usize> = Some(({ let v9: D = (match (Some(7u8)).map(|v7| once(|| false)) { Some(v8) => f1(((v6 + 8u8) % 60)), None => D(v6) }); let v10: u8 = v6; 2usize }));
    for v12 in 0..2u8 { let mut v13: u8 = v12;
if (match Some(P { a: D(5), b: 5, c: D(15) }) { Some(v14) => true, None => false }) { continue }     let mut v15: P = P { c: ({ (P { a: D(0), b: 0, c: D(10) }).a }), b: v12, a: f1(7u8) }; } }
    Some(1usize)
}
fn f3(a0: (D, E), a1: i32) -> P {
    show!(p(""));
    if false { return P { c: D(7), b: 2u8, a: D(1) }; }
    P { a: D(3), b: 3, c: D(13) }
}
fn f4(a0: P, a1: (u8, P), a2: u8) -> Vec<bool> {
    ({ let mut v18: Vec<bool> = Vec::new(); v18.push(false); v18 })
}
fn f5(a0: E, a1: Vec<P>, a2: D) -> P {
    (match pick(true, Some((4, D(7))), Some((4, D(4)))) { Some(v23) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(5), b: 5, c: D(15) } })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(((1u8 + 8u8) % 60));
    show!("f1"); let _ = f1((D(8)).get());
    show!("f1"); let _ = f1(((7u8 + 1u8) % 60));
    show!("f1"); let _ = f1((match E::C { E::A(v3) => 0u8, E::B(v4, v5) if v5 => v4, _ => 5u8 }));
    show!("f2"); let _ = f2(Some(D(7)), mk(6u8), 2);
    show!("f2"); let _ = f2((match Some("yy") { Some(v16) => Some(D(1)), None => Some(D(6)) }), D(8), 5);
    show!("f2"); let _ = f2(Some(D(2)), mk(7u8), 7);
    show!("f2"); let _ = f2(Some(D(2)), mk(7u8), 2);
    show!("f3"); let _ = f3((D(3), E::B(1, false)), (if false { let _ = P { a: D(2), b: 2, c: D(12) }; let mut v17: i32 = 5; v17 } else { 5 }));
    show!("f3"); let _ = f3((D(1), E::A(D(3))), 7);
    show!("f3"); let _ = f3((D(7), E::A(D(3))), 3);
    show!("f3"); let _ = f3(pick(false, (D(1), E::C), (D(3), E::B(7, true))), 7);
    show!("f4"); let _ = f4(P { c: D(0), b: 6u8, a: D(5) }, (5u8, P { a: D(7), b: 7, c: D(17) }), 2u8);
    show!("f4"); let _ = f4(once(|| P { a: D(4), b: 4, c: D(14) }), (match E::A(D(3)) { E::A(v19) => (7u8, P { a: D(1), b: 1, c: D(11) }), E::B(v20, v21) if v21 => (8u8, P { a: D(8), b: 8, c: D(18) }), _ => (6u8, P { a: D(0), b: 0, c: D(10) }) }), 3u8);
    show!("f4"); let _ = f4(P { c: D(1), b: 5u8, a: D(8) }, (2u8, P { a: D(8), b: 8, c: D(18) }), 1u8);
    show!("f4"); let _ = f4((if true { P { a: D(7), b: 7, c: D(17) } } else { let mut v22: D = D(5); P { a: D(8), b: 8, c: D(18) } }), (1u8, P { a: D(2), b: 2, c: D(12) }), 0u8);
    show!("f5"); let _ = f5(({ let mut v24: i32 = 8; E::A(D(0)) }), Vec::<P>::new(), D(1));
    show!("f5"); let _ = f5(once(|| E::C), pick(true, Vec::<P>::new(), Vec::<P>::new()), D(4));
    show!("f5"); let _ = f5(app(|_| E::C, 7u8), ({ let mut v25: Vec<P> = Vec::new(); v25.push(P { a: D(2), b: 2, c: D(12) }); v25 }), D(8));
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v26) => E::C, E::B(v27, v28) if v28 => E::B(1, false), _ => E::B(4, false) }), Vec::<P>::new(), D(6));
}

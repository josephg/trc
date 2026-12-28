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
fn f0(a0: Option<E>, a1: u8) -> bool {
    if (if false { true } else { if let Some(v1) = Some(0) { let v2: D = D(7); } true }) { return true; }
    false
}
fn f1() -> D {
    (match (match E::B(4, false) { E::A(v5) => E::A(D(6)), E::B(v6, v7) if v7 => E::A(D(6)), _ => E::C }) { E::A(v8) => v8, E::B(v9, v10) if v10 => D(6), _ => D(8) })
}
fn f2(a0: E, a1: u8) -> i32 {
    for v11 in 0..2u8 { for v12 in 0..3u8 { let _ = Some(("x").len());
if false { continue }     let v13: i32 = 0; }
if true { continue }     let v15 = |v14: u8| { "" }; let _ = v15(0u8); let _ = v15(5); }
    7
}
fn f3() -> Option<D> {
    Some((if true { D(2) } else { D(2) }))
}
fn f4(a0: D) -> P {
    let _ = ({ let v30: (D, i32) = (if (match E::A(D(0)) { E::A(v22) => true, E::B(v23, v24) if v24 => false, _ => true }) { let _ = a0; (D(7), 0) } else { let mut v27: u8 = ({ let mut v26: bool = !({ let v25: P = P { c: f1(), b: (D(4)).eat(), a: mk(0u8) }; (7 < 7) }); 7u8 }); let v29 = |v28: u8| { D(2) }; let _ = v29(4u8); let _ = v29(1); (D(8), 4) }); (3usize, false) });
    P { a: D(3), b: 3, c: D(13) }
}
fn f5(a0: D, a1: E, a2: D) -> D {
    a0
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v3: Option<Vec<&'static str>> = None::<Vec<&'static str>>; let v4: P = P { a: D(7), b: 7, c: D(17) }; Some(E::B(4, false)) }), 4u8);
    show!("f0"); let _ = f0(Some(E::A(D(3))), risk(7u8));
    show!("f0"); let _ = f0(Some(E::B(7, true)), risk(5u8));
    show!("f0"); let _ = f0(Some(E::B(1, false)), ({ show!(8u8); 1u8 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(app(|_| E::A(D(3)), 3u8), 8u8);
    show!("f2"); let _ = f2(once(|| E::A(D(3))), (match E::A(D(3)) { E::A(v16) => 5u8, E::B(v17, v18) if v18 => 2u8, _ => 6u8 }));
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v19) => E::B(7, true), E::B(v20, v21) if v21 => E::A(D(0)), _ => E::B(4, false) }), 8u8);
    show!("f2"); let _ = f2(pick(true, E::C, E::B(1, false)), 6u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ D(7) }));
    show!("f4"); let _ = f4(D(1u8));
    show!("f4"); let _ = f4((if true { show!(7); let v31: &'static str = "yy"; D(0) } else { let _ = (D(6), E::C); let _ = P { a: D(6), b: 6, c: D(16) }; D(8) }));
    show!("f4"); let _ = f4((P { a: D(0), b: 0, c: D(10) }).c);
    show!("f5"); let _ = f5(f1(), (match E::A(D(0)) { E::A(v32) => E::A(D(6)), E::B(v33, v34) if v34 => E::C, _ => E::B(7, true) }), D(1));
    show!("f5"); let _ = f5((P { a: D(3), b: 3, c: D(13) }).a, E::A(D(4)), D(7));
    show!("f5"); let _ = f5(mk(7u8), E::B(1, false), D(0));
    show!("f5"); let _ = f5(mk(5u8), E::B(4, false), D(0));
}

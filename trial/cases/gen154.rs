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
fn f0() -> i32 {
    let _ = E::B(once(|| p(5u8)), !(match E::B(7, true) { E::A(v1) => false, E::B(v2, v3) if v3 => true, _ => true }));
    let v5 = |v4: u8| { (match E::B(4, false) { E::A(v6) => P { a: D(8), b: 8, c: D(18) }, E::B(v7, v8) if v8 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(2), b: 2, c: D(12) } }).b }; let _ = v5(0u8); let _ = v5(6);
    7
}
fn f1(a0: Option<D>, a1: (E, u8)) -> D {
    let _ = ({ let mut v9: Vec<bool> = Vec::new(); v9.push(pick(pick(false, false, true), false, false)); v9 });
    D(6)
}
fn f2(a0: P, a1: E) -> &'static str {
    let v14: Option<u8> = Some((D(1u8)).eat());
    let _ = E::A(mk(a0.b));
    let v21: Option<u8> = (if (if (match v14 { Some(v15) => false, None => false }) { ((6usize) < (6usize)) } else { let mut v16: i32 = 6; true }) { None::<u8> } else { for v17 in 0..4u8 { for v18 in 0..2u8 { let _ = D(2);
if true { break } } } let v20 = |v19: u8| { v19 }; let _ = v20(2u8); let _ = v20(6); v14 });
    "x"
}
fn f3() -> Option<D> {
    if (8 == 1) { return Some(D(0)); }
    let mut v28: &'static str = (match (if (true && true) { let v24 = |v23: u8| { P { a: D(4), b: 4, c: D(14) } }; let _ = v24(2u8); let _ = v24(5); E::A(D(3)) } else { E::A(D(3)) }) { E::A(v25) => "x", E::B(v26, v27) if v27 => "", _ => "yy" });
    Some(D(5))
}
fn f4(a0: D, a1: D, a2: i32) -> P {
    let v29: (Option<u8>, (P, E)) = pick(pick(true, true, false), (Some(3u8), (P { a: D(5), b: 5, c: D(15) }, E::C)), (None::<u8>, (P { a: D(0), b: 0, c: D(10) }, E::B(4, false))));
    P { a: D(8), b: 8, c: D(18) }
}
fn f5() -> Option<D> {
    let _ = (match None::<usize> { Some(v31) => Some(6u8), None => Some(5u8) });
    None::<D>
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(Some(D(1)), (E::B(1, false), 6u8));
    show!("f1"); let _ = f1(Some(D(4)), (match E::A(D(0)) { E::A(v10) => (E::B(4, false), 6u8), E::B(v11, v12) if v12 => (E::A(D(3)), 0u8), _ => (E::B(4, false), 4u8) }));
    show!("f1"); let _ = f1((if false { None::<D> } else { show!(2); let v13: (E, i32) = (E::A(D(3)), 0); Some(D(2)) }), (E::B(4, false), 6u8));
    show!("f1"); let _ = f1(Some(D(8)), (E::A(D(3)), 1u8));
    show!("f2"); let _ = f2(P { a: D(5), b: 5, c: D(15) }, (if true { let mut v22: bool = true; E::C } else { E::C }));
    show!("f2"); let _ = f2(P { c: D(5), b: 7u8, a: D(7) }, E::B(4, false));
    show!("f2"); let _ = f2(once(|| P { a: D(3), b: 3, c: D(13) }), E::A(D(4)));
    show!("f2"); let _ = f2(P { c: D(0), b: 7u8, a: D(8) }, E::C);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((if true { let mut v30: P = P { a: D(6), b: 6, c: D(16) }; D(5) } else { D(6) }), D(5), 8);
    show!("f4"); let _ = f4(D(2u8), f1(Some(D(3)), (E::B(1, false), 7u8)), 8);
    show!("f4"); let _ = f4(f1(None::<D>, (E::B(1, false), 8u8)), D(3), 6);
    show!("f4"); let _ = f4((P { a: D(5), b: 5, c: D(15) }).c, mk(5u8), 7);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

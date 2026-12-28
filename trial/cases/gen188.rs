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
fn f0(a0: D, a1: D, a2: D) -> P {
    let v1: u8 = 2u8;
    if (if true { if let Some(v5) = ({ (match E::B(4, false) { E::A(v2) => None::<D>, E::B(v3, v4) if v4 => Some(D(7)), _ => Some(D(3)) }) }) { if (v1 == (5u8)) { return P { c: a2, b: 6u8, a: D(1) }; } } let _ = ((Some(0u8)).map(|v7| v1)).map(|v6| (match Some(Some(5)) { Some(v8) => false, None => true })); false } else { true }) { return P { c: a1, b: v1, a: D(3) }; }
    P { a: D(6), b: 6, c: D(16) }
}
fn f1(a0: (u8, &'static str)) -> P {
    let _ = Some((true || false));
    ({ if true { let _ = (0usize, 5usize);
    let v11 = |v10: u8| { show!(false); D(4) }; let _ = v11(5u8); let _ = v11(2); } else { if true { return P { a: D(0), b: 0, c: D(10) }; } } P { a: D(5), b: 5, c: D(15) } })
}
fn f2() -> Option<bool> {
    pick(((4u8) == (1u8)), Some(true), Some(false))
}
fn f3(a0: D, a1: D) -> i32 {
    (((7 + 3) % 60) * 0 % 20)
}
fn f4() -> P {
    let mut v23: (Vec<P>, i32) = ({ if ({ false }) { return P { c: D(2), b: 2u8, a: D(2) }; } let mut v22: (Vec<E>, i32) = (({ let mut v21: Vec<E> = Vec::new(); v21.push(E::B(7, true)); v21 }), 0); (Vec::<P>::new(), 6) });
    P { a: D(2), b: 2, c: D(12) }
}
fn f5(a0: D, a1: E, a2: u8) -> Vec<D> {
    ({ let mut v24: Vec<D> = Vec::new(); v24.push(({ if false { let v25: P = P { a: D(6), b: 6, c: D(16) };
    let _ = a1; } else { let v26: i32 = 5; } a0 })); v24 })
}
fn main() {
    show!("f0"); let _ = f0(mk(1u8), (if true { show!(true); D(3) } else { D(8) }), D(0));
    show!("f0"); let _ = f0(mk(7u8), D(6u8), D(4));
    show!("f0"); let _ = f0(D(2u8), mk(3u8), D(8));
    show!("f0"); let _ = f0((if true { let mut v9: E = E::B(7, true); D(4) } else { D(3) }), D(0), D(4));
    show!("f1"); let _ = f1((8u8, "x"));
    show!("f1"); let _ = f1((match E::A(D(3)) { E::A(v12) => (6u8, ""), E::B(v13, v14) if v14 => (8u8, "x"), _ => (4u8, "") }));
    show!("f1"); let _ = f1((match Some(D(6)) { Some(v15) => (3u8, "x"), None => (0u8, "x") }));
    show!("f1"); let _ = f1((2u8, "x"));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((if true { let v17 = |v16: u8| { show!(true); (P { a: D(2), b: 2, c: D(12) }, P { a: D(4), b: 4, c: D(14) }) }; let _ = v17(4u8); let _ = v17(2); let v18: D = D(5); D(5) } else { let _ = Vec::<P>::new(); D(7) }), D(7));
    show!("f3"); let _ = f3(mk(1u8), (match Some(D(0)) { Some(v19) => D(7), None => D(5) }));
    show!("f3"); let _ = f3(mk(3u8), pick(true, D(1), D(2)));
    show!("f3"); let _ = f3(D(1u8), (if true { D(4) } else { let v20: E = E::B(1, false); D(8) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(mk(4u8), ({ E::A(D(6)) }), 4u8);
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v27) => D(6), E::B(v28, v29) if v29 => D(8), _ => D(7) }), E::C, 7u8);
    show!("f5"); let _ = f5(pick(true, D(0), D(5)), E::B(4, false), 0u8);
    show!("f5"); let _ = f5(mk(7u8), E::B(1, false), 3u8);
}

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
    if let Some(v5) = (Some(0u8)).map(|v1| (if true { show!(p("yy")); v1 } else { for v2 in 0..4u8 { let mut v3: E = E::C; } let mut v4: u8 = v1; 1u8 })) { let v6: Vec<P> = Vec::<P>::new();
    if false { let v7: D = D(3); } else { let v8: Vec<Vec<D>> = Vec::<Vec<D>>::new(); } }
    1u8
}
fn f1(a0: bool, a1: Option<bool>) -> Option<i32> {
    if ((a0 || false) && (!a0)) { let mut v9: Option<u8> = Some(f0());
    let v11 = |v10: u8| { once(|| (match None::<P> { Some(v12) => E::C, None => E::B(1, false) })) }; let _ = v11(7u8); let _ = v11(7); } else {  }
    Some(0)
}
fn f2(a0: D, a1: Option<u8>, a2: D) -> D {
    let v21: u8 = (match ({ if let Some(v17) = (match E::B(4, false) { E::A(v14) => a1, E::B(v15, v16) if v16 => a1, _ => Some(0u8) }).map(|v13| "") {  } E::C }) { E::A(v18) => 4u8, E::B(v19, v20) if v20 => 3u8, _ => 1u8 });
    a2
}
fn f3() -> Option<bool> {
    let mut v24: Vec<D> = (if !false { Some(Vec::<D>::new()) } else { let v23: usize = 4usize; Some(Vec::<D>::new()) })?;
    None::<bool>
}
fn f4() -> i32 {
    once(|| ({ show!(true); let _ = D(6); 7 }))
}
fn f5(a0: (D, u8), a1: D, a2: bool) -> (D, bool) {
    let _ = (match (if ((6usize) == (7usize)) { let _ = Some(E::B(7, true)); let mut v25: &'static str = ""; E::A(D(6)) } else { let mut v26: E = E::B(4, false); E::A(D(3)) }) { E::A(v27) => (E::A(D(3)), 5), E::B(v28, v29) if v29 => (E::B(7, true), 8), _ => (E::A(D(6)), 2) });
    (D(3), false)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((true || true), None::<bool>);
    show!("f1"); let _ = f1(((8usize) < (5usize)), Some(true));
    show!("f1"); let _ = f1((false || false), Some(true));
    show!("f1"); let _ = f1((false || true), None::<bool>);
    show!("f2"); let _ = f2(mk(1u8), Some(4u8), D(7));
    show!("f2"); let _ = f2(({ D(6) }), Some(4u8), D(3));
    show!("f2"); let _ = f2(D(6u8), pick(false, None::<u8>, None::<u8>), D(4));
    show!("f2"); let _ = f2(({ D(5) }), (Some(2u8)).map(|v22| 4u8), D(4));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(once(|| (D(4), 1u8)), (match Some(8usize) { Some(v30) => D(4), None => D(7) }), true);
    show!("f5"); let _ = f5((D(8), 6u8), D(1), false);
    show!("f5"); let _ = f5((match None::<Option<E>> { Some(v31) => (D(1), 2u8), None => (D(7), 1u8) }), D(7), false);
    show!("f5"); let _ = f5((D(6), 0u8), D(3), false);
}

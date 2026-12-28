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
fn f0(a0: bool, a1: bool, a2: u8) -> Option<&'static str> {
    let v2 = |v1: u8| { ({ show!(8); 5 }) }; let _ = v2(3u8); let _ = v2(3);
    None::<&'static str>
}
fn f1(a0: D, a1: u8, a2: P) -> D {
    show!(({ let mut v16: P = (match pick(false, E::B(3u8, false), E::B(4, false)) { E::A(v10) => (match E::B(4, false) { E::A(v13) => P { a: D(4), b: 4, c: D(14) }, E::B(v14, v15) if v15 => a2, _ => P { a: D(4), b: 4, c: D(14) } }), E::B(v11, v12) if v12 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(0), b: 0, c: D(10) } }); 3u8 }));
    D(1)
}
fn f2(a0: bool, a1: P) -> D {
    let mut v22: P = app(|_| P { c: pick(true, D(5), D(3)), b: pick(true, 6u8, 5u8), a: pick(a0, D(6), D(2)) }, 1u8);
    let mut v23: u8 = ((v22.b) * 6u8 % 20);
    pick(a0, (if a0 { for v24 in 0..4u8 { let v26 = |v25: u8| { None::<u8> }; let _ = v26(2u8); let _ = v26(7);
    v23 = 1u8; } let mut v27: usize = 4usize; D(0) } else { for v28 in 0..3u8 { let _ = P { a: D(7), b: 7, c: D(17) };
if false { continue }     show!(v23); } D(5) }), D(4))
}
fn f3(a0: &'static str, a1: P, a2: usize) -> Option<bool> {
    for v35 in 0..4u8 { let v36: u8 = v35;
if true { continue }     let mut v37: i32 = 1; }
    Some(false)
}
fn f4(a0: P, a1: usize) -> D {
    let mut v39: D = (if (false && (2 == 0)) { let v38: Option<D> = Some(D(5u8)); show!(false); D(5) } else { D(8) });
    v39
}
fn f5(a0: Option<bool>, a1: Option<usize>, a2: P) -> Vec<P> {
    ({ let mut v43: Vec<P> = Vec::new(); v43.push(P { c: D(5), b: 8u8, a: D(2) }); v43 })
}
fn main() {
    show!("f0"); let _ = f0((if false { let v4 = |v3: u8| { let mut v5: Option<&'static str> = Some("x"); 2u8 }; let _ = v4(2u8); let _ = v4(7); if true { show!(5u8);
    let mut v6: E = E::C; } true } else { show!("yy"); let v8 = |v7: u8| { let v9: usize = 5usize; let _ = None::<P>; D(0) }; let _ = v8(1u8); let _ = v8(3); true }), true, 0u8);
    show!("f0"); let _ = f0(((2usize) < (4usize)), true, 7u8);
    show!("f0"); let _ = f0(((8u8) == (6u8)), true, 3u8);
    show!("f0"); let _ = f0(((7u8) == (8u8)), false, 6u8);
    show!("f1"); let _ = f1((if true { if false { let mut v17: i32 = 8;
    let mut v18: usize = 3usize; } else {  } let v19: &'static str = "yy"; D(6) } else { D(3) }), 3u8, P { a: D(7), b: 7, c: D(17) });
    show!("f1"); let _ = f1((match None::<Vec<u8>> { Some(v20) => D(5), None => D(2) }), 7u8, P { a: D(7), b: 7, c: D(17) });
    show!("f1"); let _ = f1((P { a: D(5), b: 5, c: D(15) }).c, (if true { show!("yy"); let _ = Vec::<P>::new(); 5u8 } else { if false { show!(4usize);
    let mut v21: i32 = 1; } 0u8 }), P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1(mk(6u8), (D(1)).eat(), P { a: D(7), b: 7, c: D(17) });
    show!("f2"); let _ = f2((true && true), P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2((match E::C { E::A(v29) => true, E::B(v30, v31) if v31 => false, _ => true }), P { a: D(7), b: 7, c: D(17) });
    show!("f2"); let _ = f2(((7u8) == (3u8)), P { a: D(8), b: 8, c: D(18) });
    show!("f2"); let _ = f2(true, (match E::A(D(6)) { E::A(v32) => P { a: D(4), b: 4, c: D(14) }, E::B(v33, v34) if v34 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(6), b: 6, c: D(16) } }));
    show!("f3"); let _ = f3(p("yy"), P { c: D(7), b: 7u8, a: D(6) }, 1usize);
    show!("f3"); let _ = f3(p(""), P { a: D(6), b: 6, c: D(16) }, 7usize);
    show!("f3"); let _ = f3(once(|| ""), P { c: D(4), b: 8u8, a: D(7) }, 1usize);
    show!("f3"); let _ = f3(p("x"), P { c: D(5), b: 6u8, a: D(6) }, 1usize);
    show!("f4"); let _ = f4(({ if true { let _ = Some(E::B(4, false));
    let _ = Vec::<D>::new(); } else { let _ = E::B(1, false); } show!(7); P { a: D(7), b: 7, c: D(17) } }), 4usize);
    show!("f4"); let _ = f4(P { c: D(1), b: 7u8, a: D(3) }, 5usize);
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v40) => P { a: D(6), b: 6, c: D(16) }, E::B(v41, v42) if v42 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(7), b: 7, c: D(17) } }), 1usize);
    show!("f4"); let _ = f4(P { c: D(1), b: 5u8, a: D(3) }, 4usize);
    show!("f5"); let _ = f5((Some(6u8)).map(|v44| true), Some(8usize), P { a: D(4), b: 4, c: D(14) });
    show!("f5"); let _ = f5((match Some((D(5), D(1))) { Some(v45) => Some(true), None => None::<bool> }), None::<usize>, P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5((match E::C { E::A(v46) => None::<bool>, E::B(v47, v48) if v48 => Some(true), _ => Some(true) }), None::<usize>, P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5(({ Some(false) }), Some(8usize), P { a: D(5), b: 5, c: D(15) });
}

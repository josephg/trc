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
fn f0(a0: Vec<D>) -> (u8, D) {
    let v2 = |v1: u8| { let _ = E::A(D(3)); let v3: Vec<usize> = Vec::<usize>::new(); E::C }; let _ = v2(2u8); let _ = v2(3);
    (4u8, D(2))
}
fn f1(a0: D, a1: P, a2: D) -> u8 {
    if ((3u8) < (3u8)) { return 1u8; }
    6u8
}
fn f2() -> E {
    E::B((if false { let v8: u8 = 4u8; 5u8 } else { let mut v9: &'static str = "x"; 5u8 }), false)
}
fn f3(a0: D, a1: (usize, E)) -> u8 {
    (match (None::<u8>).map(|v10| 7u8) { Some(v11) => v11, None => 1u8 })
}
fn f4(a0: Option<bool>) -> D {
    let mut v12: u8 = (((pick(true, 3u8, 0u8)) * 8u8 % 20) * 8u8 % 20);
    (if ({ v12 = 7u8; true }) { let v13: ((E, E), D) = ((E::B(4, false), E::B(4, false)), D(3)); D(2) } else { D(2) })
}
fn f5(a0: D, a1: D, a2: D) -> u8 {
    let v26 = |v25: u8| { let _ = Some(((if true { if (match ({ let mut v27: u8 = 6u8; None::<u8> }) { Some(v28) => true, None => true }) { let _ = P { a: D(6), b: 6, c: D(16) };
    let mut v29: u8 = v25; } false } else { let mut v30: D = D(4); let _ = D(2); true }) || true)); if true { let _ = E::A(D(3));
    let _ = E::C; } Some(4u8) }; let _ = v26(8u8); let _ = v26(0);
    4u8
}
fn main() {
    show!("f0"); let _ = f0((if true { Vec::<D>::new() } else { let mut v4: P = P { a: D(2), b: 2, c: D(12) }; show!(false); Vec::<D>::new() }));
    show!("f0"); let _ = f0(pick(false, Vec::<D>::new(), Vec::<D>::new()));
    show!("f0"); let _ = f0(({ let mut v5: Vec<D> = Vec::new(); v5.push(D(4)); v5 }));
    show!("f0"); let _ = f0((match Some(D(3)) { Some(v6) => Vec::<D>::new(), None => Vec::<D>::new() }));
    show!("f1"); let _ = f1(pick(false, D(3), D(6)), P { a: D(1), b: 1, c: D(11) }, D(0));
    show!("f1"); let _ = f1((match None::<i32> { Some(v7) => D(5), None => D(1) }), P { a: D(0), b: 0, c: D(10) }, D(0));
    show!("f1"); let _ = f1(mk(1u8), P { c: D(4), b: 4u8, a: D(6) }, D(0));
    show!("f1"); let _ = f1(({ D(4) }), P { c: D(4), b: 2u8, a: D(4) }, D(0));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(D(1u8), (0usize, E::A(D(6))));
    show!("f3"); let _ = f3(mk(4u8), (2usize, E::C));
    show!("f3"); let _ = f3(({ D(7) }), (2usize, E::A(D(6))));
    show!("f3"); let _ = f3((if true { let _ = (P { a: D(2), b: 2, c: D(12) }, 1usize); D(6) } else { D(0) }), (6usize, E::B(4, false)));
    show!("f4"); let _ = f4(({ for v14 in 0..3u8 { show!(7usize);
    if true { if true { let _ = Vec::<E>::new(); } else { show!(true); }
    let mut v15: u8 = v14; } } let _ = Vec::<E>::new(); Some(false) }));
    show!("f4"); let _ = f4((None::<u8>).map(|v16| false));
    show!("f4"); let _ = f4((match E::A(D(0)) { E::A(v17) => None::<bool>, E::B(v18, v19) if v19 => Some(false), _ => Some(true) }));
    show!("f4"); let _ = f4(({ for v20 in 0..4u8 { let v22 = |v21: u8| { let v23: u8 = 0u8; 7u8 }; let _ = v22(5u8); let _ = v22(8);
if false { break }     for v24 in 0..3u8 { show!(2usize);
if false { break }     show!(v24); } } Some(true) }));
    show!("f5"); let _ = f5((P { a: D(1), b: 1, c: D(11) }).a, f4(None::<bool>), D(5));
    show!("f5"); let _ = f5(D(6u8), mk(7u8), D(1));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).c, (match E::A(D(3)) { E::A(v31) => D(4), E::B(v32, v33) if v33 => D(4), _ => D(5) }), D(7));
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v34) => D(2), E::B(v35, v36) if v36 => D(3), _ => D(5) }), D(5), D(7));
}

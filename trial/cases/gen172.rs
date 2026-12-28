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
fn f0(a0: (u8, bool), a1: usize) -> (P, D) {
    (match E::C { E::A(v1) => (P { a: D(7), b: 7, c: D(17) }, D(8)), E::B(v2, v3) if v3 => (P { a: D(5), b: 5, c: D(15) }, D(0)), _ => (P { a: D(4), b: 4, c: D(14) }, D(4)) })
}
fn f1(a0: usize, a1: P) -> D {
    mk((match E::A(D(3)) { E::A(v5) => 5u8, E::B(v6, v7) if v7 => 4u8, _ => 7u8 }))
}
fn f2(a0: u8, a1: u8, a2: Option<u8>) -> (usize, E) {
    let v14: Vec<D> = pick((match pick(true, E::A(D(0)), E::B(4, false)) { E::A(v10) => (match None::<(&'static str, P)> { Some(v13) => false, None => true }), E::B(v11, v12) if v12 => v12, _ => false }), Vec::<D>::new(), Vec::<D>::new());
    (2usize, E::B(7, true))
}
fn f3(a0: usize) -> D {
    (P { a: D(5), b: 5, c: D(15) }).a
}
fn f4(a0: bool, a1: E, a2: E) -> usize {
    let mut v21: E = E::A(({ if let Some(v20) = pick(a0, Some(Vec::<&'static str>::new()), Some(Vec::<&'static str>::new())) { if a0 { if ((4u8) < (2u8)) { return 0usize; } }
    if a0 { return 1usize; } } D(1) }));
    8usize
}
fn f5(a0: D, a1: (bool, u8), a2: D) -> u8 {
    let _ = (match E::B(4u8, true) { E::A(v25) => pick(true, (0u8, E::A(D(3))), (4u8, E::B(1, false))), E::B(v26, v27) if v27 => pick(true, (8u8, E::C), (3u8, E::A(D(3)))), _ => (2u8, E::B(4, false)) });
    show!(((7usize) as u8));
    let mut v28: D = a2;
    let mut v34: Option<Option<P>> = (match (match (Some(6u8)).map(|v29| 2u8) { Some(v30) => E::A(D(6)), None => E::B(8u8, true) }) { E::A(v31) => Some(Some(P { a: D(1), b: 1, c: D(11) })), E::B(v32, v33) if v33 => Some(None::<P>), _ => Some(None::<P>) });
    6u8
}
fn main() {
    show!("f0"); let _ = f0((2u8, true), 5usize);
    show!("f0"); let _ = f0((0u8, true), 2usize);
    show!("f0"); let _ = f0((if true { (4u8, false) } else { let v4: i32 = 2; (8u8, true) }), 6usize);
    show!("f0"); let _ = f0((4u8, false), 2usize);
    show!("f1"); let _ = f1(((2usize + 5usize) % 60), P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(app(|_| 6usize, 3u8), app(|_| P { a: D(5), b: 5, c: D(15) }, 3u8));
    show!("f1"); let _ = f1(({ let _ = Vec::<i32>::new(); let mut v8: E = E::A(D(6)); 6usize }), P { a: D(8), b: 8, c: D(18) });
    show!("f1"); let _ = f1((match None::<u8> { Some(v9) => 4usize, None => 5usize }), P { a: D(8), b: 8, c: D(18) });
    show!("f2"); let _ = f2(pick(true, 6u8, 3u8), 1u8, Some(0u8));
    show!("f2"); let _ = f2(once(|| 7u8), (if true { let mut v15: E = E::B(4, false); 3u8 } else { 5u8 }), Some(5u8));
    show!("f2"); let _ = f2(8u8, (match Some(P { a: D(7), b: 7, c: D(17) }) { Some(v16) => 6u8, None => 7u8 }), None::<u8>);
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v17) => 5u8, E::B(v18, v19) if v19 => 6u8, _ => 7u8 }), 3u8, None::<u8>);
    show!("f3"); let _ = f3(4usize);
    show!("f3"); let _ = f3(((7usize + 7usize) % 60));
    show!("f3"); let _ = f3(pick(false, 4usize, 5usize));
    show!("f3"); let _ = f3(((5u8) as usize));
    show!("f4"); let _ = f4(once(|| false), ({ let mut v22: &'static str = "yy"; let mut v23: Option<D> = Some(D(0)); E::C }), E::C);
    show!("f4"); let _ = f4(((1usize) == (0usize)), E::C, E::C);
    show!("f4"); let _ = f4((match Some(Some(E::A(D(0)))) { Some(v24) => true, None => true }), E::C, E::A(D(0)));
    show!("f4"); let _ = f4(((7usize) == (6usize)), E::B(7, true), E::A(D(0)));
    show!("f5"); let _ = f5(mk(4u8), once(|| (true, 6u8)), D(7));
    show!("f5"); let _ = f5(mk(3u8), (false, 2u8), D(3));
    show!("f5"); let _ = f5((P { a: D(1), b: 1, c: D(11) }).c, (true, 1u8), D(7));
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v35) => D(5), E::B(v36, v37) if v37 => D(2), _ => D(3) }), (false, 8u8), D(6));
}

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
fn f0(a0: Option<u8>, a1: Vec<P>, a2: (P, E)) -> Option<u8> {
    a0
}
fn f1(a0: D, a1: Vec<u8>, a2: D) -> bool {
    ({ true })
}
fn f2(a0: bool) -> E {
    let v14: (P, (D, usize)) = ((if (false && false) { app(|_| P { a: D(6), b: 6, c: D(16) }, 8u8) } else { let v12: (Option<u8>, E) = ({ if a0 { return E::C; } (None::<u8>, E::C) }); let mut v13: D = D(4); P { a: D(4), b: 4, c: D(14) } }), (D(1), 2usize));
    E::B(4, false)
}
fn f3(a0: bool) -> (u8, u8) {
    pick(a0, (match None::<Vec<usize>> { Some(v16) => (4u8, 2u8), None => (4u8, 4u8) }), (6u8, 6u8))
}
fn f4() -> usize {
    let mut v18: E = E::B((pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(8), b: 8, c: D(18) })).b, true);
    1usize
}
fn f5(a0: usize) -> P {
    let _ = (match (if ((0u8) < (2u8)) { (Some(3u8)).map(|v19| 3) } else { let mut v21: usize = (match Some((4u8, false)) { Some(v20) => a0, None => ((a0 + app(|_| 8usize, 2u8)) % 60) }); if false { return P { a: D(2), b: 2, c: D(12) }; } Some(7) }) { Some(v22) => E::C, None => E::A(D(6)) });
    P { a: D(3), b: 3, c: D(13) }
}
fn main() {
    show!("f0"); let _ = f0((match E::B(4, false) { E::A(v1) => None::<u8>, E::B(v2, v3) if v3 => Some(6u8), _ => Some(5u8) }), Vec::<P>::new(), (P { a: D(1), b: 1, c: D(11) }, E::A(D(3))));
    show!("f0"); let _ = f0(pick(false, Some(7u8), Some(0u8)), Vec::<P>::new(), (P { a: D(5), b: 5, c: D(15) }, E::A(D(6))));
    show!("f0"); let _ = f0(pick(false, Some(8u8), Some(2u8)), Vec::<P>::new(), (P { a: D(2), b: 2, c: D(12) }, E::C));
    show!("f0"); let _ = f0((if true { None::<u8> } else { Some(8u8) }), Vec::<P>::new(), (P { a: D(5), b: 5, c: D(15) }, E::C));
    show!("f1"); let _ = f1(D(3u8), (match E::C { E::A(v4) => Vec::<u8>::new(), E::B(v5, v6) if v6 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), D(8));
    show!("f1"); let _ = f1(mk(7u8), ({ let mut v7: Vec<u8> = Vec::new(); v7.push(8u8); v7 }), D(2));
    show!("f1"); let _ = f1((match E::A(D(0)) { E::A(v8) => D(8), E::B(v9, v10) if v10 => D(1), _ => D(2) }), Vec::<u8>::new(), D(3));
    show!("f1"); let _ = f1(D(5), ({ let mut v11: Vec<u8> = Vec::new(); v11.push(3u8); v11 }), D(3));
    show!("f2"); let _ = f2(true);
    show!("f2"); let _ = f2((match Some("") { Some(v15) => true, None => false }));
    show!("f2"); let _ = f2(f1(D(6), Vec::<u8>::new(), D(1)));
    show!("f2"); let _ = f2(!false);
    show!("f3"); let _ = f3((match None::<D> { Some(v17) => true, None => true }));
    show!("f3"); let _ = f3((false || true));
    show!("f3"); let _ = f3(((0usize) < (2usize)));
    show!("f3"); let _ = f3((false && false));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match Some(D(3)) { Some(v23) => 6usize, None => 2usize }));
    show!("f5"); let _ = f5(6usize);
    show!("f5"); let _ = f5((4 as usize));
    show!("f5"); let _ = f5((match Some(Vec::<E>::new()) { Some(v24) => 8usize, None => 6usize }));
}

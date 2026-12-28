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
fn f0(a0: bool, a1: Option<E>, a2: Option<u8>) -> Option<u8> {
    if (if ({ let mut v1: E = E::B(6u8, a0); a0 }) { (false && a0) } else { let mut v2: P = P { a: D(2), b: 2, c: D(12) }; if a0 { return a2; } true }) { let _ = (D(3), 1);
    if true { return Some(2u8); } } else { let v4 = |v3: u8| { let mut v5: D = D(6); true }; let _ = v4(1u8); let _ = v4(7); }
    a2
}
fn f1(a0: (bool, E), a1: u8, a2: &'static str) -> u8 {
    if (if true { false } else { if ({ (3 < 3) }) { let v7: usize = ((("x").len() + 8usize) % 60);
    let _ = D(8); } else { let v8: usize = 3usize; } let v9: (D, &'static str) = (D(5), ""); false }) { return 3u8; }
    a1
}
fn f2(a0: Vec<usize>, a1: usize, a2: E) -> Vec<bool> {
    let _ = ({ let mut v10: &'static str = p("x"); D(0u8) });
    Vec::<bool>::new()
}
fn f3(a0: D, a1: P) -> (D, u8) {
    ({ (match Some(D(3)) { Some(v14) => (D(1), 7u8), None => (D(2), 7u8) }) })
}
fn f4(a0: Vec<D>, a1: i32, a2: u8) -> &'static str {
    ""
}
fn f5(a0: Option<D>, a1: usize) -> usize {
    a1
}
fn main() {
    show!("f0"); let _ = f0((true || true), Some(E::C), None::<u8>);
    show!("f0"); let _ = f0(pick(true, false, true), Some(E::C), Some(7u8));
    show!("f0"); let _ = f0((match Some(D(2)) { Some(v6) => true, None => false }), Some(E::B(4, false)), None::<u8>);
    show!("f0"); let _ = f0(((7u8) == (3u8)), None::<E>, Some(8u8));
    show!("f1"); let _ = f1((false, E::A(D(6))), 6u8, "x");
    show!("f1"); let _ = f1(({ let _ = D(0); (true, E::C) }), 4u8, "");
    show!("f1"); let _ = f1((true, E::C), 8u8, "");
    show!("f1"); let _ = f1(pick(true, (false, E::A(D(3))), (false, E::A(D(6)))), 8u8, "x");
    show!("f2"); let _ = f2(({ let mut v11: Vec<usize> = Vec::new(); v11.push(5usize); v11 }), 8usize, E::B(1, false));
    show!("f2"); let _ = f2(({ let mut v12: Vec<usize> = Vec::new(); v12.push(4usize); v12 }), 0usize, E::A(D(0)));
    show!("f2"); let _ = f2(app(|_| Vec::<usize>::new(), 1u8), pick(false, 6usize, 7usize), E::C);
    show!("f2"); let _ = f2(({ let mut v13: Vec<usize> = Vec::new(); v13.push(0usize); v13 }), 2usize, E::A(D(0)));
    show!("f3"); let _ = f3(D(7u8), P { c: D(4), b: 3u8, a: D(1) });
    show!("f3"); let _ = f3(once(|| D(2)), P { c: D(2), b: 8u8, a: D(1) });
    show!("f3"); let _ = f3((match None::<Option<E>> { Some(v15) => D(1), None => D(5) }), P { a: D(1), b: 1, c: D(11) });
    show!("f3"); let _ = f3(mk(3u8), P { c: D(0), b: 2u8, a: D(0) });
    show!("f4"); let _ = f4(({ let mut v16: Vec<D> = Vec::new(); v16.push(D(8)); v16 }), ((1 + 2) % 60), 2u8);
    show!("f4"); let _ = f4(({ let mut v17: Vec<D> = Vec::new(); v17.push(D(2)); v17 }), 0, 5u8);
    show!("f4"); let _ = f4(pick(true, Vec::<D>::new(), Vec::<D>::new()), 0, 5u8);
    show!("f4"); let _ = f4(({ let mut v18: Vec<D> = Vec::new(); v18.push(D(7)); v18 }), (match E::C { E::A(v19) => 0, E::B(v20, v21) if v21 => 8, _ => 2 }), 0u8);
    show!("f5"); let _ = f5((match E::C { E::A(v22) => None::<D>, E::B(v23, v24) if v24 => Some(D(8)), _ => Some(D(8)) }), 3usize);
    show!("f5"); let _ = f5((match Some("x") { Some(v25) => Some(D(5)), None => Some(D(2)) }), 0usize);
    show!("f5"); let _ = f5(Some(D(0)), (if false { 0usize } else { 1usize }));
    show!("f5"); let _ = f5((if true { if false { let _ = Vec::<&'static str>::new();
    let _ = Vec::<D>::new(); } None::<D> } else { let _ = D(4); None::<D> }), 7usize);
}

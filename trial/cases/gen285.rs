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
fn f0() -> bool {
    let mut v9: u8 = (if (({ 2usize }) < (6usize)) { if ((5u8) < (1u8)) { return ({ if ((match Some((4, 4)) { Some(v1) => false, None => true }) || true) { let mut v2: usize = 1usize;
    if let Some(v3) = None::<u8> { let v4: P = P { a: D(8), b: 8, c: D(18) };
    for v5 in 0..3u8 { let v6: Vec<E> = Vec::<E>::new();
    if let Some(v7) = Some(Vec::<D>::new()) { show!(false);
    for v8 in 0..4u8 { v2 = 0usize;
if true { break }     show!(4); } } } } } true }); } 8u8 } else { 3u8 });
    true
}
fn f1(a0: i32, a1: u8, a2: u8) -> usize {
    let mut v10: D = D(a2);
    (a1 as usize)
}
fn f2(a0: (u8, u8)) -> bool {
    ((false || true) && false)
}
fn f3(a0: usize, a1: &'static str) -> D {
    D(1u8)
}
fn f4() -> Vec<usize> {
    let mut v20: (P, Vec<bool>) = (match (match E::C { E::A(v14) => E::A(D(0)), E::B(v15, v16) if v16 => E::A(D(6)), _ => E::A(D(0)) }) { E::A(v17) => (P { a: D(5), b: 5, c: D(15) }, Vec::<bool>::new()), E::B(v18, v19) if v19 => (P { a: D(8), b: 8, c: D(18) }, Vec::<bool>::new()), _ => (P { a: D(8), b: 8, c: D(18) }, Vec::<bool>::new()) });
    Vec::<usize>::new()
}
fn f5() -> u8 {
    let mut v26: D = (P { c: once(|| D(6)), b: ({ let _ = pick(((match Some(Vec::<P>::new()) { Some(v21) => true, None => false }) || ({ show!(3u8); let v23 = |v22: u8| { for v24 in 0..3u8 {  } 3usize }; let _ = v23(2u8); let _ = v23(2); true })), Vec::<i32>::new(), Vec::<i32>::new()); let mut v25: P = P { a: D(1), b: 1, c: D(11) }; 6u8 }), a: D(2) }).c;
    6u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(((0u8) as i32), (match None::<P> { Some(v11) => 8u8, None => 4u8 }), 6u8);
    show!("f1"); let _ = f1(p(5), (match Some(D(0)) { Some(v12) => 3u8, None => 4u8 }), 0u8);
    show!("f1"); let _ = f1(((0 + 5) % 60), 2u8, 7u8);
    show!("f1"); let _ = f1(((1usize) as i32), ((0u8) * 1u8 % 20), 3u8);
    show!("f2"); let _ = f2((4u8, 4u8));
    show!("f2"); let _ = f2((3u8, 4u8));
    show!("f2"); let _ = f2((6u8, 0u8));
    show!("f2"); let _ = f2((2u8, 0u8));
    show!("f3"); let _ = f3(p(8usize), p(""));
    show!("f3"); let _ = f3((match Some(7u8) { Some(v13) => 7usize, None => 4usize }), "x");
    show!("f3"); let _ = f3(((5u8) as usize), p(""));
    show!("f3"); let _ = f3(0usize, once(|| ""));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

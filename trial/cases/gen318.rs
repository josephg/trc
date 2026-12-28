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
fn f0(a0: u8, a1: D) -> Vec<E> {
    show!(a0);
    let v1: (D, u8) = (D(6), a0);
    if let Some(v6) = (match E::A(D(5)) { E::A(v2) => Some(4u8), E::B(v3, v4) if v4 => (Some(4u8)).map(|v5| 8u8), _ => Some(a0) }) {  }
    let _ = ({ let mut v7: Vec<u8> = Vec::new(); v7.push(app(|_| ({ show!(p("x")); show!(a0); 6u8 }), 7u8)); v7 });
    let _ = ({ show!(p("")); once(|| (None::<u8>).map(|v8| 6usize)) });
    ({ let mut v9: Vec<E> = Vec::new(); v9.push(E::B(a0, false)); v9 })
}
fn f1(a0: D) -> D {
    let v12: Option<P> = Some(pick(true, P { a: D(6), b: 6, c: D(16) }, P { a: D(6), b: 6, c: D(16) }));
    let mut v14: Vec<(u8, u8)> = ({ let mut v13: Vec<(u8, u8)> = Vec::new(); v13.push(pick(pick(true, true, true), once(|| (6u8, 8u8)), (2u8, 7u8))); v13 });
    a0
}
fn f2(a0: u8, a1: u8) -> i32 {
    pick((match None::<E> { Some(v18) => true, None => false }), 5, 2)
}
fn f3(a0: bool, a1: P, a2: Vec<usize>) -> u8 {
    show!(app(|_| once(|| ""), 2u8));
    5u8
}
fn f4(a0: (usize, u8), a1: P, a2: D) -> (P, P) {
    (P { a: D(5), b: 5, c: D(15) }, a1)
}
fn f5(a0: Option<D>, a1: D) -> u8 {
    let v25: Option<usize> = once(|| (match (Some(8u8)).map(|v22| false) { Some(v23) => (None::<u8>).map(|v24| 0usize), None => (if false { None::<usize> } else { None::<usize> }) }));
    4u8
}
fn main() {
    show!("f0"); let _ = f0(risk(3u8), (if false { D(8) } else { show!(1usize); D(7) }));
    show!("f0"); let _ = f0((match Some(D(8)) { Some(v10) => 2u8, None => 6u8 }), D(1));
    show!("f0"); let _ = f0(p(7u8), D(7u8));
    show!("f0"); let _ = f0((P { a: D(6), b: 6, c: D(16) }).b, (match Some(D(3)) { Some(v11) => D(4), None => D(7) }));
    show!("f1"); let _ = f1(pick(true, D(5), D(0)));
    show!("f1"); let _ = f1(D(3));
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v15) => D(8), E::B(v16, v17) if v17 => D(6), _ => D(4) }));
    show!("f1"); let _ = f1(D(4u8));
    show!("f2"); let _ = f2((1 as u8), (match None::<P> { Some(v19) => 8u8, None => 4u8 }));
    show!("f2"); let _ = f2(app(|_| 6u8, 7u8), pick(false, 8u8, 2u8));
    show!("f2"); let _ = f2(({ for v20 in 0..3u8 { let _ = P { a: D(5), b: 5, c: D(15) };
if false { continue } } let v21: (Option<bool>, u8) = (None::<bool>, 6u8); 2u8 }), 5u8);
    show!("f2"); let _ = f2(({ show!(1u8); 7u8 }), 1u8);
    show!("f3"); let _ = f3(((5usize) == (6usize)), P { a: D(6), b: 6, c: D(16) }, Vec::<usize>::new());
    show!("f3"); let _ = f3(((8u8) < (7u8)), P { a: D(7), b: 7, c: D(17) }, Vec::<usize>::new());
    show!("f3"); let _ = f3(((7u8) == (4u8)), P { a: D(8), b: 8, c: D(18) }, Vec::<usize>::new());
    show!("f3"); let _ = f3(({ true }), pick(false, P { a: D(1), b: 1, c: D(11) }, P { a: D(7), b: 7, c: D(17) }), Vec::<usize>::new());
    show!("f4"); let _ = f4((2usize, 0u8), P { a: D(8), b: 8, c: D(18) }, D(0));
    show!("f4"); let _ = f4(({ (0usize, 3u8) }), pick(false, P { a: D(7), b: 7, c: D(17) }, P { a: D(0), b: 0, c: D(10) }), D(3));
    show!("f4"); let _ = f4(app(|_| (1usize, 4u8), 2u8), app(|_| P { a: D(3), b: 3, c: D(13) }, 2u8), D(0));
    show!("f4"); let _ = f4((2usize, 5u8), ({ P { a: D(6), b: 6, c: D(16) } }), D(5));
    show!("f5"); let _ = f5(Some(D(1)), (P { a: D(6), b: 6, c: D(16) }).c);
    show!("f5"); let _ = f5(Some(D(5)), f1(D(6)));
    show!("f5"); let _ = f5(pick(true, None::<D>, Some(D(1))), D(8));
    show!("f5"); let _ = f5(pick(false, Some(D(5)), None::<D>), D(3));
}

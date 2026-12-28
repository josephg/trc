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
fn f0(a0: Option<P>, a1: i32, a2: Vec<P>) -> Option<u8> {
    if ({ (true || false) }) { show!(8u8); } else { let v1: D = D(0); }
    Some(8u8)
}
fn f1(a0: u8) -> usize {
    (if app(|_| false, 7u8) { 3usize } else { if true { return 8usize; } 7usize })
}
fn f2(a0: usize, a1: (&'static str, E), a2: u8) -> D {
    pick((match E::A(D(0)) { E::A(v3) => false, E::B(v4, v5) if v5 => v5, _ => true }), D(2), D(1))
}
fn f3(a0: P, a1: Option<i32>, a2: usize) -> u8 {
    let mut v9: ((D, E), P) = ((D(7), E::C), a0);
    v9 = ((D(3), E::B(7, true)), P { c: D(6), b: 6u8, a: D(4) });
    7u8
}
fn f4(a0: P, a1: D, a2: i32) -> D {
    a1
}
fn f5(a0: usize) -> D {
    (app(|_| P { a: D(1), b: 1, c: D(11) }, 8u8)).a
}
fn main() {
    show!("f0"); let _ = f0(app(|_| Some(P { a: D(8), b: 8, c: D(18) }), 4u8), 3, Vec::<P>::new());
    show!("f0"); let _ = f0(pick(false, None::<P>, Some(P { a: D(0), b: 0, c: D(10) })), 4, Vec::<P>::new());
    show!("f0"); let _ = f0(Some(P { a: D(5), b: 5, c: D(15) }), ((6usize) as i32), Vec::<P>::new());
    show!("f0"); let _ = f0(Some(P { a: D(2), b: 2, c: D(12) }), (match None::<i32> { Some(v2) => v2, None => 6 }), Vec::<P>::new());
    show!("f1"); let _ = f1(once(|| 8u8));
    show!("f1"); let _ = f1((P { a: D(7), b: 7, c: D(17) }).b);
    show!("f1"); let _ = f1(5u8);
    show!("f1"); let _ = f1(app(|_| 6u8, 1u8));
    show!("f2"); let _ = f2(app(|_| 5usize, 4u8), pick(true, ("yy", E::C), ("", E::C)), 1u8);
    show!("f2"); let _ = f2(app(|_| 5usize, 8u8), ({ let mut v6: u8 = 0u8; for v7 in 0..4u8 { let mut v8: Option<E> = Some(E::B(4, false));
    show!(v6); } ("yy", E::C) }), 8u8);
    show!("f2"); let _ = f2(f1(5u8), ("x", E::B(1, false)), 4u8);
    show!("f2"); let _ = f2(once(|| 3usize), ("", E::A(D(3))), 0u8);
    show!("f3"); let _ = f3(P { c: D(6), b: 6u8, a: D(0) }, Some(5), 4usize);
    show!("f3"); let _ = f3((if true { show!(true); let v11 = |v10: u8| { show!(0usize); let v13 = |v12: u8| { (8usize, D(2)) }; let _ = v13(7u8); let _ = v13(5); Some(D(7)) }; let _ = v11(5u8); let _ = v11(0); P { a: D(5), b: 5, c: D(15) } } else { P { a: D(5), b: 5, c: D(15) } }), Some(8), 6usize);
    show!("f3"); let _ = f3(P { c: D(8), b: 4u8, a: D(8) }, None::<i32>, 3usize);
    show!("f3"); let _ = f3(once(|| P { a: D(7), b: 7, c: D(17) }), (None::<u8>).map(|v14| 3), 1usize);
    show!("f4"); let _ = f4(P { a: D(4), b: 4, c: D(14) }, pick(true, D(0), D(4)), 4);
    show!("f4"); let _ = f4(P { c: D(1), b: 2u8, a: D(3) }, D(8), 8);
    show!("f4"); let _ = f4(P { c: D(7), b: 5u8, a: D(2) }, D(8), 0);
    show!("f4"); let _ = f4(({ show!(1u8); P { a: D(6), b: 6, c: D(16) } }), D(0), 5);
    show!("f5"); let _ = f5(f1(5u8));
    show!("f5"); let _ = f5(((8usize) * 8usize % 20));
    show!("f5"); let _ = f5(8usize);
    show!("f5"); let _ = f5((if false { 5usize } else { for v15 in 0..2u8 { let mut v16: (usize, usize) = (1usize, 7usize);
    show!(1usize); } 3usize }));
}

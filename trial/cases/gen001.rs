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
fn f0(a0: bool, a1: usize) -> Option<D> {
    let mut v3: D = D((match (match Some(3) { Some(v1) => Some((8usize, 4)), None => Some((3usize, 1)) }) { Some(v2) => 4u8, None => 7u8 }));
    Some(D(1))
}
fn f1() -> i32 {
    (((1usize + 4usize) % 60) as i32)
}
fn f2(a0: Vec<D>, a1: P, a2: Vec<i32>) -> (P, D) {
    (({ a1 }), D(8))
}
fn f3(a0: usize) -> D {
    show!((((P { c: D(2), b: 7u8, a: D(0) }).b + 7u8) % 60));
    D(2)
}
fn f4(a0: (D, u8)) -> E {
    let _ = ({ (once(|| E::C), p(8u8)) });
    (if app(|_| true, 8u8) { let mut v8: Vec<u8> = Vec::<u8>::new(); E::A(D(6)) } else { E::A(D(3)) })
}
fn f5(a0: E, a1: usize) -> u8 {
    pick(false, 7u8, 2u8)
}
fn main() {
    show!("f0"); let _ = f0(pick(false, true, true), 2usize);
    show!("f0"); let _ = f0(pick(true, true, false), 1usize);
    show!("f0"); let _ = f0(!false, 0usize);
    show!("f0"); let _ = f0((false && true), 2usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(Vec::<D>::new(), P { c: D(8), b: 1u8, a: D(2) }, Vec::<i32>::new());
    show!("f2"); let _ = f2(({ let mut v4: (D, u8) = (D(4), 2u8); Vec::<D>::new() }), P { a: D(0), b: 0, c: D(10) }, Vec::<i32>::new());
    show!("f2"); let _ = f2(({ let mut v5: Vec<D> = Vec::new(); v5.push(D(3)); v5 }), P { c: D(2), b: 7u8, a: D(1) }, Vec::<i32>::new());
    show!("f2"); let _ = f2(({ let mut v6: Vec<D> = Vec::new(); v6.push(D(4)); v6 }), once(|| P { a: D(3), b: 3, c: D(13) }), Vec::<i32>::new());
    show!("f3"); let _ = f3(pick(true, 7usize, 0usize));
    show!("f3"); let _ = f3((match None::<P> { Some(v7) => 1usize, None => 1usize }));
    show!("f3"); let _ = f3((6 as usize));
    show!("f3"); let _ = f3(((1u8) as usize));
    show!("f4"); let _ = f4(({ let v10 = |v9: u8| { 2usize }; let _ = v10(7u8); let _ = v10(8); (D(2), 1u8) }));
    show!("f4"); let _ = f4((D(3), 6u8));
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v11) => (D(0), 6u8), E::B(v12, v13) if v13 => (D(7), 3u8), _ => (D(7), 7u8) }));
    show!("f4"); let _ = f4((match Some(D(2)) { Some(v14) => (D(6), 4u8), None => (D(8), 7u8) }));
    show!("f5"); let _ = f5((match None::<P> { Some(v15) => E::A(D(0)), None => E::A(D(0)) }), 8usize);
    show!("f5"); let _ = f5(E::A(D(4)), 8usize);
    show!("f5"); let _ = f5((match Some("") { Some(v16) => E::A(D(0)), None => E::B(1, false) }), 1usize);
    show!("f5"); let _ = f5(E::A(D(6)), p(1usize));
}

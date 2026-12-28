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
fn f0(a0: (P, D), a1: P, a2: &'static str) -> u8 {
    p((match None::<Vec<usize>> { Some(v1) => 3u8, None => 3u8 }))
}
fn f1() -> D {
    D(((1u8) * 3u8 % 20))
}
fn f2() -> i32 {
    (({ let mut v3: bool = false; if true { show!("x");
    v3 = true; } 8usize }) as i32)
}
fn f3(a0: D, a1: E, a2: D) -> bool {
    let mut v5: u8 = ((({ let v4: (D, Option<D>) = (D(4), Some(D(7))); 5u8 }) + 0u8) % 60);
    false
}
fn f4(a0: bool, a1: Option<usize>, a2: u8) -> usize {
    once(|| ((7usize + 6usize) % 60))
}
fn f5(a0: Option<u8>, a1: usize) -> Vec<E> {
    ({ let mut v10: Vec<E> = Vec::new(); v10.push(E::B(0u8, true)); v10 })
}
fn main() {
    show!("f0"); let _ = f0(({ (P { a: D(7), b: 7, c: D(17) }, D(7)) }), P { c: D(5), b: 4u8, a: D(3) }, "x");
    show!("f0"); let _ = f0((if true { let _ = Vec::<E>::new(); (P { a: D(2), b: 2, c: D(12) }, D(4)) } else { (P { a: D(8), b: 8, c: D(18) }, D(6)) }), P { a: D(2), b: 2, c: D(12) }, "x");
    show!("f0"); let _ = f0((match Some(Some(P { a: D(0), b: 0, c: D(10) })) { Some(v2) => (P { a: D(4), b: 4, c: D(14) }, D(2)), None => (P { a: D(5), b: 5, c: D(15) }, D(6)) }), P { a: D(3), b: 3, c: D(13) }, "");
    show!("f0"); let _ = f0((P { a: D(4), b: 4, c: D(14) }, D(7)), P { a: D(2), b: 2, c: D(12) }, "x");
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(mk(0u8), pick(true, E::B(7, true), E::B(7, true)), D(1));
    show!("f3"); let _ = f3(f1(), E::A(D(2)), D(0));
    show!("f3"); let _ = f3(D(7u8), (if false { E::C } else { let v6: Vec<usize> = Vec::<usize>::new(); E::C }), D(1));
    show!("f3"); let _ = f3(D(5u8), (match E::B(4, false) { E::A(v7) => E::C, E::B(v8, v9) if v9 => E::B(1, false), _ => E::B(1, false) }), D(4));
    show!("f4"); let _ = f4((3 == 2), None::<usize>, 1u8);
    show!("f4"); let _ = f4(app(|_| false, 6u8), ({ Some(1usize) }), 6u8);
    show!("f4"); let _ = f4((false || true), None::<usize>, 0u8);
    show!("f4"); let _ = f4(app(|_| true, 8u8), (if false { None::<usize> } else { let _ = (4usize, 3usize); None::<usize> }), 4u8);
    show!("f5"); let _ = f5((Some(4u8)).map(|v11| 5u8), 5usize);
    show!("f5"); let _ = f5((match Some(D(4)) { Some(v12) => None::<u8>, None => Some(4u8) }), 8usize);
    show!("f5"); let _ = f5((match Some(false) { Some(v13) => Some(4u8), None => Some(6u8) }), 3usize);
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v14) => Some(3u8), E::B(v15, v16) if v16 => Some(7u8), _ => Some(0u8) }), 4usize);
}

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
fn f0() -> Option<D> {
    if !((3u8) == (5u8)) {  } else {  }
    show!((((Some(8usize))?) < (match (Some(E::A(D(3))))? { E::A(v1) => 2usize, E::B(v2, v3) if v3 => 6usize, _ => 6usize })));
    Some(D(2))
}
fn f1(a0: u8, a1: usize) -> i32 {
    p((a1 as i32))
}
fn f2() -> (D, bool) {
    ((match Some(1u8) { Some(v6) => D(3), None => D(4) }), false)
}
fn f3(a0: usize) -> D {
    ({ if let Some(v7) = None::<D> { let v9 = |v8: u8| { Vec::<usize>::new() }; let _ = v9(3u8); let _ = v9(6);
    let v10: &'static str = "yy"; } P { a: D(8), b: 8, c: D(18) } }).a
}
fn f4(a0: D, a1: D, a2: u8) -> D {
    f3((if false { 1usize } else { 8usize }))
}
fn f5(a0: E, a1: u8) -> D {
    f4(f4(D(0), D(3), a1), D(3), a1)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(7u8, (match None::<D> { Some(v4) => 6usize, None => 7usize }));
    show!("f1"); let _ = f1((if false { 3u8 } else { let mut v5: D = D(6); show!(false); 0u8 }), 8usize);
    show!("f1"); let _ = f1(6u8, (8 as usize));
    show!("f1"); let _ = f1((P { a: D(2), b: 2, c: D(12) }).b, ((4usize) * 2usize % 20));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(3usize);
    show!("f3"); let _ = f3(5usize);
    show!("f3"); let _ = f3(pick(false, 0usize, 1usize));
    show!("f3"); let _ = f3((6 as usize));
    show!("f4"); let _ = f4((if true { D(1) } else { D(1) }), D(3), 2u8);
    show!("f4"); let _ = f4(mk(2u8), f3(5usize), 5u8);
    show!("f4"); let _ = f4(once(|| D(3)), mk(6u8), 6u8);
    show!("f4"); let _ = f4(pick(true, D(0), D(3)), D(8), 1u8);
    show!("f5"); let _ = f5(E::A(D(2)), pick(false, 4u8, 4u8));
    show!("f5"); let _ = f5(pick(false, E::B(7, true), E::B(7, true)), 6u8);
    show!("f5"); let _ = f5(E::A(D(1)), p(3u8));
    show!("f5"); let _ = f5(E::B(2u8, true), 8u8);
}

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
fn f0() -> Option<usize> {
    (match pick(true, None::<bool>, Some(true)) { Some(v1) => Some(2usize), None => None::<usize> })
}
fn f1() -> (bool, bool) {
    (pick(false, true, true), false)
}
fn f2() -> E {
    E::A(D(6))
}
fn f3() -> Option<P> {
    Some(({ P { a: D(8), b: 8, c: D(18) } }))
}
fn f4(a0: Vec<D>, a1: Option<bool>) -> u8 {
    pick(true, 7u8, 0u8)
}
fn f5(a0: u8, a1: P) -> &'static str {
    let mut v11: u8 = (if (a0 == a0) { ((a0 + a1.b) % 60) } else { (a0 * 4u8 % 20) });
    for v12 in 0..2u8 { let _ = (if ((pick(true, true, true)) && (match None::<usize> { Some(v13) => true, None => true })) { let mut v14: bool = (8 < ((p(2)) * 5 % 20)); f2() } else { v11 = (v11 + v12) % 50; once(|| (if true { if false { show!(v12);
    show!(a0); } else { for v15 in 0..3u8 { let mut v16: E = E::A(D(6)); } } E::B(4, false) } else { let mut v17: D = D(0); E::A(D(6)) })) });
    v11 = v11; }
    "yy"
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(app(|_| Vec::<D>::new(), 0u8), Some(true));
    show!("f4"); let _ = f4(({ let v2: Vec<P> = Vec::<P>::new(); let v4 = |v3: u8| { for v5 in 0..4u8 { show!(false);
if true { break }     let v7 = |v6: u8| { let mut v8: Option<D> = Some(D(4)); 6 }; let _ = v7(8u8); let _ = v7(8); } let _ = D(5); E::C }; let _ = v4(6u8); let _ = v4(1); Vec::<D>::new() }), None::<bool>);
    show!("f4"); let _ = f4((match None::<D> { Some(v9) => Vec::<D>::new(), None => Vec::<D>::new() }), Some(true));
    show!("f4"); let _ = f4(({ let mut v10: Vec<D> = Vec::new(); v10.push(D(3)); v10 }), Some(false));
    show!("f5"); let _ = f5((if true { 4u8 } else { 1u8 }), P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5((P { a: D(6), b: 6, c: D(16) }).b, P { a: D(6), b: 6, c: D(16) });
    show!("f5"); let _ = f5((P { a: D(2), b: 2, c: D(12) }).b, ({ P { a: D(3), b: 3, c: D(13) } }));
    show!("f5"); let _ = f5(app(|_| 7u8, 5u8), P { c: D(7), b: 8u8, a: D(7) });
}

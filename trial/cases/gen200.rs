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
    pick((false && true), None::<D>, Some(D(3)))
}
fn f1(a0: i32, a1: Vec<P>, a2: P) -> &'static str {
    ({ show!("yy"); let v1: usize = 4usize; "" })
}
fn f2(a0: u8, a1: D) -> u8 {
    a0
}
fn f3(a0: P) -> (u8, u8) {
    let mut v12: i32 = (match E::A(({ D(5) })) { E::A(v9) => pick(true, 3, 3), E::B(v10, v11) if v11 => 4, _ => 6 });
    (4u8, 2u8)
}
fn f4() -> D {
    (match Some(Vec::<u8>::new()) { Some(v15) => D(5), None => D(5) })
}
fn f5(a0: D, a1: Option<usize>) -> usize {
    let mut v16: u8 = app(|_| f2(4u8, D(8u8)), 7u8);
    let mut v21: P = (if ((v16 as usize) == (("yy").len())) { show!(((v16 + v16) % 60)); P { c: once(|| D(4)), b: (match Some(D(5)) { Some(v17) => v16, None => 5u8 }), a: a0 } } else { (match E::A(D(1)) { E::A(v18) => P { a: D(5), b: 5, c: D(15) }, E::B(v19, v20) if v20 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(6), b: 6, c: D(16) } }) });
    4usize
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match E::A(D(3)) { E::A(v2) => 0, E::B(v3, v4) if v4 => 3, _ => 3 }), Vec::<P>::new(), P { a: D(6), b: 6, c: D(16) });
    show!("f1"); let _ = f1(pick(true, 5, 2), Vec::<P>::new(), P { a: D(8), b: 8, c: D(18) });
    show!("f1"); let _ = f1(4, (match E::A(D(0)) { E::A(v5) => Vec::<P>::new(), E::B(v6, v7) if v7 => Vec::<P>::new(), _ => Vec::<P>::new() }), P { a: D(2), b: 2, c: D(12) });
    show!("f1"); let _ = f1(6, ({ let mut v8: Vec<P> = Vec::new(); v8.push(P { a: D(4), b: 4, c: D(14) }); v8 }), P { a: D(6), b: 6, c: D(16) });
    show!("f2"); let _ = f2(((8usize) as u8), mk(4u8));
    show!("f2"); let _ = f2(((6u8 + 6u8) % 60), D(2));
    show!("f2"); let _ = f2((3 as u8), mk(3u8));
    show!("f2"); let _ = f2(({ 7u8 }), D(5u8));
    show!("f3"); let _ = f3(P { c: D(5), b: 3u8, a: D(2) });
    show!("f3"); let _ = f3(app(|_| P { a: D(1), b: 1, c: D(11) }, 8u8));
    show!("f3"); let _ = f3((if false { let v13: Option<D> = Some(D(3)); P { a: D(7), b: 7, c: D(17) } } else { let _ = (2u8, D(8)); show!(5u8); P { a: D(8), b: 8, c: D(18) } }));
    show!("f3"); let _ = f3((match None::<D> { Some(v14) => P { a: D(7), b: 7, c: D(17) }, None => P { a: D(5), b: 5, c: D(15) } }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v22) => D(0), E::B(v23, v24) if v24 => D(5), _ => D(0) }), None::<usize>);
    show!("f5"); let _ = f5(mk(3u8), (match None::<u8> { Some(v25) => None::<usize>, None => Some(4usize) }));
    show!("f5"); let _ = f5((P { a: D(4), b: 4, c: D(14) }).a, pick(true, Some(5usize), None::<usize>));
    show!("f5"); let _ = f5(pick(true, D(8), D(3)), None::<usize>);
}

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
fn f0(a0: &'static str, a1: u8) -> E {
    E::A(D(7))
}
fn f1() -> u8 {
    let mut v6: (i32, Option<i32>) = once(|| (if true { let mut v5: Vec<Option<usize>> = ({ let mut v3: Vec<Option<usize>> = Vec::new(); v3.push((Some(0u8)).map(|v4| 4usize)); v3 }); (7, None::<i32>) } else { show!(4u8); (4, Some(5)) }));
    4u8
}
fn f2() -> Option<D> {
    let _ = (match (match Some(Vec::<u8>::new()) { Some(v7) => None::<(D, u8)>, None => None::<(D, u8)> }) { Some(v8) => Vec::<D>::new(), None => Vec::<D>::new() });
    Some(D(3))
}
fn f3(a0: P) -> usize {
    3usize
}
fn f4(a0: P) -> u8 {
    for v10 in 0..3u8 { let mut v11: (Vec<P>, i32) = once(|| (Vec::<P>::new(), 1));
if false { break }     let _ = Vec::<usize>::new(); }
    6u8
}
fn f5(a0: P) -> Vec<E> {
    let v12: u8 = a0.b;
    ({ let mut v13: Vec<E> = Vec::new(); v13.push(app(|_| E::A(D(6)), 3u8)); v13 })
}
fn main() {
    show!("f0"); let _ = f0(p("x"), ((2u8) * 3u8 % 20));
    show!("f0"); let _ = f0((if true { show!(4usize); "x" } else { "yy" }), 8u8);
    show!("f0"); let _ = f0(p("x"), (P { a: D(1), b: 1, c: D(11) }).b);
    show!("f0"); let _ = f0(p("x"), ({ if true { let mut v1: u8 = 6u8;
    let mut v2: i32 = 0; } else { show!(0u8); } let _ = (4, D(8)); 1u8 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((if true { if true { show!(6);
    show!(1); } show!(""); P { a: D(1), b: 1, c: D(11) } } else { let v9: u8 = 5u8; P { a: D(2), b: 2, c: D(12) } }));
    show!("f3"); let _ = f3(P { c: D(6), b: 2u8, a: D(0) });
    show!("f3"); let _ = f3(once(|| P { a: D(1), b: 1, c: D(11) }));
    show!("f3"); let _ = f3(P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4(P { c: D(0), b: 6u8, a: D(6) });
    show!("f4"); let _ = f4(({ P { a: D(2), b: 2, c: D(12) } }));
    show!("f4"); let _ = f4(P { c: D(5), b: 1u8, a: D(3) });
    show!("f4"); let _ = f4(P { a: D(3), b: 3, c: D(13) });
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v14) => P { a: D(8), b: 8, c: D(18) }, E::B(v15, v16) if v16 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(1), b: 1, c: D(11) } }));
    show!("f5"); let _ = f5(pick(true, P { a: D(3), b: 3, c: D(13) }, P { a: D(5), b: 5, c: D(15) }));
    show!("f5"); let _ = f5((if true { P { a: D(0), b: 0, c: D(10) } } else { P { a: D(3), b: 3, c: D(13) } }));
    show!("f5"); let _ = f5(once(|| P { a: D(1), b: 1, c: D(11) }));
}

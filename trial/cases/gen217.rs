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
fn f0(a0: P) -> P {
    show!(({ if false { return a0; } 0u8 }));
    P { a: D(6), b: 6, c: D(16) }
}
fn f1() -> bool {
    !((4usize) < (5usize))
}
fn f2(a0: i32, a1: bool) -> E {
    ({ let v1: usize = 4usize; E::B(7, true) })
}
fn f3(a0: P) -> i32 {
    let mut v7: D = ({ for v2 in 0..4u8 { let v3: usize = 5usize;
    let _ = ((match E::B(2u8, true) { E::A(v4) => P { c: D(0), b: v2, a: v4 }, E::B(v5, v6) if v6 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(7), b: 7, c: D(17) } }), P { a: D(7), b: 7, c: D(17) }); } D(2) });
    2
}
fn f4() -> D {
    ({ D(5u8) })
}
fn f5(a0: (usize, E), a1: D, a2: u8) -> Vec<D> {
    let v9 = |v8: u8| { (P { c: D(2), b: 7u8, a: D(8) }).a }; let _ = v9(4u8); let _ = v9(2);
    (match E::B(4, false) { E::A(v10) => Vec::<D>::new(), E::B(v11, v12) if v12 => Vec::<D>::new(), _ => Vec::<D>::new() })
}
fn main() {
    show!("f0"); let _ = f0((if false { show!(8u8); P { a: D(7), b: 7, c: D(17) } } else { show!(0usize); P { a: D(5), b: 5, c: D(15) } }));
    show!("f0"); let _ = f0(app(|_| P { a: D(2), b: 2, c: D(12) }, 1u8));
    show!("f0"); let _ = f0(P { c: D(0), b: 6u8, a: D(5) });
    show!("f0"); let _ = f0(P { c: D(2), b: 7u8, a: D(8) });
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(7, (false || true));
    show!("f2"); let _ = f2(((3usize) as i32), ({ false }));
    show!("f2"); let _ = f2((3 * 5 % 20), f1());
    show!("f2"); let _ = f2(p(2), ((1u8) < (2u8)));
    show!("f3"); let _ = f3(P { c: D(2), b: 1u8, a: D(5) });
    show!("f3"); let _ = f3(pick(true, P { a: D(8), b: 8, c: D(18) }, P { a: D(6), b: 6, c: D(16) }));
    show!("f3"); let _ = f3(P { c: D(0), b: 1u8, a: D(5) });
    show!("f3"); let _ = f3(({ P { a: D(2), b: 2, c: D(12) } }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if false { let _ = Some(D(8)); (6usize, E::C) } else { let _ = Some(D(8)); show!(3usize); (3usize, E::A(D(6))) }), D(2), 3u8);
    show!("f5"); let _ = f5((0usize, E::C), D(2), 1u8);
    show!("f5"); let _ = f5((if true { for v13 in 0..4u8 { let mut v14: ((E, u8), Option<P>) = ((E::B(7, true), 7u8), Some(P { a: D(3), b: 3, c: D(13) })); } (2usize, E::A(D(0))) } else { (0usize, E::B(1, false)) }), D(4), 6u8);
    show!("f5"); let _ = f5((1usize, E::A(D(6))), D(2), 0u8);
}

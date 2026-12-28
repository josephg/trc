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
fn f0(a0: u8, a1: D) -> Vec<D> {
    for v1 in 0..4u8 { let _ = ({ ({ show!(app(|_| (false || true), 0u8)); let v2: Option<(usize, usize)> = Some((2usize, 3usize)); D(5) }) }); }
    Vec::<D>::new()
}
fn f1(a0: (usize, E)) -> P {
    let mut v4: i32 = 6;
    P { c: D(2), b: 1u8, a: D(0) }
}
fn f2() -> Vec<usize> {
    ({ let mut v7: Vec<usize> = Vec::new(); v7.push(pick(true, 1usize, 2usize)); v7 })
}
fn f3(a0: D, a1: D) -> Option<&'static str> {
    let mut v8: Option<E> = Some(E::A(a0));
    let _ = ({ let mut v9: Vec<E> = Vec::new(); v9.push(E::A(D(8))); v9 });
    Some("yy")
}
fn f4(a0: i32) -> u8 {
    ((risk(2u8) + 1u8) % 60)
}
fn f5() -> u8 {
    (match E::C { E::A(v11) => pick(true, 5u8, 6u8), E::B(v12, v13) if v13 => v12, _ => 8u8 })
}
fn main() {
    show!("f0"); let _ = f0(p(2u8), D(2u8));
    show!("f0"); let _ = f0((P { a: D(5), b: 5, c: D(15) }).b, D(1u8));
    show!("f0"); let _ = f0((4 as u8), (match None::<(u8, P)> { Some(v3) => D(0), None => D(2) }));
    show!("f0"); let _ = f0(once(|| 1u8), ({ let _ = Some(D(7)); D(7) }));
    show!("f1"); let _ = f1((8usize, E::A(D(0))));
    show!("f1"); let _ = f1((if true { (4usize, E::B(4, false)) } else { let v6 = |v5: u8| { 0 }; let _ = v6(1u8); let _ = v6(0); (0usize, E::A(D(6))) }));
    show!("f1"); let _ = f1((2usize, E::C));
    show!("f1"); let _ = f1(app(|_| (7usize, E::A(D(6))), 1u8));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(mk(1u8), ({ D(1) }));
    show!("f3"); let _ = f3(({ D(5) }), (P { a: D(1), b: 1, c: D(11) }).c);
    show!("f3"); let _ = f3(mk(8u8), ({ D(3) }));
    show!("f3"); let _ = f3(pick(true, D(3), D(1)), D(5));
    show!("f4"); let _ = f4(pick(false, 1, 0));
    show!("f4"); let _ = f4(6);
    show!("f4"); let _ = f4((if true { let mut v10: D = D(0); 7 } else { 2 }));
    show!("f4"); let _ = f4(6);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

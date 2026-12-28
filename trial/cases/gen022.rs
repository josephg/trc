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
fn f0() -> D {
    let _ = Some((match E::C { E::A(v1) => D(5), E::B(v2, v3) if v3 => D(6), _ => D(3) }));
    D(3)
}
fn f1(a0: Option<D>, a1: usize, a2: E) -> &'static str {
    p("x")
}
fn f2(a0: Option<D>) -> P {
    let _ = ({ let mut v6: Vec<P> = Vec::new(); v6.push((match E::B(1, false) { E::A(v7) => P { a: D(2), b: 2, c: D(12) }, E::B(v8, v9) if v9 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(6), b: 6, c: D(16) } })); v6 });
    P { a: D(1), b: 1, c: D(11) }
}
fn f3(a0: &'static str) -> bool {
    for v10 in 0..4u8 { let _ = Some(7usize);
if (match Some(7usize) { Some(v11) => false, None => true }) { continue } }
    ((false && false) && false)
}
fn f4(a0: Option<D>) -> u8 {
    let mut v13: (u8, i32) = ({ (7u8, 5) });
    1u8
}
fn f5(a0: D) -> &'static str {
    p("yy")
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((if false { let _ = D(2); Some(D(3)) } else { show!(true); Some(D(4)) }), 4usize, E::C);
    show!("f1"); let _ = f1(({ let mut v4: Vec<P> = Vec::<P>::new(); Some(D(1)) }), 1usize, E::C);
    show!("f1"); let _ = f1(Some(D(5)), (match Some(("", 5u8)) { Some(v5) => 6usize, None => 8usize }), E::C);
    show!("f1"); let _ = f1((if false { Some(D(5)) } else { None::<D> }), 7usize, E::C);
    show!("f2"); let _ = f2((if false { Some(D(2)) } else { None::<D> }));
    show!("f2"); let _ = f2(Some(D(3)));
    show!("f2"); let _ = f2(Some(D(2)));
    show!("f2"); let _ = f2(Some(D(5)));
    show!("f3"); let _ = f3(({ "yy" }));
    show!("f3"); let _ = f3(p("yy"));
    show!("f3"); let _ = f3(once(|| "yy"));
    show!("f3"); let _ = f3(({ let v12: Vec<u8> = Vec::<u8>::new(); "x" }));
    show!("f4"); let _ = f4(None::<D>);
    show!("f4"); let _ = f4(Some(D(8)));
    show!("f4"); let _ = f4(Some(D(8)));
    show!("f4"); let _ = f4(once(|| Some(D(4))));
    show!("f5"); let _ = f5(D(0u8));
    show!("f5"); let _ = f5((P { a: D(6), b: 6, c: D(16) }).a);
    show!("f5"); let _ = f5(D(7u8));
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v14) => D(8), E::B(v15, v16) if v16 => D(1), _ => D(2) }));
}

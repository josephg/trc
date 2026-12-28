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
fn f0(a0: D, a1: Option<E>) -> E {
    let mut v1: u8 = ((p(((2usize) as i32))) as u8);
    let _ = (P { c: D(2u8), b: v1, a: a0 }, once(|| ({ E::A(D(0)) })));
    v1 = v1;
    E::B(v1, app(|_| false, 6u8))
}
fn f1(a0: D, a1: P, a2: Vec<u8>) -> bool {
    if true { let mut v2: u8 = ((pick(true, 4u8, 6u8) + 5u8) % 60);
    v2 = 0u8; }
    true
}
fn f2(a0: i32, a1: u8) -> Vec<D> {
    show!(((match once(|| None::<P>) { Some(v4) => ({ let mut v5: &'static str = "x"; 5usize }), None => 8usize }) == (7usize)));
    Vec::<D>::new()
}
fn f3() -> Option<D> {
    if ({ for v9 in 0..4u8 { if once(|| false) { continue } } let v13: D = (if ((2u8) < (match E::C { E::A(v10) => 1u8, E::B(v11, v12) if v12 => 4u8, _ => 4u8 })) { if false { return None::<D>; } D(2) } else { D(2) }); false }) { return None::<D>; }
    None::<D>
}
fn f4(a0: (i32, E), a1: P) -> bool {
    ((!false) && false)
}
fn f5(a0: (u8, u8), a1: Vec<D>) -> &'static str {
    p("yy")
}
fn main() {
    show!("f0"); let _ = f0(D(2u8), app(|_| Some(E::B(4, false)), 2u8));
    show!("f0"); let _ = f0((if true { D(7) } else { D(8) }), Some(E::A(D(3))));
    show!("f0"); let _ = f0(once(|| D(0)), ({ let _ = D(3); Some(E::A(D(0))) }));
    show!("f0"); let _ = f0(app(|_| D(3), 6u8), ({ None::<E> }));
    show!("f1"); let _ = f1(D(3u8), (match Some((D(6), 1usize)) { Some(v3) => P { a: D(7), b: 7, c: D(17) }, None => P { a: D(5), b: 5, c: D(15) } }), Vec::<u8>::new());
    show!("f1"); let _ = f1(D(3u8), P { c: D(2), b: 0u8, a: D(0) }, Vec::<u8>::new());
    show!("f1"); let _ = f1(mk(3u8), P { c: D(7), b: 7u8, a: D(2) }, Vec::<u8>::new());
    show!("f1"); let _ = f1((P { a: D(8), b: 8, c: D(18) }).c, P { a: D(8), b: 8, c: D(18) }, Vec::<u8>::new());
    show!("f2"); let _ = f2(((8 + 5) % 60), 8u8);
    show!("f2"); let _ = f2((match Some(1usize) { Some(v6) => 2, None => 7 }), 1u8);
    show!("f2"); let _ = f2((8 * 3 % 20), risk(5u8));
    show!("f2"); let _ = f2((if true { 7 } else { for v7 in 0..2u8 { let mut v8: bool = true;
if false { break }     show!(2u8); } 2 }), 2u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((if false { let _ = Some(3u8); let _ = ("x", true); (1, E::C) } else { let v15 = |v14: u8| { "x" }; let _ = v15(1u8); let _ = v15(0); (1, E::A(D(6))) }), P { a: D(6), b: 6, c: D(16) });
    show!("f4"); let _ = f4((8, E::B(7, true)), P { a: D(4), b: 4, c: D(14) });
    show!("f4"); let _ = f4((3, E::B(1, false)), P { a: D(4), b: 4, c: D(14) });
    show!("f4"); let _ = f4((4, E::A(D(0))), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5((0u8, 0u8), Vec::<D>::new());
    show!("f5"); let _ = f5((2u8, 6u8), Vec::<D>::new());
    show!("f5"); let _ = f5((5u8, 1u8), Vec::<D>::new());
    show!("f5"); let _ = f5((match None::<E> { Some(v16) => (7u8, 6u8), None => (0u8, 6u8) }), Vec::<D>::new());
}

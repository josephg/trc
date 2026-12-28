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
fn f0() -> Vec<D> {
    let _ = (if ((!true) && (false || true)) { let mut v1: i32 = app(|_| ((4 + 3) % 60), 3u8); D(7) } else { if false { return Vec::<D>::new(); } D(4) });
    Vec::<D>::new()
}
fn f1(a0: Option<P>) -> E {
    if pick(app(|_| true, 8u8), (if true { let v3 = |v2: u8| { let _ = (match Some(None::<u8>) { Some(v4) => pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(8), b: 8, c: D(18) }), None => P { a: D(0), b: 0, c: D(10) } }); Some(7u8) }; let _ = v3(3u8); let _ = v3(0); true } else { false }), false) { show!(4u8);
    let v5: Option<D> = None::<D>; } else { let mut v6: E = E::C; }
    E::C
}
fn f2(a0: i32, a1: D) -> (E, u8) {
    let mut v8: (D, Option<E>) = ({ (D(1), None::<E>) });
    (E::B(1, false), 5u8)
}
fn f3() -> D {
    if true { return D(8u8); }
    D(2)
}
fn f4() -> P {
    P { c: app(|_| D(0), 5u8), b: 4u8, a: D(5) }
}
fn f5() -> &'static str {
    let _ = (if (4 < 0) { Some(0) } else { Some(0) });
    ""
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match Some(E::A(D(3))) { Some(v7) => Some(P { a: D(7), b: 7, c: D(17) }), None => Some(P { a: D(1), b: 1, c: D(11) }) }));
    show!("f1"); let _ = f1(Some(P { a: D(3), b: 3, c: D(13) }));
    show!("f1"); let _ = f1(Some(P { a: D(3), b: 3, c: D(13) }));
    show!("f1"); let _ = f1(Some(P { a: D(7), b: 7, c: D(17) }));
    show!("f2"); let _ = f2(((5u8) as i32), D(6u8));
    show!("f2"); let _ = f2(1, mk(8u8));
    show!("f2"); let _ = f2(5, (match E::A(D(0)) { E::A(v9) => D(3), E::B(v10, v11) if v11 => D(7), _ => D(8) }));
    show!("f2"); let _ = f2(((0u8) as i32), D(2u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

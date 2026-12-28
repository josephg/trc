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
fn f0(a0: u8, a1: P, a2: u8) -> Option<usize> {
    if (if once(|| false) { ((3u8) < a0) } else { (true && false) }) { if let Some(v1) = Some(true) { for v2 in 0..2u8 { let _ = P { a: D(6), b: 6, c: D(16) }; }
    let v3: Option<u8> = Some(7u8); }
    let mut v4: bool = true; } else { let _ = E::C; }
    None::<usize>
}
fn f1() -> D {
    (match ({ show!(6u8); E::C }) { E::A(v5) => v5, E::B(v6, v7) if v7 => D(8), _ => D(1) })
}
fn f2(a0: i32) -> P {
    let v8: Option<P> = Some(P { c: D(8u8), b: 1u8, a: D(4) });
    P { a: D(3), b: 3, c: D(13) }
}
fn f3(a0: P, a1: D) -> Option<bool> {
    Some((match None::<D> { Some(v10) => false, None => false }))
}
fn f4(a0: bool, a1: (i32, D)) -> E {
    (if a0 { let v12: D = D(8); E::C } else { show!(7u8); let mut v13: (&'static str, Vec<D>) = ("yy", Vec::<D>::new()); E::A(D(6)) })
}
fn f5(a0: Option<D>, a1: i32) -> (D, &'static str) {
    (app(|_| D(3), 8u8), "yy")
}
fn main() {
    show!("f0"); let _ = f0(app(|_| 0u8, 5u8), ({ let _ = D(7); P { a: D(8), b: 8, c: D(18) } }), 8u8);
    show!("f0"); let _ = f0(pick(false, 7u8, 6u8), P { a: D(6), b: 6, c: D(16) }, 2u8);
    show!("f0"); let _ = f0((D(3)).eat(), P { c: D(5), b: 2u8, a: D(7) }, 7u8);
    show!("f0"); let _ = f0(((3u8) * 1u8 % 20), P { c: D(5), b: 0u8, a: D(5) }, 4u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((6u8) as i32));
    show!("f2"); let _ = f2((match Some(E::B(7, true)) { Some(v9) => 4, None => 3 }));
    show!("f2"); let _ = f2((3 * 8 % 20));
    show!("f2"); let _ = f2(p(4));
    show!("f3"); let _ = f3(P { c: D(5), b: 1u8, a: D(4) }, D(1));
    show!("f3"); let _ = f3(P { c: D(5), b: 1u8, a: D(5) }, D(7));
    show!("f3"); let _ = f3(P { c: D(1), b: 4u8, a: D(6) }, D(5));
    show!("f3"); let _ = f3(({ let mut v11: &'static str = ""; P { a: D(8), b: 8, c: D(18) } }), D(2));
    show!("f4"); let _ = f4(((6u8) < (8u8)), (4, D(5)));
    show!("f4"); let _ = f4(pick(false, true, false), (2, D(0)));
    show!("f4"); let _ = f4(app(|_| true, 1u8), (2, D(8)));
    show!("f4"); let _ = f4(({ let mut v14: (bool, Vec<E>) = (true, Vec::<E>::new()); true }), (6, D(4)));
    show!("f5"); let _ = f5(Some(D(6)), 5);
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v15) => Some(D(3)), E::B(v16, v17) if v17 => Some(D(3)), _ => Some(D(5)) }), 0);
    show!("f5"); let _ = f5(Some(D(0)), (match E::C { E::A(v18) => 0, E::B(v19, v20) if v20 => 4, _ => 8 }));
    show!("f5"); let _ = f5((if false { let _ = D(2); Some(D(3)) } else { Some(D(5)) }), 2);
}

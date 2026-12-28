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
fn f0(a0: P, a1: Vec<D>, a2: u8) -> (D, u8) {
    ((match None::<Vec<u8>> { Some(v1) => D(3), None => D(7) }), a2)
}
fn f1() -> Option<D> {
    Some((match Some(4) { Some(v8) => D(2), None => D(7) }))
}
fn f2(a0: Option<E>) -> E {
    E::A(D(8u8))
}
fn f3() -> Vec<D> {
    pick((false || false), Vec::<D>::new(), Vec::<D>::new())
}
fn f4(a0: Option<i32>, a1: D, a2: &'static str) -> P {
    let mut v9: D = a1;
    let v11 = |v10: u8| { let _ = pick((if (0 < 0) { show!(""); let mut v12: E = E::B(1, false); true } else { true }), D(8), D(4)); show!(6); 4u8 }; let _ = v11(6u8); let _ = v11(1);
    P { a: D(7), b: 7, c: D(17) }
}
fn f5() -> &'static str {
    let mut v15: Option<Option<E>> = once(|| Some(pick(false, Some(E::B(4, false)), None::<E>)));
    v15 = v15;
    let mut v18: (E, &'static str) = ((match None::<usize> { Some(v16) => E::A(D(5)), None => (match None::<E> { Some(v17) => E::B(4, false), None => E::B(7, true) }) }), p("yy"));
    ({ let v20 = |v19: u8| { if false { let _ = D(3);
    let v21: Vec<E> = Vec::<E>::new(); } let v22: Vec<(&'static str, u8)> = Vec::<(&'static str, u8)>::new(); v19 }; let _ = v20(7u8); let _ = v20(4); "yy" })
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v2) => P { a: D(6), b: 6, c: D(16) }, E::B(v3, v4) if v4 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(2), b: 2, c: D(12) } }), Vec::<D>::new(), 6u8);
    show!("f0"); let _ = f0(P { c: D(1), b: 8u8, a: D(4) }, Vec::<D>::new(), 8u8);
    show!("f0"); let _ = f0(P { c: D(7), b: 3u8, a: D(0) }, Vec::<D>::new(), 4u8);
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v5) => P { a: D(7), b: 7, c: D(17) }, E::B(v6, v7) if v7 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(4), b: 4, c: D(14) } }), Vec::<D>::new(), 4u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(Some(E::B(4, false)));
    show!("f2"); let _ = f2(({ Some(E::B(1, false)) }));
    show!("f2"); let _ = f2(Some(E::B(1, false)));
    show!("f2"); let _ = f2(Some(E::C));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(Some(3), (P { a: D(8), b: 8, c: D(18) }).c, "x");
    show!("f4"); let _ = f4(({ let _ = Some(1usize); Some(2) }), D(8), "yy");
    show!("f4"); let _ = f4((None::<u8>).map(|v13| 3), D(6), "yy");
    show!("f4"); let _ = f4((Some(2u8)).map(|v14| 4), D(7), "");
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

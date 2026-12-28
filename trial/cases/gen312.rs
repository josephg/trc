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
    mk((D(8)).eat())
}
fn f1(a0: E, a1: D) -> (usize, bool) {
    (("yy").len(), once(|| false))
}
fn f2(a0: D) -> P {
    P { c: D(3), b: 8u8, a: D(6) }
}
fn f3(a0: Option<bool>, a1: &'static str) -> (usize, u8) {
    let v6 = |v5: u8| { let _ = E::A(D(0)); v5 }; let _ = v6(7u8); let _ = v6(1);
    (3usize, 2u8)
}
fn f4(a0: Option<u8>, a1: u8) -> E {
    once(|| (match E::C { E::A(v10) => E::A(D(3)), E::B(v11, v12) if v12 => E::C, _ => E::A(D(6)) }))
}
fn f5() -> &'static str {
    if ((app(|_| 0, 5u8)) < (p(8))) { show!((((({ let _ = f0(); 7u8 }) * 6u8 % 20) + (if ({ let v17: usize = pick(pick(true, false, false), 5usize, 5usize); true }) { let _ = Some(E::C); let v18: u8 = 1u8; 7u8 } else { 6u8 })) % 60));
    show!(6u8); }
    "x"
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match E::C { E::A(v1) => E::B(1, false), E::B(v2, v3) if v3 => E::A(D(0)), _ => E::B(4, false) }), D(7));
    show!("f1"); let _ = f1(E::B(0u8, true), D(1));
    show!("f1"); let _ = f1(pick(true, E::B(4, false), E::A(D(3))), D(0));
    show!("f1"); let _ = f1(({ let mut v4: &'static str = "x"; let _ = Some(8u8); E::C }), D(0));
    show!("f2"); let _ = f2(D(7u8));
    show!("f2"); let _ = f2(D(3u8));
    show!("f2"); let _ = f2(D(4u8));
    show!("f2"); let _ = f2(f0());
    show!("f3"); let _ = f3(({ let _ = None::<u8>; None::<bool> }), "");
    show!("f3"); let _ = f3((if true { if false { show!(2usize);
    show!(4); } else { let _ = ("", 4u8); } None::<bool> } else { let mut v7: Vec<usize> = Vec::<usize>::new(); let _ = Some(5usize); Some(false) }), "yy");
    show!("f3"); let _ = f3((if true { let v8: E = E::A(D(3)); None::<bool> } else { show!(6usize); None::<bool> }), "");
    show!("f3"); let _ = f3((Some(2u8)).map(|v9| true), "");
    show!("f4"); let _ = f4((match E::C { E::A(v13) => None::<u8>, E::B(v14, v15) if v15 => None::<u8>, _ => Some(1u8) }), 1u8);
    show!("f4"); let _ = f4(once(|| Some(4u8)), (P { a: D(5), b: 5, c: D(15) }).b);
    show!("f4"); let _ = f4(Some(4u8), ((7u8 + 1u8) % 60));
    show!("f4"); let _ = f4(({ let mut v16: P = P { a: D(4), b: 4, c: D(14) }; Some(2u8) }), 3u8);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

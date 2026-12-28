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
fn f0(a0: E, a1: Option<i32>) -> u8 {
    let _ = (if (true && (!false)) { ({ let mut v1: Vec<u8> = Vec::new(); v1.push(1u8); v1 }) } else { Vec::<u8>::new() });
    2u8
}
fn f1(a0: D) -> u8 {
    let v4 = |v3: u8| { let _ = D((if ({ let mut v5: &'static str = once(|| p("")); true }) { show!(p("x")); v3 } else { for v6 in 0..3u8 { show!(3u8);
if false { continue }     let _ = Vec::<P>::new(); } let mut v7: E = E::A(D(0)); 3u8 })); Some(3) }; let _ = v4(3u8); let _ = v4(4);
    8u8
}
fn f2(a0: (u8, E)) -> &'static str {
    ({ let v10 = |v9: u8| { let mut v11: (u8, Option<D>) = (3u8, Some(D(2))); P { a: D(1), b: 1, c: D(11) } }; let _ = v10(1u8); let _ = v10(7); let v13 = |v12: u8| { let v14: usize = 2usize; Some(D(7)) }; let _ = v13(7u8); let _ = v13(4); "x" })
}
fn f3(a0: P) -> P {
    let v16: bool = pick(({ false }), (match None::<usize> { Some(v15) => false, None => true }), (8 == 5));
    if v16 { let v18 = |v17: u8| { show!("x"); let mut v19: usize = 3usize; Vec::<P>::new() }; let _ = v18(4u8); let _ = v18(8);
    let v21 = |v20: u8| { 3 }; let _ = v21(0u8); let _ = v21(2); }
    a0
}
fn f4() -> D {
    D(p(3u8))
}
fn f5(a0: &'static str) -> P {
    P { a: D(7), b: 7, c: D(17) }
}
fn main() {
    show!("f0"); let _ = f0(pick(true, E::A(D(3)), E::A(D(6))), Some(5));
    show!("f0"); let _ = f0(E::A(D(3)), (match Some(0u8) { Some(v2) => Some(1), None => None::<i32> }));
    show!("f0"); let _ = f0(E::B(1, false), ({ None::<i32> }));
    show!("f0"); let _ = f0(once(|| E::C), Some(8));
    show!("f1"); let _ = f1((match None::<D> { Some(v8) => D(1), None => D(7) }));
    show!("f1"); let _ = f1(D(0));
    show!("f1"); let _ = f1(mk(1u8));
    show!("f1"); let _ = f1(pick(true, D(4), D(6)));
    show!("f2"); let _ = f2((0u8, E::C));
    show!("f2"); let _ = f2((0u8, E::A(D(0))));
    show!("f2"); let _ = f2((0u8, E::B(1, false)));
    show!("f2"); let _ = f2(once(|| (7u8, E::C)));
    show!("f3"); let _ = f3(P { c: D(0), b: 4u8, a: D(3) });
    show!("f3"); let _ = f3(P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3(P { c: D(1), b: 7u8, a: D(8) });
    show!("f3"); let _ = f3(P { c: D(3), b: 6u8, a: D(7) });
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { show!(8usize); "x" } else { "x" }));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5((if false { "x" } else { let _ = E::B(4, false); "x" }));
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v22) => "yy", E::B(v23, v24) if v24 => "yy", _ => "x" }));
}

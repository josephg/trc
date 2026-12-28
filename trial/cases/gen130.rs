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
fn f0(a0: i32) -> (u8, u8) {
    ({ show!(6u8); (6u8, 0u8) })
}
fn f1(a0: Vec<u8>, a1: P) -> usize {
    let _ = ((match E::B(7, true) { E::A(v3) => "x", E::B(v4, v5) if v5 => "", _ => "yy" }), a1.c);
    1usize
}
fn f2(a0: u8, a1: (i32, D), a2: D) -> usize {
    (match (match E::C { E::A(v7) => E::A(D(3)), E::B(v8, v9) if v9 => E::C, _ => E::C }) { E::A(v10) => 2usize, E::B(v11, v12) if v12 => 8usize, _ => 3usize })
}
fn f3() -> i32 {
    let _ = P { c: D(risk(5u8)), b: ({ let v20 = |v19: u8| { let _ = once(|| D(app(|_| 2u8, 7u8))); ({ let mut v21: Vec<E> = Vec::new(); v21.push(E::C); v21 }) }; let _ = v20(3u8); let _ = v20(1); let mut v22: E = E::B(once(|| 8u8), false); 6u8 }), a: D(6) };
    5
}
fn f4(a0: u8, a1: Vec<E>, a2: E) -> &'static str {
    if (if app(|_| false, 5u8) { show!(((!false) && (match E::C { E::A(v23) => true, E::B(v24, v25) if v25 => true, _ => true }))); false } else { true }) { let v26: P = P { a: D(7), b: 7, c: D(17) };
    let mut v27: (Option<P>, Option<D>) = (Some(P { a: D(4), b: 4, c: D(14) }), None::<D>); } else {  }
    ""
}
fn f5() -> &'static str {
    (match pick(true, None::<D>, Some(D(6))) { Some(v28) => "", None => "" })
}
fn main() {
    show!("f0"); let _ = f0(((6 + 8) % 60));
    show!("f0"); let _ = f0(pick(true, 0, 4));
    show!("f0"); let _ = f0(app(|_| 1, 8u8));
    show!("f0"); let _ = f0((if true { let v1: u8 = 6u8; show!(v1); 8 } else { let mut v2: D = D(6); 4 }));
    show!("f1"); let _ = f1(Vec::<u8>::new(), once(|| P { a: D(4), b: 4, c: D(14) }));
    show!("f1"); let _ = f1(Vec::<u8>::new(), P { c: D(5), b: 4u8, a: D(7) });
    show!("f1"); let _ = f1(Vec::<u8>::new(), ({ let _ = Vec::<u8>::new(); P { a: D(1), b: 1, c: D(11) } }));
    show!("f1"); let _ = f1((if true { let _ = E::A(D(3)); if false { show!(6u8); } Vec::<u8>::new() } else { for v6 in 0..4u8 { if true { let _ = D(1);
    show!(5usize); } else {  }
    let _ = Vec::<&'static str>::new(); } Vec::<u8>::new() }), P { a: D(5), b: 5, c: D(15) });
    show!("f2"); let _ = f2((P { a: D(4), b: 4, c: D(14) }).b, ({ let v14 = |v13: u8| { let v15: u8 = v13; true }; let _ = v14(5u8); let _ = v14(5); show!(7u8); (4, D(2)) }), D(8));
    show!("f2"); let _ = f2(risk(6u8), (6, D(4)), D(8));
    show!("f2"); let _ = f2((if true { 1u8 } else { 7u8 }), (3, D(7)), D(8));
    show!("f2"); let _ = f2((match E::C { E::A(v16) => 6u8, E::B(v17, v18) if v18 => v17, _ => 6u8 }), (7, D(1)), D(4));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(true, 0u8, 5u8), Vec::<E>::new(), E::C);
    show!("f4"); let _ = f4(p(2u8), Vec::<E>::new(), E::B(7, true));
    show!("f4"); let _ = f4((P { a: D(5), b: 5, c: D(15) }).b, Vec::<E>::new(), E::B(7, true));
    show!("f4"); let _ = f4(pick(false, 1u8, 1u8), Vec::<E>::new(), E::A(D(0)));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

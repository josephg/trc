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
fn f0(a0: P) -> bool {
    let mut v4: u8 = (if (({ false }) || true) { if let Some(v1) = Some(D(7)) { let v2: &'static str = "";
    show!(5u8); } 0u8 } else { let mut v3: &'static str = ""; 1u8 });
    false
}
fn f1(a0: Option<P>, a1: D) -> D {
    ({ for v8 in 0..3u8 { for v9 in 0..2u8 { for v10 in 0..3u8 { for v11 in 0..2u8 { for v12 in 0..2u8 { let mut v13: Option<E> = Some(E::B(7, true));
    let _ = E::A(D(3)); }
    show!(5u8); }
if false { break }     let mut v14: D = D(4); }
    let _ = Some(true); } } D(6) })
}
fn f2(a0: &'static str) -> Vec<&'static str> {
    ({ let mut v16: &'static str = p("yy"); if true { v16 = v16;
    let mut v17: usize = 1usize; } else { let v18: P = P { a: D(5), b: 5, c: D(15) }; } Vec::<&'static str>::new() })
}
fn f3(a0: Vec<bool>, a1: bool) -> Vec<D> {
    ({ let mut v19: Vec<D> = Vec::new(); v19.push(D(0)); v19 })
}
fn f4() -> D {
    let _ = ((match Some((5u8, D(1))) { Some(v25) => false, None => true }), !(0 == 8));
    D(2)
}
fn f5(a0: P, a1: Vec<P>, a2: u8) -> Option<E> {
    let _ = P { c: (match E::B(4u8, true) { E::A(v26) => v26, E::B(v27, v28) if v28 => once(|| D(0)), _ => ({ let v30 = |v29: u8| { let mut v31: D = D(7); E::B(7, true) }; let _ = v30(6u8); let _ = v30(8); D(2) }) }), b: a2, a: D(3) };
    Some(E::A(D(0)))
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(5), b: 3u8, a: D(5) });
    show!("f0"); let _ = f0(P { c: D(4), b: 4u8, a: D(2) });
    show!("f0"); let _ = f0((match E::C { E::A(v5) => P { a: D(3), b: 3, c: D(13) }, E::B(v6, v7) if v7 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(0), b: 0, c: D(10) } }));
    show!("f0"); let _ = f0(P { c: D(7), b: 4u8, a: D(8) });
    show!("f1"); let _ = f1(({ let _ = None::<P>; let v15: u8 = 2u8; None::<P> }), D(4));
    show!("f1"); let _ = f1(Some(P { a: D(5), b: 5, c: D(15) }), D(2u8));
    show!("f1"); let _ = f1(Some(P { a: D(6), b: 6, c: D(16) }), mk(0u8));
    show!("f1"); let _ = f1(Some(P { a: D(2), b: 2, c: D(12) }), (P { a: D(4), b: 4, c: D(14) }).a);
    show!("f2"); let _ = f2("x");
    show!("f2"); let _ = f2(p(""));
    show!("f2"); let _ = f2(pick(false, "x", "yy"));
    show!("f2"); let _ = f2(pick(true, "x", "x"));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v20) => Vec::<bool>::new(), E::B(v21, v22) if v22 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), false);
    show!("f3"); let _ = f3((match None::<(bool, P)> { Some(v23) => Vec::<bool>::new(), None => Vec::<bool>::new() }), false);
    show!("f3"); let _ = f3(Vec::<bool>::new(), pick(true, false, true));
    show!("f3"); let _ = f3(({ let mut v24: Vec<bool> = Vec::new(); v24.push(true); v24 }), (8 == 2));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(P { a: D(2), b: 2, c: D(12) }, Vec::<P>::new(), 5u8);
    show!("f5"); let _ = f5(P { c: D(0), b: 0u8, a: D(7) }, Vec::<P>::new(), 8u8);
    show!("f5"); let _ = f5(P { c: D(7), b: 2u8, a: D(2) }, Vec::<P>::new(), 3u8);
    show!("f5"); let _ = f5(pick(false, P { a: D(5), b: 5, c: D(15) }, P { a: D(2), b: 2, c: D(12) }), Vec::<P>::new(), 2u8);
}

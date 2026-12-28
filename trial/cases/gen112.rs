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
fn f0(a0: (P, bool), a1: D, a2: u8) -> D {
    a1
}
fn f1(a0: D, a1: u8) -> &'static str {
    let mut v5: P = P { c: a0, b: ({ 7u8 }), a: D(2) };
    "x"
}
fn f2(a0: &'static str) -> D {
    let _ = (D(1u8), ({ let mut v8: u8 = ({ 8u8 }); let _ = P { c: (if !false { let mut v9: &'static str = ""; let v11 = |v10: u8| { for v12 in 0..3u8 { show!(7usize);
    let mut v13: Vec<E> = Vec::<E>::new(); } E::C }; let _ = v11(5u8); let _ = v11(0); D(5) } else { show!(v8); if let Some(v14) = Some(true) { let v15: Option<&'static str> = Some("yy");
    let mut v16: bool = v14; } D(0) }), b: v8, a: D(5) }; E::B(7, true) }));
    D(8)
}
fn f3(a0: u8, a1: u8, a2: &'static str) -> usize {
    if (false || false) { return 3usize; }
    let v21 = |v20: u8| { show!(v20); ({ pick(true, D(1), D(3)) }) }; let _ = v21(1u8); let _ = v21(7);
    0usize
}
fn f4(a0: D, a1: P) -> D {
    a0
}
fn f5(a0: (u8, E), a1: P) -> E {
    let v37: u8 = app(|_| (match (match Some("x") { Some(v35) => None::<u8>, None => Some(2u8) }) { Some(v36) => risk(v36), None => (P { a: D(1), b: 1, c: D(11) }).b }), 3u8);
    E::A(mk(v37))
}
fn main() {
    show!("f0"); let _ = f0((P { a: D(8), b: 8, c: D(18) }, true), D(5), 6u8);
    show!("f0"); let _ = f0((match None::<u8> { Some(v1) => (P { a: D(0), b: 0, c: D(10) }, true), None => (P { a: D(6), b: 6, c: D(16) }, true) }), D(0), 7u8);
    show!("f0"); let _ = f0((P { a: D(3), b: 3, c: D(13) }, true), mk(1u8), 2u8);
    show!("f0"); let _ = f0((match E::C { E::A(v2) => (P { a: D(7), b: 7, c: D(17) }, true), E::B(v3, v4) if v4 => (P { a: D(2), b: 2, c: D(12) }, false), _ => (P { a: D(0), b: 0, c: D(10) }, true) }), D(2), 8u8);
    show!("f1"); let _ = f1((if true { D(0) } else { for v6 in 0..3u8 { let _ = Vec::<D>::new();
if true { break }     let v7: u8 = 1u8; } D(1) }), 1u8);
    show!("f1"); let _ = f1(mk(0u8), ({ 1u8 }));
    show!("f1"); let _ = f1(D(5u8), ((1u8) * 6u8 % 20));
    show!("f1"); let _ = f1(mk(7u8), (7 as u8));
    show!("f2"); let _ = f2(p("x"));
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v17) => "yy", E::B(v18, v19) if v19 => "x", _ => "x" }));
    show!("f2"); let _ = f2(f1(D(5), 1u8));
    show!("f2"); let _ = f2(p("yy"));
    show!("f3"); let _ = f3(risk(8u8), ({ let mut v22: Option<u8> = Some(1u8); 7u8 }), "");
    show!("f3"); let _ = f3((match Some(P { a: D(8), b: 8, c: D(18) }) { Some(v23) => 8u8, None => 4u8 }), 5u8, "x");
    show!("f3"); let _ = f3((match Some("") { Some(v24) => 0u8, None => 0u8 }), 7u8, "");
    show!("f3"); let _ = f3(((5u8) * 2u8 % 20), (match E::B(1, false) { E::A(v25) => 7u8, E::B(v26, v27) if v27 => 8u8, _ => 3u8 }), "x");
    show!("f4"); let _ = f4(mk(6u8), ({ let v29 = |v28: u8| { let v31 = |v30: u8| { D(8) }; let _ = v31(7u8); let _ = v31(1); show!(5u8); E::A(D(6)) }; let _ = v29(2u8); let _ = v29(5); P { a: D(2), b: 2, c: D(12) } }));
    show!("f4"); let _ = f4((match E::C { E::A(v32) => D(5), E::B(v33, v34) if v34 => D(1), _ => D(2) }), P { a: D(4), b: 4, c: D(14) });
    show!("f4"); let _ = f4(D(7u8), P { c: D(7), b: 2u8, a: D(4) });
    show!("f4"); let _ = f4(app(|_| D(0), 1u8), P { a: D(5), b: 5, c: D(15) });
    show!("f5"); let _ = f5((0u8, E::B(4, false)), P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5((4u8, E::C), P { a: D(5), b: 5, c: D(15) });
    show!("f5"); let _ = f5((6u8, E::C), P { a: D(3), b: 3, c: D(13) });
    show!("f5"); let _ = f5(once(|| (3u8, E::A(D(0)))), P { c: D(7), b: 0u8, a: D(3) });
}

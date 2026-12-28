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
fn f0(a0: Vec<P>, a1: P) -> bool {
    (match Some((D(7), 0u8)) { Some(v1) => (if false { let _ = P { a: D(7), b: 7, c: D(17) }; true } else { true }), None => false })
}
fn f1() -> bool {
    ((f0(Vec::<P>::new(), P { a: D(8), b: 8, c: D(18) })) || false)
}
fn f2(a0: Option<u8>) -> &'static str {
    let _ = (p("x"), P { a: D(8), b: 8, c: D(18) });
    if !false { return pick(true, "yy", "x"); }
    show!((if pick((match E::B(7, true) { E::A(v5) => false, E::B(v6, v7) if v7 => v7, _ => false }), false, true) { let mut v8: D = D(4); 6 } else { 3 }));
    "x"
}
fn f3(a0: D, a1: E, a2: bool) -> E {
    let _ = once(|| pick(a2, E::B(7, true), E::B(1, false)));
    a1
}
fn f4(a0: D) -> Option<&'static str> {
    let mut v11: D = a0;
    let mut v25: (P, D) = (match (if (None::<bool>)? { let v15: (u8, (u8, D)) = (match pick(true, E::A(D(3)), E::C) { E::A(v12) => Some((2u8, (1u8, D(6)))), E::B(v13, v14) if v14 => Some((3u8, (1u8, D(2)))), _ => once(|| None::<(u8, (u8, D))>) })?; (None::<E>)? } else { v11 = (match E::B(7, true) { E::A(v16) => P { a: D(0), b: 0, c: D(10) }, E::B(v17, v18) if v18 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(5), b: 5, c: D(15) } }).c; E::B(8u8, true) }) { E::A(v19) => (match E::C { E::A(v22) => (P { a: D(0), b: 0, c: D(10) }, D(3)), E::B(v23, v24) if v24 => (P { a: D(0), b: 0, c: D(10) }, v11), _ => (P { a: D(3), b: 3, c: D(13) }, D(8)) }), E::B(v20, v21) if v21 => (P { a: D(2), b: 2, c: D(12) }, D(8u8)), _ => (P { a: D(0), b: 0, c: D(10) }, D(8)) });
    None::<&'static str>
}
fn f5(a0: &'static str) -> D {
    (match Some(D(5)) { Some(v30) => ({ let v31: i32 = 8; let v32: Vec<i32> = Vec::<i32>::new(); D(5) }), None => D(1) })
}
fn main() {
    show!("f0"); let _ = f0(pick(true, Vec::<P>::new(), Vec::<P>::new()), P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0((match E::A(D(6)) { E::A(v2) => Vec::<P>::new(), E::B(v3, v4) if v4 => Vec::<P>::new(), _ => Vec::<P>::new() }), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0(once(|| Vec::<P>::new()), P { c: D(4), b: 2u8, a: D(7) });
    show!("f0"); let _ = f0(Vec::<P>::new(), P { c: D(8), b: 7u8, a: D(7) });
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match Some(D(4)) { Some(v9) => None::<u8>, None => Some(2u8) }));
    show!("f2"); let _ = f2(pick(false, Some(6u8), Some(5u8)));
    show!("f2"); let _ = f2(({ None::<u8> }));
    show!("f2"); let _ = f2((if true { Some(6u8) } else { None::<u8> }));
    show!("f3"); let _ = f3(mk(2u8), E::A(D(1)), true);
    show!("f3"); let _ = f3(D(0), once(|| E::B(7, true)), true);
    show!("f3"); let _ = f3(mk(5u8), E::A(D(0)), true);
    show!("f3"); let _ = f3((match None::<bool> { Some(v10) => D(6), None => D(2) }), E::A(D(3)), true);
    show!("f4"); let _ = f4((P { a: D(3), b: 3, c: D(13) }).c);
    show!("f4"); let _ = f4(({ let mut v26: u8 = 5u8; D(5) }));
    show!("f4"); let _ = f4(mk(2u8));
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v27) => D(4), E::B(v28, v29) if v29 => D(1), _ => D(5) }));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5(f2(Some(7u8)));
}

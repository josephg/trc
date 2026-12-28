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
fn f0(a0: D) -> i32 {
    8
}
fn f1(a0: Option<bool>, a1: E, a2: u8) -> usize {
    let _ = once(|| P { c: mk(a2), b: pick(false, 7u8, a2), a: D(2) });
    8usize
}
fn f2(a0: D, a1: bool, a2: P) -> &'static str {
    show!(((a2.b + ((({ 8u8 }) + 8u8) % 60)) % 60));
    if let Some(v3) = (match None::<u8> { Some(v2) => pick(false, None::<Option<u8>>, None::<Option<u8>>), None => Some(Some(1u8)) }) { let mut v4: i32 = 8;
    let v5: bool = a1; }
    "yy"
}
fn f3(a0: E, a1: bool, a2: D) -> u8 {
    let _ = (match ({ let _ = once(|| E::B(({ let _ = (match E::B((P { a: D(4), b: 4, c: D(14) }).b, a1) { E::A(v6) => (if a1 { show!((match Some(D(8)) { Some(v9) => "x", None => "yy" })); (6u8, 5) } else { (8u8, 1) }), E::B(v7, v8) if v8 => (8u8, 6), _ => (2u8, 6) }); 8u8 }), a1)); a0 }) { E::A(v10) => P { a: D(8), b: 8, c: D(18) }, E::B(v11, v12) if v12 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(1), b: 1, c: D(11) } });
    2u8
}
fn f4(a0: (&'static str, u8), a1: bool) -> (i32, &'static str) {
    (8, p("x"))
}
fn f5(a0: Vec<D>, a1: E) -> Vec<P> {
    let _ = ({ let mut v18: Vec<i32> = Vec::new(); v18.push(f0(D(0u8))); v18 });
    Vec::<P>::new()
}
fn main() {
    show!("f0"); let _ = f0(D(2u8));
    show!("f0"); let _ = f0((P { a: D(3), b: 3, c: D(13) }).a);
    show!("f0"); let _ = f0(D(8u8));
    show!("f0"); let _ = f0(once(|| D(0)));
    show!("f1"); let _ = f1(None::<bool>, (match None::<D> { Some(v1) => E::C, None => E::A(D(0)) }), 6u8);
    show!("f1"); let _ = f1(None::<bool>, E::B(5u8, true), 7u8);
    show!("f1"); let _ = f1(({ Some(false) }), E::A(D(0)), 2u8);
    show!("f1"); let _ = f1(Some(false), E::B(3u8, true), 2u8);
    show!("f2"); let _ = f2(D(8), (false || false), P { a: D(7), b: 7, c: D(17) });
    show!("f2"); let _ = f2(pick(true, D(5), D(3)), true, P { a: D(3), b: 3, c: D(13) });
    show!("f2"); let _ = f2(mk(7u8), false, P { a: D(5), b: 5, c: D(15) });
    show!("f2"); let _ = f2(mk(2u8), ((6usize) < (4usize)), P { a: D(7), b: 7, c: D(17) });
    show!("f3"); let _ = f3(E::A(D(0)), (0 == 0), D(6));
    show!("f3"); let _ = f3(E::B(0u8, true), false, D(5));
    show!("f3"); let _ = f3((if true { let v14 = |v13: u8| { Vec::<u8>::new() }; let _ = v14(8u8); let _ = v14(3); E::A(D(0)) } else { let _ = E::A(D(3)); show!(8usize); E::A(D(3)) }), true, D(4));
    show!("f3"); let _ = f3(E::A(D(0)), (false || false), D(5));
    show!("f4"); let _ = f4((if false { let _ = Vec::<D>::new(); ("x", 0u8) } else { let _ = D(2); ("yy", 6u8) }), true);
    show!("f4"); let _ = f4(app(|_| ("yy", 3u8), 2u8), ((3usize) < (3usize)));
    show!("f4"); let _ = f4(("yy", 1u8), false);
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v15) => ("yy", 3u8), E::B(v16, v17) if v17 => ("yy", 8u8), _ => ("yy", 5u8) }), false);
    show!("f5"); let _ = f5(({ let mut v19: Vec<D> = Vec::new(); v19.push(D(1)); v19 }), (match Some(2u8) { Some(v20) => E::C, None => E::B(4, false) }));
    show!("f5"); let _ = f5(({ let mut v21: Vec<D> = Vec::new(); v21.push(D(7)); v21 }), E::B(0u8, true));
    show!("f5"); let _ = f5(({ let mut v22: Vec<D> = Vec::new(); v22.push(D(1)); v22 }), ({ let v23: i32 = 0; E::A(D(6)) }));
    show!("f5"); let _ = f5(({ let mut v24: Vec<D> = Vec::new(); v24.push(D(8)); v24 }), (if true { if false { show!(true);
    let mut v25: &'static str = ""; } E::A(D(0)) } else { E::B(1, false) }));
}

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
fn f0(a0: u8) -> i32 {
    let mut v8: u8 = (match ({ let v1: D = mk(a0); pick(false, E::C, E::A(D(6))) }) { E::A(v2) => 1u8, E::B(v3, v4) if v4 => v3, _ => pick((match E::B(1, false) { E::A(v5) => false, E::B(v6, v7) if v7 => true, _ => false }), a0, a0) });
    let mut v9: bool = (((0usize) * 6usize % 20) == (("").len()));
    (match E::A(D(1)) { E::A(v10) => 3, E::B(v11, v12) if v12 => 8, _ => 8 })
}
fn f1(a0: i32) -> bool {
    app(|_| false, 0u8)
}
fn f2(a0: &'static str, a1: &'static str) -> Option<D> {
    let v15 = |v14: u8| { let mut v17: P = (if false { let v16: &'static str = "x"; P { a: D(8), b: 8, c: D(18) } } else { show!(""); P { a: D(0), b: 0, c: D(10) } }); v14 }; let _ = v15(3u8); let _ = v15(8);
    Some(D(3))
}
fn f3(a0: u8) -> P {
    ({ let _ = Some(0); if true { let mut v18: i32 = 1;
    let mut v19: u8 = 5u8; } else { let v20: usize = 1usize; } P { a: D(2), b: 2, c: D(12) } })
}
fn f4() -> Option<P> {
    if ((Some(Some(true)))?)? { let _ = ((match E::A(D(8)) { E::A(v25) => ({ P { a: D(4), b: 4, c: D(14) } }), E::B(v26, v27) if v27 => (if v27 { let mut v31: P = (match E::B(2u8, false) { E::A(v28) => P { a: D(2), b: 2, c: D(12) }, E::B(v29, v30) if v30 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(8), b: 8, c: D(18) } }); v31 } else { if false { return Some(P { a: D(8), b: 8, c: D(18) }); } let _ = None::<E>; P { a: D(2), b: 2, c: D(12) } }), _ => P { a: D(8), b: 8, c: D(18) } }), 1);
    let v32: D = D(1); } else {  }
    Some(P { a: D(3), b: 3, c: D(13) })
}
fn f5(a0: P, a1: bool) -> usize {
    (match Some(Vec::<D>::new()) { Some(v33) => (match Some((4u8, 4u8)) { Some(v34) => 1usize, None => 0usize }), None => 0usize })
}
fn main() {
    show!("f0"); let _ = f0(p(2u8));
    show!("f0"); let _ = f0(((1u8) * 2u8 % 20));
    show!("f0"); let _ = f0((None::<D>).more());
    show!("f0"); let _ = f0(({ let _ = Some(6u8); let mut v13: usize = 4usize; 2u8 }));
    show!("f1"); let _ = f1(p(0));
    show!("f1"); let _ = f1(pick(true, 2, 4));
    show!("f1"); let _ = f1(((7usize) as i32));
    show!("f1"); let _ = f1(4);
    show!("f2"); let _ = f2(p(""), ({ show!(5); "" }));
    show!("f2"); let _ = f2(p(""), p(""));
    show!("f2"); let _ = f2(p("yy"), app(|_| "yy", 6u8));
    show!("f2"); let _ = f2(p("yy"), ({ "yy" }));
    show!("f3"); let _ = f3(app(|_| 4u8, 7u8));
    show!("f3"); let _ = f3(1u8);
    show!("f3"); let _ = f3((if true { show!(7); for v21 in 0..4u8 { for v22 in 0..3u8 { if false { break }     let v23: E = E::A(D(3)); }
    let _ = D(5); } 4u8 } else { let mut v24: E = E::A(D(3)); let _ = (D(0), 0usize); 4u8 }));
    show!("f3"); let _ = f3(risk(0u8));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(f3(7u8), ({ let _ = (7, false); let mut v35: Option<D> = None::<D>; true }));
    show!("f5"); let _ = f5(P { c: D(6), b: 5u8, a: D(7) }, false);
    show!("f5"); let _ = f5(P { a: D(5), b: 5, c: D(15) }, (false && false));
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v36) => P { a: D(5), b: 5, c: D(15) }, E::B(v37, v38) if v38 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(2), b: 2, c: D(12) } }), true);
}

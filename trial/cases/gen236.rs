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
fn f0(a0: i32) -> u8 {
    let v5: &'static str = (match Some((if true { if (if true { false } else { false }) { return pick(true, 1u8, 3u8); } Some(true) } else { None::<bool> })) { Some(v1) => (match E::A(D(3)) { E::A(v2) => "yy", E::B(v3, v4) if v4 => "yy", _ => p("x") }), None => ({ p("yy") }) });
    ((((0u8 + 0u8) % 60) + 5u8) % 60)
}
fn f1(a0: P, a1: E, a2: P) -> D {
    let _ = (match a1 { E::A(v9) => ({ if true { let v12: Vec<usize> = Vec::<usize>::new();
    let v13: u8 = 0u8; } (D(6), "x") }), E::B(v10, v11) if v11 => (D(8), "x"), _ => (D(7), "") });
    D(1)
}
fn f2(a0: bool) -> P {
    P { c: D(4u8), b: 5u8, a: D(8) }
}
fn f3() -> D {
    mk(pick(false, 2u8, 6u8))
}
fn f4(a0: Option<D>, a1: Option<&'static str>) -> usize {
    show!(p("x"));
    if (((0usize) as i32) < ({ let v23: &'static str = "x"; 7 })) { let v25 = |v24: u8| { let v26: P = P { a: D(8), b: 8, c: D(18) }; let v28 = |v27: u8| { (true, P { a: D(3), b: 3, c: D(13) }) }; let _ = v28(5u8); let _ = v28(0); 3 }; let _ = v25(7u8); let _ = v25(1);
    let _ = D(4); }
    0usize
}
fn f5() -> i32 {
    if (match ({ let v41: Vec<D> = Vec::<D>::new(); None::<bool> }) { Some(v42) => true, None => true }) { let v43: bool = false;
    let mut v44: D = D(6); } else { let _ = Vec::<D>::new(); }
    8
}
fn main() {
    show!("f0"); let _ = f0(((0u8) as i32));
    show!("f0"); let _ = f0((5 * 2 % 20));
    show!("f0"); let _ = f0((match E::A(D(6)) { E::A(v6) => 0, E::B(v7, v8) if v8 => 7, _ => 1 }));
    show!("f0"); let _ = f0(p(4));
    show!("f1"); let _ = f1(P { c: D(5), b: 2u8, a: D(0) }, E::B(1, false), P { a: D(8), b: 8, c: D(18) });
    show!("f1"); let _ = f1((match E::C { E::A(v14) => P { a: D(3), b: 3, c: D(13) }, E::B(v15, v16) if v16 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(2), b: 2, c: D(12) } }), E::B(1, false), P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1(P { c: D(0), b: 3u8, a: D(8) }, E::B(4, false), P { a: D(5), b: 5, c: D(15) });
    show!("f1"); let _ = f1(P { a: D(4), b: 4, c: D(14) }, E::A(D(7)), P { a: D(1), b: 1, c: D(11) });
    show!("f2"); let _ = f2((if true { show!(4u8); if true { let mut v17: (i32, E) = (1, E::C);
    let v19 = |v18: u8| { D(6) }; let _ = v19(6u8); let _ = v19(4); } true } else { false }));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v20) => true, E::B(v21, v22) if v22 => false, _ => false }));
    show!("f2"); let _ = f2((5 < 7));
    show!("f2"); let _ = f2(true);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let mut v29: Option<Vec<&'static str>> = None::<Vec<&'static str>>; let _ = Some(D(2)); None::<D> }), None::<&'static str>);
    show!("f4"); let _ = f4(Some(D(1)), (Some(7u8)).map(|v30| "x"));
    show!("f4"); let _ = f4(Some(D(3)), app(|_| None::<&'static str>, 7u8));
    show!("f4"); let _ = f4(Some(D(0)), (if false { for v31 in 0..4u8 { let mut v32: ((E, i32), (i32, u8)) = ((E::B(4, false), 1), (2, 8u8));
    let v34 = |v33: u8| { let v35: &'static str = "x"; E::B(1, false) }; let _ = v34(3u8); let _ = v34(2); } let mut v36: (usize, (usize, u8)) = (2usize, (3usize, 0u8)); None::<&'static str> } else { let v38 = |v37: u8| { let v39: u8 = v37; let mut v40: &'static str = ""; 7u8 }; let _ = v38(3u8); let _ = v38(7); Some("x") }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

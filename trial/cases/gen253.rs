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
fn f0(a0: &'static str, a1: (D, D), a2: Option<P>) -> D {
    mk(7u8)
}
fn f1(a0: u8, a1: E, a2: &'static str) -> P {
    let v9: u8 = a0;
    let _ = (if ({ if !true { return P { c: D(6), b: 2u8, a: D(7) }; } let v19: P = (match (if ((0usize) < (7usize)) { let mut v17: Option<i32> = ({ if (if (match E::A(D(6)) { E::A(v10) => true, E::B(v11, v12) if v12 => false, _ => false }) { show!((a0 == a0)); (if true { true } else { true }) } else { let mut v13: &'static str = p("x"); pick(true, false, true) }) { if ((!true) && true) { for v14 in 0..4u8 { let v15: u8 = v14;
if true { break } }
    let mut v16: i32 = 2; } else { if true { return P { a: D(0), b: 0, c: D(10) }; } } } else {  } Some(1) }); Some((D(7), 2u8)) } else { Some((D(3), 5u8)) }) { Some(v18) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(1), b: 1, c: D(11) } }); true }) { for v20 in 0..2u8 { show!(a0);
if false { continue }     let mut v21: Option<D> = Some(D(7)); } D(1) } else { if true { for v22 in 0..2u8 { let v23: Vec<Vec<i32>> = Vec::<Vec<i32>>::new();
    let mut v24: u8 = 6u8; } } else { for v25 in 0..2u8 { if true { break }     show!(true); } } let mut v26: Vec<(u8, i32)> = Vec::<(u8, i32)>::new(); D(6) });
    P { a: D(8), b: 8, c: D(18) }
}
fn f2() -> &'static str {
    show!((match E::B(app(|_| 4u8, 4u8), false) { E::A(v32) => (match Some(4) { Some(v35) => p(3u8), None => 1u8 }), E::B(v33, v34) if v34 => (match E::B(4, false) { E::A(v36) => 4u8, E::B(v37, v38) if v38 => v37, _ => v33 }), _ => 6u8 }));
    "yy"
}
fn f3(a0: u8, a1: E, a2: bool) -> P {
    if ((match E::B(4, false) { E::A(v39) => false, E::B(v40, v41) if v41 => true, _ => a2 }) || true) { let v42: (Option<P>, D) = (None::<P>, D(7)); }
    P { a: D(0), b: 0, c: D(10) }
}
fn f4(a0: Vec<u8>, a1: Option<&'static str>, a2: Option<D>) -> Option<&'static str> {
    if let Some(v43) = Some(Vec::<usize>::new()) { let v45 = |v44: u8| { let mut v46: &'static str = p("yy"); show!(5usize); once(|| E::C) }; let _ = v45(2u8); let _ = v45(6); }
    a1
}
fn f5(a0: u8, a1: bool, a2: (usize, usize)) -> P {
    for v52 in 0..3u8 { let v54 = |v53: u8| { ({ (match Some(2) { Some(v55) => "yy", None => "yy" }) }) }; let _ = v54(1u8); let _ = v54(1);
    let v56: D = D(3); }
    P { a: D(5), b: 5, c: D(15) }
}
fn main() {
    show!("f0"); let _ = f0(p("x"), (match E::C { E::A(v1) => (D(7), D(1)), E::B(v2, v3) if v3 => (D(4), D(4)), _ => (D(6), D(3)) }), Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f0"); let _ = f0((match None::<usize> { Some(v4) => "", None => "" }), (D(5), D(6)), Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f0"); let _ = f0(p("x"), (match None::<i32> { Some(v5) => (D(1), D(4)), None => (D(6), D(7)) }), None::<P>);
    show!("f0"); let _ = f0((match E::C { E::A(v6) => "", E::B(v7, v8) if v8 => "yy", _ => "" }), (D(8), D(4)), Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f1"); let _ = f1(app(|_| 6u8, 6u8), (match E::B(7, true) { E::A(v27) => E::A(D(6)), E::B(v28, v29) if v29 => E::C, _ => E::B(1, false) }), "");
    show!("f1"); let _ = f1(((3u8) * 2u8 % 20), E::A(D(2)), "yy");
    show!("f1"); let _ = f1((if true { let v31 = |v30: u8| { let _ = P { a: D(5), b: 5, c: D(15) }; Some(E::B(4, false)) }; let _ = v31(1u8); let _ = v31(4); 1u8 } else { 8u8 }), E::B(7, true), "x");
    show!("f1"); let _ = f1((D(8)).get(), E::A(D(3)), "yy");
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(once(|| 3u8), pick(false, E::C, E::B(1, false)), false);
    show!("f3"); let _ = f3(p(4u8), E::A(D(0)), true);
    show!("f3"); let _ = f3(((7u8 + 1u8) % 60), E::B(4, false), true);
    show!("f3"); let _ = f3(once(|| 7u8), E::A(D(0)), true);
    show!("f4"); let _ = f4(({ let mut v47: Vec<u8> = Vec::new(); v47.push(1u8); v47 }), pick(false, None::<&'static str>, None::<&'static str>), None::<D>);
    show!("f4"); let _ = f4(app(|_| Vec::<u8>::new(), 4u8), (if false { if true { let mut v48: u8 = 1u8;
    let _ = (2u8, 0usize); } let _ = None::<D>; Some("yy") } else { let mut v49: u8 = 4u8; Some("x") }), Some(D(6)));
    show!("f4"); let _ = f4(pick(true, Vec::<u8>::new(), Vec::<u8>::new()), Some("x"), Some(D(5)));
    show!("f4"); let _ = f4(({ let mut v50: Vec<u8> = Vec::new(); v50.push(4u8); v50 }), (None::<u8>).map(|v51| ""), Some(D(4)));
    show!("f5"); let _ = f5(pick(true, 6u8, 2u8), false, (5usize, 5usize));
    show!("f5"); let _ = f5(((3u8 + 3u8) % 60), false, (3usize, 4usize));
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v57) => 7u8, E::B(v58, v59) if v59 => v58, _ => 7u8 }), true, (1usize, 7usize));
    show!("f5"); let _ = f5((D(7)).eat(), (match Some(D(1)) { Some(v60) => true, None => true }), (4usize, 6usize));
}

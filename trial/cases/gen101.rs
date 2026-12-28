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
fn f0(a0: u8, a1: usize) -> usize {
    a1
}
fn f1(a0: Option<bool>, a1: D, a2: D) -> E {
    (match (match E::A(D(3)) { E::A(v2) => E::B(4, false), E::B(v3, v4) if v4 => E::C, _ => E::C }) { E::A(v5) => E::A(D(6)), E::B(v6, v7) if v7 => E::B(1, false), _ => E::A(D(3)) })
}
fn f2(a0: (E, D), a1: Option<u8>, a2: P) -> &'static str {
    let mut v14: Vec<Option<u8>> = ({ let mut v13: Vec<Option<u8>> = Vec::new(); v13.push(Some(pick(true, 5u8, 6u8))); v13 });
    "x"
}
fn f3(a0: &'static str) -> i32 {
    let mut v47: u8 = (if (false || false) { let v43: i32 = (match app(|_| E::A(D(7)), 0u8) { E::A(v28) => (if (match E::B(7, true) { E::A(v31) => true, E::B(v32, v33) if v33 => v33, _ => true }) { let _ = (match ({ let mut v35: bool = once(|| ((if false { let _ = app(|_| ((4 * 7 % 20), (match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v34) => 1u8, None => 0u8 })), 5u8); show!(6usize); false } else { let _ = Some(4); let _ = E::A(D(6)); true }) || false)); let _ = None::<bool>; E::B(1, false) }) { E::A(v36) => None::<i32>, E::B(v37, v38) if v38 => Some(0), _ => Some(4) }); 7 } else { if false { if true { return 6; } } else {  } if let Some(v39) = Some("x") { for v40 in 0..2u8 { if false { break }     let v42 = |v41: u8| { (D(6), 2u8) }; let _ = v42(5u8); let _ = v42(1); } } 1 }), E::B(v29, v30) if v30 => 1, _ => 6 }); if let Some(v44) = Some(Some("")) { let mut v45: P = P { a: D(7), b: 7, c: D(17) };
    let mut v46: u8 = 0u8; } 3u8 } else { 4u8 });
    1
}
fn f4(a0: E, a1: u8) -> D {
    let v51 = |v50: u8| { (match E::A(D(4)) { E::A(v52) => (E::C, false), E::B(v53, v54) if v54 => once(|| (E::C, true)), _ => (E::B(7, true), false) }) }; let _ = v51(0u8); let _ = v51(5);
    D(6)
}
fn f5(a0: E, a1: Vec<u8>, a2: Option<&'static str>) -> E {
    let v55: E = E::A(D((D(4)).get()));
    v55
}
fn main() {
    show!("f0"); let _ = f0((match Some("x") { Some(v1) => 1u8, None => 8u8 }), 3usize);
    show!("f0"); let _ = f0((P { a: D(5), b: 5, c: D(15) }).b, app(|_| 5usize, 8u8));
    show!("f0"); let _ = f0(pick(true, 1u8, 2u8), 0usize);
    show!("f0"); let _ = f0(pick(true, 1u8, 8u8), 2usize);
    show!("f1"); let _ = f1((match Some(true) { Some(v8) => None::<bool>, None => None::<bool> }), D(1), D(2));
    show!("f1"); let _ = f1(({ for v9 in 0..4u8 { let v10: E = E::B(4, false);
    let mut v11: u8 = v9; } Some(true) }), D(2), D(1));
    show!("f1"); let _ = f1(Some(true), D(7u8), D(4));
    show!("f1"); let _ = f1((None::<u8>).map(|v12| false), D(1), D(1));
    show!("f2"); let _ = f2((E::B(1, false), D(7)), (match E::B(7, true) { E::A(v15) => Some(2u8), E::B(v16, v17) if v17 => None::<u8>, _ => Some(8u8) }), P { a: D(4), b: 4, c: D(14) });
    show!("f2"); let _ = f2(({ let v19 = |v18: u8| { let v20: (u8, D) = (4u8, D(3)); Vec::<E>::new() }; let _ = v19(7u8); let _ = v19(3); (E::B(1, false), D(3)) }), None::<u8>, P { a: D(1), b: 1, c: D(11) });
    show!("f2"); let _ = f2((E::A(D(6)), D(5)), (match Some((5, true)) { Some(v21) => None::<u8>, None => None::<u8> }), P { a: D(8), b: 8, c: D(18) });
    show!("f2"); let _ = f2(({ show!(3u8); let v23 = |v22: u8| { let v25 = |v24: u8| { let v27 = |v26: u8| { 6 }; let _ = v27(4u8); let _ = v27(4); D(0) }; let _ = v25(5u8); let _ = v25(2); show!(7u8); "yy" }; let _ = v23(0u8); let _ = v23(7); (E::A(D(0)), D(4)) }), Some(8u8), P { a: D(7), b: 7, c: D(17) });
    show!("f3"); let _ = f3((if true { let mut v48: (&'static str, Vec<i32>) = ("x", Vec::<i32>::new()); let _ = D(5); "yy" } else { if true { show!(7u8);
    let _ = E::C; } else { for v49 in 0..2u8 { show!(4u8);
if true { break } } } let _ = Vec::<D>::new(); "yy" }));
    show!("f3"); let _ = f3(app(|_| "x", 5u8));
    show!("f3"); let _ = f3(p(""));
    show!("f3"); let _ = f3(once(|| ""));
    show!("f4"); let _ = f4(once(|| E::A(D(6))), ((0u8) * 1u8 % 20));
    show!("f4"); let _ = f4(once(|| E::A(D(0))), 0u8);
    show!("f4"); let _ = f4(E::A(D(1)), (4 as u8));
    show!("f4"); let _ = f4(E::A(D(1)), risk(6u8));
    show!("f5"); let _ = f5(E::A(D(3)), ({ let mut v56: Vec<u8> = Vec::new(); v56.push(8u8); v56 }), Some("yy"));
    show!("f5"); let _ = f5(E::B(4, false), ({ let mut v57: Vec<u8> = Vec::new(); v57.push(5u8); v57 }), Some("x"));
    show!("f5"); let _ = f5((match None::<bool> { Some(v58) => E::C, None => E::C }), Vec::<u8>::new(), None::<&'static str>);
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v59) => E::B(1, false), E::B(v60, v61) if v61 => E::A(D(6)), _ => E::C }), Vec::<u8>::new(), Some(""));
}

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
fn f0(a0: i32, a1: (D, &'static str)) -> P {
    if (match None::<Vec<P>> { Some(v1) => true, None => true }) { return (match E::B(4, false) { E::A(v2) => P { a: D(6), b: 6, c: D(16) }, E::B(v3, v4) if v4 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(0), b: 0, c: D(10) } }); }
    P { a: D(7), b: 7, c: D(17) }
}
fn f1(a0: P, a1: bool, a2: Option<u8>) -> E {
    ({ let v19: D = D(0); let _ = (1u8, D(7)); E::B(7, true) })
}
fn f2(a0: D, a1: Vec<u8>, a2: P) -> Option<u8> {
    let v27: Vec<P> = (match E::A(D(0)) { E::A(v24) => Some(Vec::<P>::new()), E::B(v25, v26) if v26 => Some(Vec::<P>::new()), _ => Some(Vec::<P>::new()) })?;
    if (3 == 2) { return Some(0u8); }
    let v28: (&'static str, usize) = (p("x"), ((v27.len()) * 4usize % 20));
    for v29 in 0..4u8 { let _ = (v29, E::A(D(0))); }
    None::<u8>
}
fn f3() -> u8 {
    show!((if (0 < 4) { show!((if (if true { ((8usize) < (1usize)) } else { let v31: u8 = 0u8; true }) { let mut v32: Option<i32> = Some(3); false } else { true })); 6u8 } else { let mut v33: P = P { a: D(8), b: 8, c: D(18) }; 8u8 }));
    3u8
}
fn f4(a0: &'static str, a1: E) -> &'static str {
    let v35 = |v34: u8| { a0 }; let _ = v35(4u8); let _ = v35(6);
    let _ = (if !((7usize) == (8usize)) { (if ({ true }) { once(|| Vec::<&'static str>::new()) } else { let _ = ({ let mut v36: Vec<&'static str> = Vec::new(); v36.push(pick((3 < 7), "yy", a0)); v36 }); Vec::<&'static str>::new() }) } else { let _ = D(2); Vec::<&'static str>::new() });
    "x"
}
fn f5(a0: E, a1: P) -> (usize, &'static str) {
    let mut v40: i32 = (({ app(|_| 4, 6u8) }) * 1 % 20);
    let v50: Vec<Vec<u8>> = (match (Some(2u8)).map(|v41| v41) { Some(v42) => (match Some(5u8) { Some(v43) => Vec::<Vec<u8>>::new(), None => Vec::<Vec<u8>>::new() }), None => (if ({ let v45 = |v44: u8| { let mut v46: P = P { a: D(7), b: 7, c: D(17) }; let mut v47: &'static str = ""; D(6) }; let _ = v45(0u8); let _ = v45(6); if false { v40 = (v40 + 3) % 50;
    let _ = D(7); } else { show!(3); } false }) { if true { return (7usize, "yy"); } let mut v48: Option<Vec<&'static str>> = Some(Vec::<&'static str>::new()); Vec::<Vec<u8>>::new() } else { let mut v49: (D, Option<P>) = (D(4), None::<P>); Vec::<Vec<u8>>::new() }) });
    (1usize, "yy")
}
fn main() {
    show!("f0"); let _ = f0((if true { let v6 = |v5: u8| { let v7: Vec<(P, E)> = Vec::<(P, E)>::new(); "yy" }; let _ = v6(6u8); let _ = v6(2); if false { let _ = Vec::<i32>::new();
    let v8: Option<u8> = Some(8u8); } else { let v10 = |v9: u8| { let v12 = |v11: u8| { let _ = Vec::<&'static str>::new(); (2, P { a: D(0), b: 0, c: D(10) }) }; let _ = v12(8u8); let _ = v12(1); show!(false); (D(2), 0u8) }; let _ = v10(0u8); let _ = v10(8); } 5 } else { let _ = D(5); let mut v13: usize = 0usize; 3 }), (D(7), "yy"));
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v14) => 6, E::B(v15, v16) if v16 => 0, _ => 2 }), (D(2), "x"));
    show!("f0"); let _ = f0(((6usize) as i32), once(|| (D(4), "x")));
    show!("f0"); let _ = f0(0, (if true { let v17: Option<D> = Some(D(5)); let v18: &'static str = ""; (D(4), "yy") } else { (D(4), "x") }));
    show!("f1"); let _ = f1((match Some(6u8) { Some(v20) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(7), b: 7, c: D(17) } }), false, Some(6u8));
    show!("f1"); let _ = f1((match Some(Some(D(5))) { Some(v21) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(7), b: 7, c: D(17) } }), true, Some(0u8));
    show!("f1"); let _ = f1(P { c: D(4), b: 0u8, a: D(2) }, false, Some(7u8));
    show!("f1"); let _ = f1((if false { let mut v22: Vec<Option<usize>> = Vec::<Option<usize>>::new(); P { a: D(8), b: 8, c: D(18) } } else { let v23: u8 = 3u8; P { a: D(6), b: 6, c: D(16) } }), true, None::<u8>);
    show!("f2"); let _ = f2((if true { D(1) } else { D(4) }), Vec::<u8>::new(), P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(D(7), ({ let mut v30: Vec<u8> = Vec::new(); v30.push(7u8); v30 }), P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(D(7u8), ({ Vec::<u8>::new() }), P { a: D(5), b: 5, c: D(15) });
    show!("f2"); let _ = f2(pick(true, D(3), D(2)), Vec::<u8>::new(), P { a: D(4), b: 4, c: D(14) });
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let v38 = |v37: u8| { Vec::<u8>::new() }; let _ = v38(7u8); let _ = v38(2); let mut v39: (u8, E) = (7u8, E::A(D(3))); "" }), E::B(1, false));
    show!("f4"); let _ = f4("", app(|_| E::B(1, false), 5u8));
    show!("f4"); let _ = f4(p("x"), ({ show!(true); E::B(7, true) }));
    show!("f4"); let _ = f4(p("x"), pick(true, E::C, E::B(1, false)));
    show!("f5"); let _ = f5(E::B(7u8, false), P { a: D(4), b: 4, c: D(14) });
    show!("f5"); let _ = f5(E::B(8u8, true), P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5(E::A(D(4)), P { c: D(2), b: 5u8, a: D(0) });
    show!("f5"); let _ = f5(E::C, (match None::<&'static str> { Some(v51) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(4), b: 4, c: D(14) } }));
}

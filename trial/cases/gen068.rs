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
fn f0(a0: bool, a1: u8, a2: bool) -> usize {
    let mut v4: Option<E> = (match (match Some((0u8, true)) { Some(v2) => Some(2u8), None => Some(0u8) }).map(|v1| None::<usize>) { Some(v3) => pick(a2, pick(a0, Some(E::B(7, true)), Some(E::B(1, false))), (if a0 { Some(E::A(D(3))) } else { show!("x"); Some(E::B(4, false)) })), None => Some(E::C) });
    6usize
}
fn f1() -> D {
    let mut v7: u8 = ((match (Some(1u8)).map(|v5| 3u8) { Some(v6) => 8u8, None => 4u8 }) * 4u8 % 20);
    D(0)
}
fn f2() -> E {
    let v9 = |v8: u8| { let mut v10: u8 = v8; pick(false, app(|_| (E::A(D(3)), true), 5u8), (if false { let v12 = |v11: u8| { ({ let mut v13: Vec<D> = Vec::new(); v13.push(({ D(6) })); v13 }) }; let _ = v12(4u8); let _ = v12(3); let mut v15: P = P { c: (match Some(D(2)) { Some(v14) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(1), b: 1, c: D(11) } }).c, b: v10, a: once(|| (P { a: D(6), b: 6, c: D(16) }).c) }; (E::C, false) } else { let mut v18: Vec<Vec<&'static str>> = ({ let mut v16: Vec<Vec<&'static str>> = Vec::new(); v16.push(({ let mut v17: Vec<&'static str> = Vec::new(); v17.push(""); v17 })); v16 }); (E::A(D(6)), true) })) }; let _ = v9(7u8); let _ = v9(7);
    if let Some(v22) = (if (6 < 0) { (match E::C { E::A(v19) => None::<E>, E::B(v20, v21) if v21 => Some(E::C), _ => None::<E> }) } else { Some(E::B(1, false)) }) { for v23 in 0..2u8 { let v24: usize = 3usize; } }
    for v25 in 0..4u8 { let v27 = |v26: u8| { p((match None::<D> { Some(v28) => v26, None => v25 })) }; let _ = v27(4u8); let _ = v27(4); }
    app(|_| E::C, 6u8)
}
fn f3() -> D {
    let mut v60: P = (if (match (match None::<bool> { Some(v29) => E::A(D(6)), None => E::A(D(0)) }) { E::A(v30) => (if false { for v33 in 0..2u8 { for v34 in 0..4u8 { let v36 = |v35: u8| { Some(false) }; let _ = v36(2u8); let _ = v36(5);
    let _ = E::A(D(0)); }
if false { break } } let v37: D = D(3); true } else { let v38: bool = true; let v40 = |v39: u8| { for v41 in 0..2u8 { let mut v42: u8 = 1u8;
if v38 { continue }     show!(7u8); } Vec::<u8>::new() }; let _ = v40(2u8); let _ = v40(2); v38 }), E::B(v31, v32) if v32 => false, _ => true }) { if true { if true { if true { let _ = P { a: D(0), b: 0, c: D(10) };
    let mut v43: Vec<(&'static str, D)> = Vec::<(&'static str, D)>::new(); } else { if false { return D(8); } }
    if true { let v45 = |v44: u8| { 7u8 }; let _ = v45(2u8); let _ = v45(0);
    let v46: E = E::B(7, true); } else { if true { if let Some(v47) = Some((false, P { a: D(0), b: 0, c: D(10) })) { if let Some(v48) = None::<usize> { let _ = (7u8, 0u8);
    show!(0u8); } }
    let _ = D(4); } } } else { if false { for v49 in 0..2u8 { let v51 = |v50: u8| { Vec::<usize>::new() }; let _ = v51(3u8); let _ = v51(3); } } else { let v53 = |v52: u8| { D(8) }; let _ = v53(7u8); let _ = v53(0); } }
    let mut v54: i32 = 6; } P { a: D(6), b: 6, c: D(16) } } else { let _ = E::C; for v55 in 0..4u8 { let mut v56: Vec<(&'static str, i32)> = Vec::<(&'static str, i32)>::new();
    if let Some(v57) = Some("x") { if let Some(v58) = None::<u8> { show!(7u8);
    v56 = v56; }
    let mut v59: Vec<(u8, u8)> = Vec::<(u8, u8)>::new(); } } P { a: D(4), b: 4, c: D(14) } });
    D(6)
}
fn f4(a0: Vec<usize>, a1: Vec<u8>) -> P {
    for v61 in 0..3u8 { if true { break }     let v63 = |v62: u8| { let mut v64: D = D(v62); if !(pick(false, true, true)) { let v66 = |v65: u8| { v61 }; let _ = v66(0u8); let _ = v66(2); } P { a: D(8), b: 8, c: D(18) } }; let _ = v63(5u8); let _ = v63(1); }
    P { a: D(3), b: 3, c: D(13) }
}
fn f5(a0: D, a1: P, a2: u8) -> Option<u8> {
    for v76 in 0..4u8 { show!(v76);
if ({ false }) { continue }     let mut v77: P = pick(app(|_| true, 3u8), P { a: D(8), b: 8, c: D(18) }, P { a: D(3), b: 3, c: D(13) }); }
    Some(3u8)
}
fn main() {
    show!("f0"); let _ = f0((true || true), 2u8, true);
    show!("f0"); let _ = f0(((5u8) == (7u8)), 2u8, false);
    show!("f0"); let _ = f0(false, ({ 6u8 }), true);
    show!("f0"); let _ = f0(once(|| true), risk(4u8), true);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let mut v67: Vec<usize> = Vec::new(); v67.push(4usize); v67 }), ({ let mut v68: Vec<u8> = Vec::new(); v68.push(3u8); v68 }));
    show!("f4"); let _ = f4(({ let mut v69: Vec<usize> = Vec::new(); v69.push(6usize); v69 }), ({ let mut v70: Vec<u8> = Vec::new(); v70.push(5u8); v70 }));
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v71) => Vec::<usize>::new(), E::B(v72, v73) if v73 => Vec::<usize>::new(), _ => Vec::<usize>::new() }), Vec::<u8>::new());
    show!("f4"); let _ = f4(({ let mut v74: Vec<usize> = Vec::new(); v74.push(8usize); v74 }), ({ let v75: bool = true; Vec::<u8>::new() }));
    show!("f5"); let _ = f5(D(1u8), P { c: D(0), b: 8u8, a: D(2) }, 1u8);
    show!("f5"); let _ = f5(D(1u8), P { c: D(6), b: 3u8, a: D(7) }, 7u8);
    show!("f5"); let _ = f5(D(7u8), P { c: D(6), b: 0u8, a: D(1) }, 7u8);
    show!("f5"); let _ = f5(({ let _ = D(7); D(4) }), P { a: D(7), b: 7, c: D(17) }, 2u8);
}

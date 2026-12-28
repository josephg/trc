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
fn f0() -> Vec<u8> {
    ({ let mut v1: Vec<u8> = Vec::new(); v1.push(pick(true, 2u8, 0u8)); v1 })
}
fn f1() -> u8 {
    let _ = ({ (if !true { let mut v7: Vec<Option<D>> = (if (match E::C { E::A(v2) => true, E::B(v3, v4) if v4 => false, _ => true }) { for v5 in 0..2u8 { let v6: E = E::A(D(3));
    show!(""); } Vec::<Option<D>>::new() } else { Vec::<Option<D>>::new() }); let v8: Option<bool> = Some(true); D(4) } else { D(0) }) });
    8u8
}
fn f2(a0: D, a1: usize, a2: Vec<D>) -> u8 {
    let mut v10: ((D, E), &'static str) = ((D(2), E::A(D(3))), (match Some((P { a: D(2), b: 2, c: D(12) }, D(8))) { Some(v9) => "yy", None => "x" }));
    (match Some(D(1)) { Some(v11) => ({ 3u8 }), None => 6u8 })
}
fn f3() -> u8 {
    5u8
}
fn f4(a0: usize, a1: Vec<D>, a2: D) -> i32 {
    if false { return 4; }
    show!(p("x"));
    let _ = a2;
    let v17: P = P { c: mk((match None::<D> { Some(v13) => 7u8, None => 8u8 })), b: p(size(D(4))), a: (match E::C { E::A(v14) => once(|| D(7)), E::B(v15, v16) if v16 => mk(0u8), _ => mk(6u8) }) };
    let _ = pick((false || false), v17.a, once(|| mk(1u8)));
    let mut v22: Vec<bool> = ({ let mut v18: Vec<bool> = Vec::new(); v18.push(((match E::B(4, false) { E::A(v19) => 5usize, E::B(v20, v21) if v21 => a0, _ => a0 }) < (pick(false, 3usize, a0)))); v18 });
    let v36: E = (match E::B((if true { v22 = ({ let mut v23: Vec<bool> = Vec::new(); v23.push(((0u8) == (4u8))); v23 }); let v25 = |v24: u8| { let mut v26: &'static str = p("x"); ({ let mut v27: Vec<&'static str> = Vec::new(); v27.push(v26); v27 }) }; let _ = v25(7u8); let _ = v25(8); 5u8 } else { if (match E::A(D(3)) { E::A(v28) => false, E::B(v29, v30) if v30 => true, _ => true }) { return (match None::<Vec<u8>> { Some(v31) => 7, None => 5 }); } let mut v32: Vec<(E, bool)> = Vec::<(E, bool)>::new(); 0u8 }), true) { E::A(v33) => E::A(D(0)), E::B(v34, v35) if v35 => E::C, _ => E::C });
    0
}
fn f5(a0: P, a1: D) -> P {
    let v45: u8 = (if (match E::B(3u8, true) { E::A(v41) => true, E::B(v42, v43) if v43 => (true && true), _ => true }) { ((pick(true, 5u8, 6u8)) * 3u8 % 20) } else { let _ = ({ let mut v44: Vec<bool> = Vec::new(); v44.push(!(6 < 8)); v44 }); (Some(D(3))).more() });
    let _ = ({ if pick((match E::B(1, false) { E::A(v46) => false, E::B(v47, v48) if v48 => false, _ => true }), ((4u8) == (0u8)), !false) { let v49: (u8, usize) = (f2(mk(v45), ("yy").len(), Vec::<D>::new()), ((6usize + 2usize) % 60));
    let mut v50: E = E::A(a1); } let mut v52: (bool, Vec<E>) = (if (true && false) { let v51: bool = ((((3usize) as i32) == ({ 5 })) || (!false)); (v51, Vec::<E>::new()) } else { show!(6usize); (true, Vec::<E>::new()) }); ({ let mut v53: Vec<u8> = Vec::new(); v53.push(a0.b); v53 }) });
    let v75: Option<usize> = (if ({ show!(7u8); false }) { let mut v72: &'static str = (match E::B(v45, true) { E::A(v54) => (match E::A(D(0)) { E::A(v57) => "", E::B(v58, v59) if v59 => "yy", _ => "yy" }), E::B(v55, v56) if v56 => (match E::B(4u8, false) { E::A(v60) => (if v56 { let v68: Option<D> = pick((((2usize) * 4usize % 20) < (match E::A(D(3)) { E::A(v63) => 2usize, E::B(v64, v65) if v65 => 5usize, _ => 2usize })), (if v56 { app(|_| Some(D(2)), 6u8) } else { let _ = P { c: v60, b: (match Some("") { Some(v66) => 5u8, None => f1() }), a: pick(true, D(4), D(8)) }; let mut v67: usize = ((6usize + ((7usize + ((2usize + 6usize) % 60)) % 60)) % 60); Some(D(6)) }), pick(!true, Some(D(3)), app(|_| Some(D(4)), 2u8))); "x" } else { "x" }), E::B(v61, v62) if v62 => p("x"), _ => p("") }), _ => pick((match E::B(1, false) { E::A(v69) => true, E::B(v70, v71) if v71 => v71, _ => false }), pick(true, "", ""), p("")) }); let mut v73: i32 = app(|_| ((pick(false, 2, 5) + (6 * 4 % 20)) % 60), 2u8); Some(once(|| 7usize)) } else { let mut v74: E = E::A(once(|| mk(4u8))); ({ v74 = app(|_| E::B(0u8, false), 7u8); Some(0usize) }) });
    let mut v76: &'static str = app(|_| p(""), 0u8);
    if !true { return P { a: D(2), b: 2, c: D(12) }; }
    let v78 = |v77: u8| { v77 }; let _ = v78(7u8); let _ = v78(3);
    let v90: u8 = (match (match Some("") { Some(v79) => (match Some(true) { Some(v80) => Some(None::<D>), None => None::<Option<D>> }), None => None::<Option<D>> }) { Some(v81) => ({ v45 }), None => (if (if false { if true { return (match None::<Vec<&'static str>> { Some(v82) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(2), b: 2, c: D(12) } }); } v76 = (match E::A(D(6)) { E::A(v83) => v76, E::B(v84, v85) if v85 => app(|_| v76, 7u8), _ => v76 }); true } else { let _ = ({ let v86: usize = 6usize; None::<i32> }); true }) { let mut v87: &'static str = "x"; v45 } else { if true { return P { a: D(0), b: 0, c: D(10) }; } for v88 in 0..3u8 { show!(v45);
if true { continue }     let v89: i32 = 7; } v45 }) });
    P { a: D(4), b: 4, c: D(14) }
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(mk(3u8), app(|_| 3usize, 2u8), Vec::<D>::new());
    show!("f2"); let _ = f2(D(7u8), 8usize, Vec::<D>::new());
    show!("f2"); let _ = f2((if false { let _ = Some(D(2)); D(0) } else { let mut v12: Vec<usize> = Vec::<usize>::new(); D(0) }), 1usize, Vec::<D>::new());
    show!("f2"); let _ = f2(D(1u8), ("yy").len(), Vec::<D>::new());
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(2usize, Vec::<D>::new(), D(5));
    show!("f4"); let _ = f4((if true { 3usize } else { 2usize }), Vec::<D>::new(), D(7));
    show!("f4"); let _ = f4(0usize, ({ let mut v37: Vec<D> = Vec::new(); v37.push(D(6)); v37 }), D(6));
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v38) => 4usize, E::B(v39, v40) if v40 => 5usize, _ => 5usize }), Vec::<D>::new(), D(6));
    show!("f5"); let _ = f5(P { a: D(8), b: 8, c: D(18) }, (if true { let mut v91: (Vec<u8>, i32) = (Vec::<u8>::new(), 7); D(5) } else { let mut v92: D = D(0); let _ = Vec::<P>::new(); D(8) }));
    show!("f5"); let _ = f5(P { c: D(7), b: 8u8, a: D(7) }, D(7));
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v93) => P { a: D(7), b: 7, c: D(17) }, E::B(v94, v95) if v95 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(3), b: 3, c: D(13) } }), D(5));
    show!("f5"); let _ = f5(P { c: D(3), b: 7u8, a: D(7) }, D(8));
}

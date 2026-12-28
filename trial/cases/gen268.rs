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
fn f0(a0: D, a1: Option<i32>, a2: usize) -> D {
    a0
}
fn f1() -> Option<usize> {
    Some(3usize)
}
fn f2(a0: P) -> Option<&'static str> {
    if (7 < 5) { return (match E::A(D(0)) { E::A(v6) => None::<&'static str>, E::B(v7, v8) if v8 => None::<&'static str>, _ => None::<&'static str> }); }
    let mut v31: bool = ((((3 + 1) % 60) as u8) == (if (match E::A(D(3)) { E::A(v9) => false, E::B(v10, v11) if v11 => false, _ => false }) { ({ let v13 = |v12: u8| { if ((5 as usize) < ((7u8) as usize)) { for v14 in 0..2u8 { let _ = D((match E::B(4, false) { E::A(v15) => 0u8, E::B(v16, v17) if v17 => v16, _ => 4u8 }));
    let _ = (v14, (match Some(true) { Some(v18) => app(|_| P { a: D(4), b: 4, c: D(14) }, 1u8), None => P { a: D(6), b: 6, c: D(16) } })); }
    let v19: (u8, u8) = (v12, v12); } let v30: (D, i32) = (if ({ let mut v21: P = P { c: (if (6 < 4) { f0(D(0), Some(2), 8usize) } else { show!(((4usize) == ((5usize) * 5usize % 20))); D(7u8) }), b: v12, a: (match app(|_| Some(E::A(D(0))), 0u8) { Some(v20) => ({ D(0) }), None => D(v12) }) }; show!(({ let _ = D(v12); ({ (false || true) }) })); true }) { let _ = (match pick(true, E::A(D(7)), E::B(v12, false)) { E::A(v22) => Some(P { a: D(6), b: 6, c: D(16) }), E::B(v23, v24) if v24 => Some(pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(1), b: 1, c: D(11) })), _ => Some(P { a: D(1), b: 1, c: D(11) }) }); (D(0), 2) } else { let v28: E = E::B(v12, (match E::B(1, false) { E::A(v25) => false, E::B(v26, v27) if v27 => false, _ => false })); ({ let _ = app(|_| ({ let mut v29: Vec<D> = Vec::new(); v29.push(D(8)); v29 }), 0u8); (D(7), 4) }) }); (2 < 4) }; let _ = v13(1u8); let _ = v13(7); 3u8 }) } else { ({ 7u8 }) }));
    let v32: P = a0;
    v31 = ({ show!(({ v31 = v31; p("yy") })); if v31 { return Some("yy"); } v31 });
    let _ = (v31, (if once(|| v31) { if v31 { let v38: Option<u8> = (match (Some(E::A(D(0))))? { E::A(v33) => Some(app(|_| 1u8, 8u8)), E::B(v34, v35) if v35 => (once(|| None::<u8>)).map(|v36| v34), _ => (match Some(D(7)) { Some(v37) => Some(6u8), None => Some(1u8) }) });
    if (v31 || v31) { v31 = v31;
    let mut v39: ((usize, P), &'static str) = ((("").len(), v32), ({ "x" })); } } (match E::C { E::A(v40) => P { a: D(1), b: 1, c: D(11) }, E::B(v41, v42) if v42 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(8), b: 8, c: D(18) } }) } else { if let Some(v47) = (if v31 { (None::<u8>).map(|v43| 7u8) } else { for v44 in 0..2u8 { let mut v45: Vec<u8> = Vec::<u8>::new();
if true { continue }     let v46: (usize, D) = (6usize, D(1)); } if false { return Some("yy"); } Some(2u8) }) { let _ = Some(0u8);
    let mut v48: bool = false; } P { a: D(1), b: 1, c: D(11) } }));
    Some("yy")
}
fn f3() -> i32 {
    let _ = (if pick(((5u8) == (7u8)), true, false) { let mut v49: &'static str = "x"; E::B(1, false) } else { let v50: D = D(7); E::C });
    6
}
fn f4() -> &'static str {
    let _ = mk(once(|| size(D(4))));
    show!(((if (3 == 7) { if pick(true, false, true) { let v51: &'static str = p("");
    let _ = ((if ({ if ((5usize) < ((4u8) as usize)) { let mut v67: Option<&'static str> = ({ let mut v66: E = (match ({ let v54: Option<Option<i32>> = (Some(((6u8 + 1u8) % 60))).map(|v52| (pick(false, Some(4u8), Some(4u8))).map(|v53| ((6usize) as i32))); E::A(D(4)) }) { E::A(v55) => E::B(p(7u8), true), E::B(v56, v57) if v57 => E::A(D(2u8)), _ => ({ let mut v65: bool = (if !(if false { let v58: &'static str = p(""); let mut v59: (usize, usize) = (if !(pick(true, true, false)) { let _ = D(3); (3usize, 1usize) } else { show!(5); (2usize, 2usize) }); true } else { true }) { let mut v60: &'static str = "yy"; if false { let mut v61: bool = false;
    let _ = P { a: D(4), b: 4, c: D(14) }; } else { v60 = v60; } true } else { for v62 in 0..2u8 { let v63: Vec<P> = Vec::<P>::new();
if false { continue } } let mut v64: Option<u8> = Some(7u8); false }); E::C }) }); Some("") });
    let _ = Some(E::B(7, true)); } true }) { E::A(D(3)) } else { for v68 in 0..2u8 { let _ = D(4);
    let _ = ("x", D(5)); } let mut v69: E = E::A(D(3)); E::C }), P { a: D(2), b: 2, c: D(12) }); } else { let v70: Vec<u8> = Vec::<u8>::new(); } let v71: Vec<Option<u8>> = Vec::<Option<u8>>::new(); 8usize } else { 5usize }) * 5usize % 20));
    "x"
}
fn f5(a0: u8, a1: D, a2: P) -> Option<u8> {
    (Some(3u8)).map(|v72| 2u8)
}
fn main() {
    show!("f0"); let _ = f0(D(4u8), (match None::<bool> { Some(v1) => None::<i32>, None => Some(4) }), 3usize);
    show!("f0"); let _ = f0(mk(5u8), (None::<u8>).map(|v2| 6), 3usize);
    show!("f0"); let _ = f0(D(5u8), (Some(1u8)).map(|v3| 2), 0usize);
    show!("f0"); let _ = f0((if true { let v4: &'static str = ""; let mut v5: u8 = 8u8; D(6) } else { D(5) }), None::<i32>, 5usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(P { c: D(6), b: 8u8, a: D(1) });
    show!("f2"); let _ = f2(P { c: D(5), b: 4u8, a: D(3) });
    show!("f2"); let _ = f2(pick(true, P { a: D(5), b: 5, c: D(15) }, P { a: D(4), b: 4, c: D(14) }));
    show!("f2"); let _ = f2(P { c: D(4), b: 8u8, a: D(4) });
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(((8u8) * 2u8 % 20), app(|_| D(5), 3u8), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5((match Some(0u8) { Some(v73) => 6u8, None => 8u8 }), D(8), P { a: D(3), b: 3, c: D(13) });
    show!("f5"); let _ = f5((match None::<Vec<D>> { Some(v74) => 8u8, None => 3u8 }), D(7), P { a: D(7), b: 7, c: D(17) });
    show!("f5"); let _ = f5(app(|_| 4u8, 4u8), D(5u8), P { a: D(1), b: 1, c: D(11) });
}

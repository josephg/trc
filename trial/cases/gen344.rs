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
fn f0() -> D {
    (match (match E::C { E::A(v1) => None::<u8>, E::B(v2, v3) if v3 => Some(7u8), _ => None::<u8> }) { Some(v4) => D(1), None => D(3) })
}
fn f1(a0: Vec<D>, a1: u8) -> usize {
    let v16: D = (match (match once(|| E::B(4, false)) { E::A(v5) => (match None::<Vec<&'static str>> { Some(v8) => Some(("x", 4u8)), None => Some(("yy", 6u8)) }), E::B(v6, v7) if v7 => app(|_| None::<(&'static str, u8)>, 3u8), _ => (match Some(5usize) { Some(v9) => Some(("yy", 8u8)), None => Some(("yy", 6u8)) }) }) { Some(v10) => pick((a1 < a1), D(7u8), D(4u8)), None => pick(once(|| false), (if true { D(6) } else { if let Some(v12) = ({ let v11: Option<Option<u8>> = None::<Option<u8>>; None::<(u8, P)> }) { let mut v13: &'static str = "x";
    v13 = "x"; } if let Some(v14) = None::<u8> { let mut v15: &'static str = "";
    let _ = D(2); } D(2) }), D(1)) });
    6usize
}
fn f2(a0: Option<i32>, a1: D, a2: Option<P>) -> usize {
    let _ = app(|_| ({ let mut v20: Vec<usize> = Vec::new(); v20.push((match E::C { E::A(v21) => 7usize, E::B(v22, v23) if v23 => 0usize, _ => 8usize })); v20 }), 0u8);
    for v24 in 0..4u8 { let v26 = |v25: u8| { let _ = pick((if pick(false, false, true) { let v28 = |v27: u8| { let _ = Vec::<u8>::new(); let v29: Vec<usize> = Vec::<usize>::new(); E::A(D(3)) }; let _ = v28(2u8); let _ = v28(6); false } else { let v30: &'static str = "x"; false }), Some(E::A(D(6))), None::<E>); 5usize }; let _ = v26(4u8); let _ = v26(1); }
    4usize
}
fn f3(a0: usize) -> bool {
    true
}
fn f4(a0: &'static str, a1: E) -> &'static str {
    let mut v38: D = D((((2 + 0) % 60) as u8));
    let v40 = |v39: u8| { (match E::A(D(4)) { E::A(v41) => D(v39), E::B(v42, v43) if v43 => pick(true, D(6), D(6)), _ => D(1) }) }; let _ = v40(6u8); let _ = v40(6);
    "yy"
}
fn f5(a0: Vec<&'static str>, a1: Option<D>) -> bool {
    if ((once(|| false)) && ((4usize) < (6usize))) { show!(5u8); } else { if false { let _ = (E::B(4, false), P { a: D(7), b: 7, c: D(17) });
    let v58: (usize, &'static str) = (8usize, ""); } }
    false
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(app(|_| Vec::<D>::new(), 1u8), (3 as u8));
    show!("f1"); let _ = f1((if true { let _ = (E::C, 4); let v18 = |v17: u8| { let _ = Vec::<&'static str>::new(); D(5) }; let _ = v18(7u8); let _ = v18(4); Vec::<D>::new() } else { show!("yy"); Vec::<D>::new() }), 5u8);
    show!("f1"); let _ = f1(app(|_| Vec::<D>::new(), 8u8), pick(false, 6u8, 2u8));
    show!("f1"); let _ = f1(({ let mut v19: Vec<D> = Vec::new(); v19.push(D(5)); v19 }), ((7usize) as u8));
    show!("f2"); let _ = f2((Some(4u8)).map(|v31| 2), D(3), Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f2"); let _ = f2(({ Some(5) }), (match E::A(D(6)) { E::A(v32) => D(1), E::B(v33, v34) if v34 => D(3), _ => D(3) }), Some(P { a: D(4), b: 4, c: D(14) }));
    show!("f2"); let _ = f2(({ let mut v35: (E, Option<i32>) = (E::B(7, true), Some(6)); let _ = None::<P>; Some(4) }), D(0), Some(P { a: D(8), b: 8, c: D(18) }));
    show!("f2"); let _ = f2(pick(true, Some(6), None::<i32>), D(0), Some(P { a: D(3), b: 3, c: D(13) }));
    show!("f3"); let _ = f3(pick(true, 1usize, 8usize));
    show!("f3"); let _ = f3(({ 4usize }));
    show!("f3"); let _ = f3((if false { if true { let mut v36: (Option<D>, (D, E)) = (None::<D>, (D(0), E::B(1, false)));
    show!(4u8); } let _ = (D(8), true); 8usize } else { show!(false); let v37: &'static str = ""; 6usize }));
    show!("f3"); let _ = f3(((2usize) * 7usize % 20));
    show!("f4"); let _ = f4(once(|| "x"), (if true { let mut v44: (usize, usize) = (5usize, 3usize); let _ = Vec::<bool>::new(); E::B(7, true) } else { if false { let v46 = |v45: u8| { D(6) }; let _ = v46(4u8); let _ = v46(4);
    show!(false); } else { let v48 = |v47: u8| { let _ = D(1); v47 }; let _ = v48(7u8); let _ = v48(8); } let v50 = |v49: u8| { let v51: Option<D> = Some(D(8)); for v52 in 0..4u8 { let mut v53: D = D(8); } 6usize }; let _ = v50(2u8); let _ = v50(1); E::C }));
    show!("f4"); let _ = f4("", (if true { let mut v54: bool = true; E::A(D(3)) } else { if false { if false { let mut v55: (u8, usize) = (5u8, 8usize); } } if true { if true { show!(7usize);
    let v57 = |v56: u8| { E::B(7, true) }; let _ = v57(5u8); let _ = v57(3); } else {  } } E::C }));
    show!("f4"); let _ = f4("yy", E::A(D(8)));
    show!("f4"); let _ = f4(p("x"), E::B(7u8, true));
    show!("f5"); let _ = f5((if false { Vec::<&'static str>::new() } else { let mut v59: Option<bool> = None::<bool>; Vec::<&'static str>::new() }), Some(D(7)));
    show!("f5"); let _ = f5(({ let mut v60: Vec<&'static str> = Vec::new(); v60.push(""); v60 }), (if true { if true { let mut v61: Option<(D, bool)> = None::<(D, bool)>;
    if false { let v62: Vec<E> = Vec::<E>::new();
    let v64 = |v63: u8| { let _ = E::C; let _ = Vec::<u8>::new(); Some("x") }; let _ = v64(7u8); let _ = v64(0); } } else { let v66 = |v65: u8| { let mut v67: Option<bool> = Some(false); let v68: D = D(5); Vec::<u8>::new() }; let _ = v66(3u8); let _ = v66(1); } None::<D> } else { Some(D(1)) }));
    show!("f5"); let _ = f5((match Some(E::C) { Some(v69) => Vec::<&'static str>::new(), None => Vec::<&'static str>::new() }), Some(D(2)));
    show!("f5"); let _ = f5(({ let mut v70: Vec<&'static str> = Vec::new(); v70.push("yy"); v70 }), (match None::<E> { Some(v71) => Some(D(0)), None => Some(D(8)) }));
}

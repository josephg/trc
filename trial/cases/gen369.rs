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
fn f0(a0: D, a1: u8) -> i32 {
    let mut v1: u8 = a1;
    v1 = risk(v1);
    if (match pick(false, None::<bool>, None::<bool>) { Some(v2) => ((3u8) < (4u8)), None => ({ if ((if false { true } else { let _ = a0; let _ = (if true { let mut v3: Vec<Vec<D>> = Vec::<Vec<D>>::new(); if true { return 0; } Some(P { a: D(4), b: 4, c: D(14) }) } else { Some(P { a: D(7), b: 7, c: D(17) }) }); true }) || true) { let v4: u8 = 4u8;
    let v6 = |v5: u8| { let mut v7: &'static str = ""; let mut v8: Vec<(E, usize)> = Vec::<(E, usize)>::new(); D(5) }; let _ = v6(2u8); let _ = v6(6); } else { v1 = 4u8; } let v10 = |v9: u8| { let mut v11: (i32, i32) = (1, 8); let _ = D(7); D(4) }; let _ = v10(6u8); let _ = v10(8); true }) }) { let _ = E::A(D(3));
    let mut v12: D = D(1); }
    5
}
fn f1() -> i32 {
    ({ if let Some(v22) = Some(Some(1u8)) { show!(6u8);
    let mut v23: &'static str = "x"; } 7 })
}
fn f2(a0: u8, a1: P, a2: (D, D)) -> (usize, u8) {
    if (match Some(Some(0)) { Some(v24) => ((1usize) < (3usize)), None => !true }) { if (if false { if ((app(|_| 0usize, 4u8)) < (6 as usize)) { let v25: u8 = a0;
    if false { if let Some(v26) = Some(7u8) { if let Some(v27) = Some(4u8) { let v29 = |v28: u8| { for v30 in 0..4u8 { let v31: bool = true; } let _ = Vec::<u8>::new(); 2u8 }; let _ = v29(8u8); let _ = v29(2);
    show!(""); } }
    for v32 in 0..3u8 { if true { continue }     let mut v33: Vec<D> = Vec::<D>::new(); } } else { let mut v34: (u8, D) = (0u8, D(7)); } } else { let _ = E::C; } let mut v35: D = D(8); true } else { false }) { return (5usize, 7u8); } } else { let v36: bool = true; }
    (4usize, 8u8)
}
fn f3(a0: Vec<bool>, a1: Option<D>) -> D {
    show!(a0.len());
    show!((if ((if false { let mut v48: bool = (match (if (true && false) { E::A(D(1)) } else { E::A(D(2)) }) { E::A(v45) => !true, E::B(v46, v47) if v47 => v47, _ => true }); let mut v49: D = D(6); 5u8 } else { 0u8 }) < (7u8)) { for v50 in 0..2u8 { let mut v51: u8 = v50;
    if true { show!(5usize);
    if false { if let Some(v52) = None::<Vec<D>> { show!(5);
    let v54 = |v53: u8| { show!(""); 8 }; let _ = v54(1u8); let _ = v54(8); }
    let _ = Vec::<u8>::new(); } else { if let Some(v55) = Some((3usize, P { a: D(2), b: 2, c: D(12) })) { let _ = P { a: D(7), b: 7, c: D(17) }; } } } else { show!(3); } } true } else { false }));
    D(8)
}
fn f4() -> u8 {
    let mut v64: bool = ({ (({ 6 }) == (match E::A(D(0)) { E::A(v61) => 0, E::B(v62, v63) if v63 => 4, _ => 4 })) });
    let v71: (E, P) = (app(|_| (match E::B(1, false) { E::A(v65) => E::A(D(3)), E::B(v66, v67) if v67 => E::B(4, false), _ => E::C }), 8u8), (match E::B(6u8, false) { E::A(v68) => P { a: D(2), b: 2, c: D(12) }, E::B(v69, v70) if v70 => pick(true, P { a: D(5), b: 5, c: D(15) }, P { a: D(5), b: 5, c: D(15) }), _ => P { c: D(7), b: 2u8, a: D(7) } }));
    v64 = v64;
    if let Some(v78) = (if v64 { if let Some(v72) = Some(E::A(D(2))) { let _ = pick(((match Some(D(5)) { Some(v73) => 5, None => 6 }) == (match E::A(D(0)) { E::A(v74) => 6, E::B(v75, v76) if v76 => 0, _ => 8 })), P { a: D(4), b: 4, c: D(14) }, P { a: D(7), b: 7, c: D(17) });
    v64 = v64; } let v77: (D, bool) = (D(6), false); Some(Some("yy")) } else { Some(Some("yy")) }) { let mut v79: u8 = 3u8; }
    0u8
}
fn f5(a0: Option<&'static str>) -> D {
    for v80 in 0..4u8 { if false { break }     let _ = (P { a: D(7), b: 7, c: D(17) }, 5u8); }
    D(4)
}
fn main() {
    show!("f0"); let _ = f0(pick(true, D(4), D(3)), 6u8);
    show!("f0"); let _ = f0(mk(3u8), (if true { let _ = (1u8, E::C); 8u8 } else { for v13 in 0..2u8 { let v15 = |v14: u8| { let mut v16: (i32, Vec<usize>) = (3, Vec::<usize>::new()); let v17: (&'static str, D) = ("x", D(8)); 8usize }; let _ = v15(8u8); let _ = v15(5);
if true { break } } 0u8 }));
    show!("f0"); let _ = f0(({ if true { show!(1usize);
    let _ = Some(E::C); } else { let v18: u8 = 0u8; } D(5) }), 2u8);
    show!("f0"); let _ = f0(D(6u8), (match E::C { E::A(v19) => 8u8, E::B(v20, v21) if v21 => 3u8, _ => 3u8 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(risk(5u8), ({ let v37: (bool, u8) = (false, 7u8); P { a: D(2), b: 2, c: D(12) } }), (D(0), D(3)));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v38) => 8u8, E::B(v39, v40) if v40 => v39, _ => 4u8 }), P { a: D(4), b: 4, c: D(14) }, (D(3), D(2)));
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v41) => 6u8, E::B(v42, v43) if v43 => 1u8, _ => 3u8 }), P { a: D(3), b: 3, c: D(13) }, (D(3), D(0)));
    show!("f2"); let _ = f2((match Some(E::A(D(3))) { Some(v44) => 4u8, None => 0u8 }), P { a: D(1), b: 1, c: D(11) }, (D(0), D(3)));
    show!("f3"); let _ = f3(({ let mut v56: Vec<bool> = Vec::new(); v56.push(true); v56 }), (match Some(None::<D>) { Some(v57) => None::<D>, None => Some(D(1)) }));
    show!("f3"); let _ = f3((match Some(2usize) { Some(v58) => Vec::<bool>::new(), None => Vec::<bool>::new() }), None::<D>);
    show!("f3"); let _ = f3(({ let mut v59: Vec<bool> = Vec::new(); v59.push(false); v59 }), Some(D(3)));
    show!("f3"); let _ = f3((match None::<D> { Some(v60) => Vec::<bool>::new(), None => Vec::<bool>::new() }), Some(D(2)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if false { if false { let _ = (D(0), 7); } else { show!(1); } let _ = (P { a: D(7), b: 7, c: D(17) }, P { a: D(1), b: 1, c: D(11) }); None::<&'static str> } else { Some("yy") }));
    show!("f5"); let _ = f5(({ Some("") }));
    show!("f5"); let _ = f5(({ let mut v81: D = D(8); Some("yy") }));
    show!("f5"); let _ = f5(Some("yy"));
}

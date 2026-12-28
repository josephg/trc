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
fn f0(a0: E) -> i32 {
    let mut v4: bool = ((pick((match a0 { E::A(v1) => true, E::B(v2, v3) if v3 => v3, _ => true }), !true, true)) || false);
    8
}
fn f1(a0: Vec<&'static str>, a1: (P, &'static str)) -> bool {
    (((8u8) < (3u8)) || true)
}
fn f2(a0: i32, a1: u8) -> Vec<D> {
    let mut v28: D = (match E::A(D(0)) { E::A(v9) => v9, E::B(v10, v11) if v11 => (match E::B(a1, v11) { E::A(v12) => v12, E::B(v13, v14) if v14 => (match E::A(D(0)) { E::A(v15) => v15, E::B(v16, v17) if v17 => D(8), _ => D(2) }), _ => (if v11 { D(4) } else { D(8) }) }), _ => ({ if f1((match None::<&'static str> { Some(v18) => Vec::<&'static str>::new(), None => Vec::<&'static str>::new() }), (P { a: D(5), b: 5, c: D(15) }, "x")) { let mut v19: Option<D> = app(|_| once(|| Some(D(3))), 6u8);
    v19 = Some(D(0)); } else { if let Some(v21) = (Some(1u8)).map(|v20| 1) { for v22 in 0..3u8 { if let Some(v23) = None::<bool> { let v24: D = D(2); }
if true { break }     let v25: D = D(3); }
    if true { show!(v21);
    for v26 in 0..4u8 { if true { break } } } else { let v27: P = P { a: D(8), b: 8, c: D(18) }; } } } let _ = D(8); D(4) }) });
    Vec::<D>::new()
}
fn f3() -> D {
    D(((2u8) * 3u8 % 20))
}
fn f4(a0: (u8, u8), a1: Vec<P>) -> i32 {
    ((match Some(P { a: D(8), b: 8, c: D(18) }) { Some(v32) => 7, None => 0 }) * 5 % 20)
}
fn f5(a0: bool) -> bool {
    let mut v67: bool = (if a0 { let mut v65: i32 = ({ let v64: P = P { c: (if a0 { mk(2u8) } else { let _ = Some(app(|_| P { c: D(4), b: 5u8, a: D(0) }, 8u8)); (match E::C { E::A(v33) => v33, E::B(v34, v35) if v35 => D(7), _ => D(4) }) }), b: (match (if a0 { let _ = (pick(a0, mk(1u8), mk(3u8)), size((P { a: D(8), b: 8, c: D(18) }).c)); E::B(4, false) } else { for v36 in 0..4u8 { for v37 in 0..2u8 { let mut v40: ((D, u8), (D, D)) = once(|| (({ let mut v38: bool = a0; (D(8), 3u8) }), (match Some(8u8) { Some(v39) => (D(6), D(1)), None => (D(7), D(8)) })));
    show!(({ v36 })); }
    if let Some(v41) = Some(p("")) { show!((((match E::A(D(4)) { E::A(v42) => once(|| 4), E::B(v43, v44) if v44 => app(|_| 8, 3u8), _ => ((8 + 7) % 60) }) + (match ({ let _ = (match (match E::C { E::A(v45) => Some(false), E::B(v46, v47) if v47 => None::<bool>, _ => Some(true) }) { Some(v48) => Some(f3()), None => (match E::A(D(6)) { E::A(v49) => Some(D(4)), E::B(v50, v51) if v51 => Some(D(6)), _ => Some(D(5)) }) }); None::<(u8, u8)> }) { Some(v52) => 6, None => (if a0 { 4 } else { let mut v58: i32 = ((app(|_| (match Some(Vec::<usize>::new()) { Some(v53) => 3, None => 6 }), 6u8) + (match pick(true, E::A(D(3)), E::C) { E::A(v54) => ((8usize) as i32), E::B(v55, v56) if v56 => (match None::<P> { Some(v57) => 5, None => 5 }), _ => app(|_| 2, 5u8) })) % 60); let v59: i32 = v58; 0 }) })) % 60)); } } E::A(D(6)) }) { E::A(v60) => (if true { 3u8 } else { 2u8 }), E::B(v61, v62) if v62 => v61, _ => 3u8 }), a: ({ (match Some(D(4)) { Some(v63) => D(5), None => D(2) }) }) }; (((6usize) as u8) as i32) }); !a0 } else { f1(({ let mut v66: Vec<&'static str> = Vec::new(); v66.push("x"); v66 }), (P { a: D(7), b: 7, c: D(17) }, "yy")) });
    v67 = v67;
    let _ = (P { c: D(8u8), b: 4u8, a: pick(false, D(5), D(3)) }).c;
    show!(7usize);
    show!((match ({ let _ = (if ((once(|| 7u8)) < (pick(true, 4u8, 1u8))) { (match Some(Vec::<E>::new()) { Some(v68) => P { c: D(6), b: 7u8, a: D(2) }, None => P { c: D(2), b: 4u8, a: D(8) } }) } else { if v67 { for v69 in 0..2u8 { if ({ for v70 in 0..2u8 { if let Some(v71) = Some(Some(0u8)) { if v67 { if v67 { v67 = a0;
    v67 = (false || v67); } else { let v72: u8 = v69; }
    let _ = Some(4u8); }
    let v73: P = P { a: D(4), b: 4, c: D(14) }; }
    v67 = a0; } if let Some(v74) = None::<P> { let v75: usize = 8usize;
    if let Some(v76) = Some(Some(5)) { v67 = false;
    let mut v77: bool = v67; } } v67 }) { let _ = Some(""); } else { let _ = D(6); }
if a0 { continue }     v67 = false; } } P { a: D(3), b: 3, c: D(13) } }); let v78: E = E::A(D(0)); E::C }) { E::A(v79) => 8usize, E::B(v80, v81) if v81 => 5usize, _ => 2usize }));
    true
}
fn main() {
    show!("f0"); let _ = f0(({ if false { let _ = None::<u8>;
    let _ = D(8); } E::B(1, false) }));
    show!("f0"); let _ = f0(E::A(D(3)));
    show!("f0"); let _ = f0(pick(false, E::B(7, true), E::C));
    show!("f0"); let _ = f0(E::B(7u8, true));
    show!("f1"); let _ = f1(pick(true, Vec::<&'static str>::new(), Vec::<&'static str>::new()), (P { a: D(1), b: 1, c: D(11) }, ""));
    show!("f1"); let _ = f1(({ let mut v5: Vec<&'static str> = Vec::new(); v5.push("yy"); v5 }), (P { a: D(1), b: 1, c: D(11) }, ""));
    show!("f1"); let _ = f1(pick(true, Vec::<&'static str>::new(), Vec::<&'static str>::new()), (P { a: D(0), b: 0, c: D(10) }, "yy"));
    show!("f1"); let _ = f1((match E::A(D(6)) { E::A(v6) => Vec::<&'static str>::new(), E::B(v7, v8) if v8 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }), (P { a: D(1), b: 1, c: D(11) }, "x"));
    show!("f2"); let _ = f2(3, 0u8);
    show!("f2"); let _ = f2(((3 + 7) % 60), 2u8);
    show!("f2"); let _ = f2(8, (match E::A(D(6)) { E::A(v29) => 6u8, E::B(v30, v31) if v31 => v30, _ => 7u8 }));
    show!("f2"); let _ = f2(app(|_| 8, 7u8), once(|| 6u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((3u8, 1u8), (if false { Vec::<P>::new() } else { Vec::<P>::new() }));
    show!("f4"); let _ = f4(pick(false, (5u8, 3u8), (7u8, 4u8)), Vec::<P>::new());
    show!("f4"); let _ = f4((5u8, 7u8), Vec::<P>::new());
    show!("f4"); let _ = f4(pick(true, (2u8, 2u8), (3u8, 1u8)), Vec::<P>::new());
    show!("f5"); let _ = f5(true);
    show!("f5"); let _ = f5(((8u8) == (1u8)));
    show!("f5"); let _ = f5(((4usize) < (2usize)));
    show!("f5"); let _ = f5(({ let _ = Some(0); true }));
}

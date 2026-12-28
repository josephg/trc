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
fn f0(a0: P, a1: u8, a2: E) -> usize {
    (match Some((5u8, E::A(D(3)))) { Some(v1) => "x", None => "yy" }).len()
}
fn f1(a0: (D, E), a1: u8) -> u8 {
    a1
}
fn f2(a0: &'static str, a1: u8, a2: P) -> Option<i32> {
    if (match (if true { let v15: D = (if (match app(|_| E::B(4, false), 1u8) { E::A(v11) => true, E::B(v12, v13) if v13 => !false, _ => (2 < 6) }) { D(a2.b) } else { let _ = (a0, mk((match Some(E::C) { Some(v14) => 2u8, None => a1 }))); mk(a1) }); if let Some(v19) = Some((match E::B(7, true) { E::A(v16) => (false, 4), E::B(v17, v18) if v18 => (false, 5), _ => (false, 5) })) { if let Some(v20) = ({ Some(a1) }) { let v21: usize = p((Some(5usize))?);
    if let Some(v22) = Some(once(|| 2u8)) { let v24 = |v23: u8| { mk((2 as u8)) }; let _ = v24(4u8); let _ = v24(5);
    let v26 = |v25: u8| { let _ = once(|| E::A(D(3))); let mut v27: usize = v21; v27 }; let _ = v26(1u8); let _ = v26(7); } } } E::A(D(0)) } else { let _ = (match (None::<Option<(D, u8)>>)? { Some(v28) => ({ let mut v29: Vec<i32> = Vec::new(); v29.push(0); v29 }), None => (if true { Vec::<i32>::new() } else { let v30: D = ({ pick(true, D(5), D(7)) }); show!(true); Vec::<i32>::new() }) }); if true { let v32 = |v31: u8| { show!(6usize); let _ = (4, D(5)); 0usize }; let _ = v32(2u8); let _ = v32(7);
    let v33: (Option<u8>, (E, i32)) = (Some(2u8), (E::B(1, false), 8)); } else { show!(0u8); } E::A(D(0)) }) { E::A(v34) => true, E::B(v35, v36) if v36 => v36, _ => true }) { let v37: usize = 3usize;
    if let Some(v38) = None::<(P, P)> { let v39: (Vec<bool>, i32) = (Vec::<bool>::new(), 4); } }
    Some(2)
}
fn f3() -> E {
    if let Some(v41) = (if pick(false, false, false) { Some(false) } else { let mut v40: usize = 2usize; pick(false, Some(true), None::<bool>) }) { let mut v42: P = P { a: D(2), b: 2, c: D(12) };
    if let Some(v43) = None::<bool> { let _ = (P { a: D(6), b: 6, c: D(16) }, 0u8);
    v42 = P { a: D(7), b: 7, c: D(17) }; } }
    E::C
}
fn f4(a0: i32, a1: usize) -> bool {
    let mut v44: (E, i32) = (E::A(({ D(3) })), a0);
    false
}
fn f5(a0: &'static str, a1: &'static str) -> u8 {
    let v49 = |v48: u8| { show!(v48); for v50 in 0..4u8 { let mut v51: E = f3();
if (match E::B(4, false) { E::A(v52) => false, E::B(v53, v54) if v54 => true, _ => true }) { continue }     let _ = ("x", E::A(D(6))); } 4 }; let _ = v49(5u8); let _ = v49(8);
    2u8
}
fn main() {
    show!("f0"); let _ = f0(pick(false, P { a: D(4), b: 4, c: D(14) }, P { a: D(0), b: 0, c: D(10) }), 1u8, E::B(4, false));
    show!("f0"); let _ = f0((match E::A(D(0)) { E::A(v2) => P { a: D(4), b: 4, c: D(14) }, E::B(v3, v4) if v4 => P { a: D(1), b: 1, c: D(11) }, _ => P { a: D(2), b: 2, c: D(12) } }), 4u8, E::C);
    show!("f0"); let _ = f0((match E::A(D(3)) { E::A(v5) => P { a: D(0), b: 0, c: D(10) }, E::B(v6, v7) if v7 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(4), b: 4, c: D(14) } }), 4u8, E::C);
    show!("f0"); let _ = f0((match E::A(D(3)) { E::A(v8) => P { a: D(6), b: 6, c: D(16) }, E::B(v9, v10) if v10 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(4), b: 4, c: D(14) } }), 5u8, E::C);
    show!("f1"); let _ = f1(pick(false, (D(4), E::B(4, false)), (D(7), E::C)), 8u8);
    show!("f1"); let _ = f1((D(4), E::A(D(3))), 4u8);
    show!("f1"); let _ = f1((D(3), E::C), pick(false, 8u8, 4u8));
    show!("f1"); let _ = f1((D(2), E::B(7, true)), 3u8);
    show!("f2"); let _ = f2(p(""), f1((D(1), E::B(1, false)), 2u8), P { a: D(6), b: 6, c: D(16) });
    show!("f2"); let _ = f2(p("yy"), once(|| 5u8), P { a: D(8), b: 8, c: D(18) });
    show!("f2"); let _ = f2("x", (7 as u8), P { a: D(1), b: 1, c: D(11) });
    show!("f2"); let _ = f2(pick(true, "", "x"), 5u8, P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(false, 4, 3), 1usize);
    show!("f4"); let _ = f4(4, 2usize);
    show!("f4"); let _ = f4(((6u8) as i32), 6usize);
    show!("f4"); let _ = f4(((3u8) as i32), (match E::A(D(0)) { E::A(v45) => 0usize, E::B(v46, v47) if v47 => 3usize, _ => 3usize }));
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v55) => "", E::B(v56, v57) if v57 => "yy", _ => "x" }), "");
    show!("f5"); let _ = f5(p(""), p(""));
    show!("f5"); let _ = f5(pick(true, "yy", "yy"), "");
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v58) => "x", E::B(v59, v60) if v60 => "yy", _ => "yy" }), "");
}

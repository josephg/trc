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
fn f0(a0: (i32, i32), a1: u8, a2: D) -> bool {
    (match Some(a2) { Some(v1) => true, None => false })
}
fn f1(a0: P) -> &'static str {
    let mut v11: (Option<D>, E) = (match (Some(2u8)).map(|v9| false) { Some(v10) => (Some(D(8)), E::C), None => (None::<D>, E::C) });
    if (if true { false } else { let mut v17: u8 = pick(({ let _ = ((match Some((5u8, false)) { Some(v12) => pick(false, 5, 8), None => pick(true, 6, 4) }), mk((match E::A(D(6)) { E::A(v13) => 1u8, E::B(v14, v15) if v15 => v14, _ => 6u8 }))); v11 = v11; (match Some(3u8) { Some(v16) => false, None => true }) }), 6u8, risk(pick(true, 2u8, 8u8))); let _ = (if ((pick(false, true, true)) && (pick(true, true, true))) { v17 = (v17 + v17) % 50; (pick(true, "yy", "yy"), v17) } else { let mut v44: (u8, (D, i32)) = pick(f0((match None::<P> { Some(v18) => (8, 8), None => (0, 0) }), v17, ({ for v19 in 0..2u8 { if let Some(v42) = ({ let mut v28: usize = (match (match E::A(D(3)) { E::A(v21) => None::<P>, E::B(v22, v23) if v23 => None::<P>, _ => Some(P { a: D(3), b: 3, c: D(13) }) }) { Some(v24) => ((((6usize) * 1usize % 20) + ((4usize + 1usize) % 60)) % 60), None => (match E::C { E::A(v25) => "yy", E::B(v26, v27) if v27 => "x", _ => "" }).len() }); let v41: E = pick((match (match Some((D(4), 3u8)) { Some(v29) => Some(D(7)), None => Some(D(6)) }) { Some(v30) => (true && true), None => (if true { v28 = v28; true } else { let mut v40: Vec<bool> = ({ let mut v31: Vec<bool> = Vec::new(); v31.push(once(|| (if true { if ({ for v32 in 0..2u8 { let mut v34: P = once(|| (match pick(false, Some((true, 1usize)), Some((false, 5usize))) { Some(v33) => P { c: D(2), b: 6u8, a: D(6) }, None => P { c: D(0), b: 7u8, a: D(4) } }));
if (true && true) { continue }     if !((3u8) < v19) { let mut v38: (u8, E) = (match E::B(v32, true) { E::A(v35) => (1u8, E::B(4, false)), E::B(v36, v37) if v37 => (1u8, E::C), _ => (v19, E::A(D(6))) });
    show!((v28 as i32)); } else { show!(true); } } true }) { let v39: D = D(3); } true } else { false }))); v31 }); true }) }), E::C, E::A(D(3))); Some(4u8) }).map(|v20| "") { let _ = Vec::<u8>::new();
    let v43: u8 = v19; }
    show!(""); } D(5) })), (0u8, (D(1), 7)), (2u8, (D(7), 0))); ("", 2u8) }); true }) { return ""; }
    ""
}
fn f2() -> bool {
    show!(pick(({ ({ if (match app(|_| None::<Vec<u8>>, 2u8) { Some(v51) => false, None => false }) { let _ = Vec::<&'static str>::new();
    let v52: D = D(0); } false }) }), true, true));
    true
}
fn f3() -> (E, bool) {
    if (false || false) { return (E::A(D(0)), false); }
    let v53: (E, Option<D>) = (({ E::A(D(3)) }), (if ((2usize) == (1usize)) { if true { return (E::A(D(3)), true); } None::<D> } else { None::<D> }));
    (E::C, true)
}
fn f4(a0: &'static str, a1: (D, u8), a2: &'static str) -> usize {
    for v54 in 0..2u8 { let _ = (match Some(Vec::<usize>::new()) { Some(v55) => D(0), None => D(7) });
    let _ = D(6); }
    6usize
}
fn f5(a0: Option<D>) -> u8 {
    let mut v63: u8 = (match pick(((5usize) == (1usize)), (match E::C { E::A(v57) => E::A(D(0)), E::B(v58, v59) if v59 => E::B(1, false), _ => E::B(7, true) }), E::B(4, false)) { E::A(v60) => 2u8, E::B(v61, v62) if v62 => v61, _ => 0u8 });
    v63
}
fn main() {
    show!("f0"); let _ = f0((match E::B(4, false) { E::A(v2) => (8, 8), E::B(v3, v4) if v4 => (3, 4), _ => (0, 0) }), 8u8, D(4));
    show!("f0"); let _ = f0((match E::C { E::A(v5) => (2, 1), E::B(v6, v7) if v7 => (5, 6), _ => (3, 4) }), 2u8, D(2));
    show!("f0"); let _ = f0((match Some(Some(D(4))) { Some(v8) => (6, 8), None => (3, 6) }), 7u8, D(8));
    show!("f0"); let _ = f0((4, 8), 7u8, D(6));
    show!("f1"); let _ = f1(P { a: D(6), b: 6, c: D(16) });
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v45) => P { a: D(3), b: 3, c: D(13) }, E::B(v46, v47) if v47 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(7), b: 7, c: D(17) } }));
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v48) => P { a: D(3), b: 3, c: D(13) }, E::B(v49, v50) if v50 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(4), b: 4, c: D(14) } }));
    show!("f1"); let _ = f1((if false { P { a: D(5), b: 5, c: D(15) } } else { show!(0u8); P { a: D(1), b: 1, c: D(11) } }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(true, "", "x"), (D(8), 1u8), "yy");
    show!("f4"); let _ = f4((match None::<Vec<usize>> { Some(v56) => "yy", None => "yy" }), (D(6), 6u8), "");
    show!("f4"); let _ = f4(p("yy"), (D(4), 3u8), "x");
    show!("f4"); let _ = f4(p("yy"), (D(0), 0u8), "");
    show!("f5"); let _ = f5(Some(D(4)));
    show!("f5"); let _ = f5(Some(D(5)));
    show!("f5"); let _ = f5(Some(D(3)));
    show!("f5"); let _ = f5(Some(D(5)));
}

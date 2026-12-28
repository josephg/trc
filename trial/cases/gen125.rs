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
fn f0() -> Vec<P> {
    if (match pick(true, E::C, E::A(D(0))) { E::A(v1) => (true || false), E::B(v2, v3) if v3 => (match E::A(D(3)) { E::A(v4) => true, E::B(v5, v6) if v6 => false, _ => true }), _ => ({ let v10: usize = p(p((match E::B(7, true) { E::A(v7) => 1usize, E::B(v8, v9) if v9 => 5usize, _ => 6usize }))); true }) }) { let v11: Option<u8> = Some(3u8);
    if true { return Vec::<P>::new(); } }
    Vec::<P>::new()
}
fn f1(a0: E, a1: Option<i32>) -> E {
    if pick(true, true, true) { let mut v16: u8 = pick(once(|| false), (match pick(true, E::A(D(6)), E::A(D(6))) { E::A(v12) => (match Some(8u8) { Some(v15) => 7u8, None => 3u8 }), E::B(v13, v14) if v14 => v13, _ => 6u8 }), 7u8);
    let mut v17: i32 = 5; }
    a0
}
fn f2(a0: E) -> bool {
    let v20: usize = ({ (p("")).len() });
    let mut v21: D = ({ show!(p("x")); D(1u8) });
    let v28: (usize, &'static str) = ((p("x")).len(), pick((if true { if let Some(v22) = None::<Vec<i32>> { if let Some(v23) = Some(P { a: D(0), b: 0, c: D(10) }) { v21 = D(3);
    for v24 in 0..2u8 { if let Some(v25) = None::<P> { let v26: (u8, D) = (1u8, D(2));
    let _ = Vec::<&'static str>::new(); }
if false { continue }     let _ = D(4); } }
    let v27: &'static str = ""; } false } else { false }), "", "x"));
    false
}
fn f3(a0: P, a1: usize, a2: (D, E)) -> E {
    if once(|| true) { return ({ E::C }); }
    let v40: &'static str = ({ if let Some(v39) = (match E::C { E::A(v36) => Some(P { a: D(2), b: 2, c: D(12) }), E::B(v37, v38) if v38 => Some(P { a: D(5), b: 5, c: D(15) }), _ => Some(P { a: D(0), b: 0, c: D(10) }) }) { let _ = app(|_| once(|| (3u8, 0usize)), 5u8);
    show!(8u8); } "x" });
    E::A(D(6))
}
fn f4(a0: &'static str, a1: (D, &'static str), a2: bool) -> D {
    if a2 { let mut v41: E = E::B(7, true);
    if a2 { if let Some(v42) = Some(3u8) { let mut v43: u8 = v42;
    show!("x"); }
    let _ = Some(4usize); } } else { let mut v44: bool = a2; }
    D(5)
}
fn f5() -> u8 {
    let v64: &'static str = (match (match E::A(D(7)) { E::A(v50) => ({ if let Some(v54) = (Some(6u8)).map(|v53| (8u8, "")) { show!(((({ let mut v57: Vec<Vec<i32>> = ({ let mut v55: Vec<Vec<i32>> = Vec::new(); v55.push(once(|| ({ let mut v56: Vec<i32> = Vec::new(); v56.push(8); v56 }))); v55 }); P { a: D(0), b: 0, c: D(10) } }).b) as i32));
    let mut v58: D = mk(3u8); } E::C }), E::B(v51, v52) if v52 => E::B(4u8, true), _ => E::B(8u8, true) }) { E::A(v59) => app(|_| ({ let v63 = |v62: u8| { show!(v62); let _ = app(|_| P { c: mk(6u8), b: v62, a: D(4u8) }, 5u8); pick(false, 6, 6) }; let _ = v63(1u8); let _ = v63(6); "x" }), 3u8), E::B(v60, v61) if v61 => "yy", _ => "yy" });
    8u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((if false { let mut v18: i32 = 6; E::C } else { E::C }), Some(3));
    show!("f1"); let _ = f1(E::A(D(6)), Some(5));
    show!("f1"); let _ = f1(E::A(D(6)), None::<i32>);
    show!("f1"); let _ = f1((match Some("") { Some(v19) => E::A(D(3)), None => E::B(7, true) }), None::<i32>);
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v29) => E::C, E::B(v30, v31) if v31 => E::B(1, false), _ => E::C }));
    show!("f2"); let _ = f2((match Some(false) { Some(v32) => E::A(D(0)), None => E::C }));
    show!("f2"); let _ = f2(E::A(D(6)));
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v33) => E::C, E::B(v34, v35) if v35 => E::B(1, false), _ => E::C }));
    show!("f3"); let _ = f3(pick(false, P { a: D(7), b: 7, c: D(17) }, P { a: D(7), b: 7, c: D(17) }), 0usize, (D(7), E::A(D(0))));
    show!("f3"); let _ = f3(app(|_| P { a: D(5), b: 5, c: D(15) }, 6u8), 1usize, (D(2), E::B(7, true)));
    show!("f3"); let _ = f3(P { c: D(5), b: 3u8, a: D(5) }, 7usize, (D(6), E::C));
    show!("f3"); let _ = f3(once(|| P { a: D(0), b: 0, c: D(10) }), 0usize, (D(3), E::B(1, false)));
    show!("f4"); let _ = f4("yy", app(|_| (D(8), ""), 5u8), true);
    show!("f4"); let _ = f4((match Some(Some(6u8)) { Some(v45) => "", None => "x" }), (D(4), ""), true);
    show!("f4"); let _ = f4((match E::C { E::A(v46) => "yy", E::B(v47, v48) if v48 => "yy", _ => "x" }), (D(7), "yy"), false);
    show!("f4"); let _ = f4((match Some(Some(1)) { Some(v49) => "yy", None => "yy" }), (D(8), "x"), false);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

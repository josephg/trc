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
fn f0() -> &'static str {
    (match (match E::B(7, true) { E::A(v1) => E::A(D(3)), E::B(v2, v3) if v3 => E::B(4, false), _ => E::C }) { E::A(v4) => "", E::B(v5, v6) if v6 => "x", _ => "" })
}
fn f1() -> D {
    if app(|_| false, 2u8) { return mk(7u8); }
    if false { let _ = ({ show!((false || false)); if true { if false { let v8 = |v7: u8| { (0u8, "x") }; let _ = v8(6u8); let _ = v8(8);
    show!(false); }
    for v9 in 0..4u8 { for v10 in 0..2u8 { if let Some(v11) = None::<&'static str> { show!(8);
    let v12: (usize, i32) = (6usize, 6); }
    let v14 = |v13: u8| { (D(2), P { a: D(1), b: 1, c: D(11) }) }; let _ = v14(2u8); let _ = v14(3); }
if true { continue }     let _ = Some(5usize); } } D(1) }); } else { if true {  } else {  } }
    D(5)
}
fn f2() -> Option<&'static str> {
    let _ = (match Some(Some(E::A(D(0)))) { Some(v15) => E::C, None => E::C });
    Some("")
}
fn f3() -> &'static str {
    if let Some(v17) = Some((match Some(Vec::<D>::new()) { Some(v16) => (7u8, true), None => (3u8, true) })) { let mut v18: E = E::A(D(3u8));
    let _ = mk(app(|_| app(|_| 8u8, 3u8), 7u8)); }
    for v19 in 0..3u8 { for v20 in 0..3u8 { show!(((if ({ let _ = P { c: D((match Some(P { a: D(2), b: 2, c: D(12) }) { Some(v21) => 0u8, None => 6u8 })), b: v20, a: D(once(|| 6u8)) }; true }) { show!((v20 as usize)); (if true { 5 } else { 7 }) } else { if let Some(v28) = (if (match Some(6u8) { Some(v22) => false, None => true }) { show!(v20); Some("") } else { if (3 == (p(4))) { for v23 in 0..3u8 { let _ = P { c: mk(v20), b: v20, a: D(v20) };
    let v25 = |v24: u8| { let mut v26: usize = 8usize; let mut v27: D = D(8); 1u8 }; let _ = v25(5u8); let _ = v25(5); }
    if true { let _ = E::C; } } Some("yy") }) { for v29 in 0..3u8 { let v30: &'static str = "x";
if true { break } }
    let _ = None::<D>; } let _ = D(1); 6 }) == 2));
    let v31: E = E::B(4, false); }
if true { continue }     for v32 in 0..3u8 { let mut v33: E = E::B(7, true);
if true { continue }     v33 = E::C; } }
    "yy"
}
fn f4(a0: Option<D>, a1: u8, a2: Option<&'static str>) -> usize {
    let mut v37: usize = pick(pick((a1 < (4u8)), (true || true), (match E::A(D(3)) { E::A(v34) => false, E::B(v35, v36) if v36 => true, _ => true })), 8usize, (pick(false, "yy", "yy")).len());
    v37
}
fn f5() -> Option<E> {
    let _ = ((match Some(Vec::<u8>::new()) { Some(v44) => Some(6u8), None => None::<u8> }).map(|v43| v43)).map(|v42| 6usize);
    None::<E>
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
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(Some(D(1)), ((4u8 + 0u8) % 60), Some("x"));
    show!("f4"); let _ = f4(Some(D(8)), (if true { let v38: D = D(7); 5u8 } else { 6u8 }), Some("yy"));
    show!("f4"); let _ = f4(Some(D(6)), (match E::A(D(3)) { E::A(v39) => 0u8, E::B(v40, v41) if v41 => 1u8, _ => 0u8 }), Some("x"));
    show!("f4"); let _ = f4(None::<D>, p(8u8), Some("yy"));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

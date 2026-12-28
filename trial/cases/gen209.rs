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
fn f0() -> i32 {
    (if (match Some(P { a: D(5), b: 5, c: D(15) }) { Some(v1) => true, None => false }) { let _ = (8u8, "x"); 8 } else { if let Some(v2) = Some(0u8) { let v3: i32 = 8;
    let _ = D(8); } 4 })
}
fn f1(a0: E) -> (&'static str, D) {
    if let Some(v4) = Some(mk(2u8)) { let v8: P = pick((if (false || false) { if ((match Some(2u8) { Some(v5) => true, None => false }) || ({ true })) {  } true } else { let mut v6: E = a0; let mut v7: u8 = 4u8; false }), P { a: D(5), b: 5, c: D(15) }, P { a: D(3), b: 3, c: D(13) });
    if false { return ("x", D(6)); } }
    ("", D(0))
}
fn f2(a0: (u8, usize)) -> E {
    for v10 in 0..2u8 { if let Some(v17) = (match (if false { show!((if !true { pick(false, "", "") } else { app(|_| "yy", 5u8) })); let v12 = |v11: u8| { mk(v10) }; let _ = v12(4u8); let _ = v12(4); Some(8) } else { let v14 = |v13: u8| { (((0 + 6) % 60), P { c: D(5), b: v10, a: D(0) }) }; let _ = v14(1u8); let _ = v14(5); Some(6) }) { Some(v15) => (match Some("") { Some(v16) => Some(D(3)), None => Some(D(3)) }), None => Some(D(4)) }) { let mut v18: u8 = (P { c: D(1), b: (8 as u8), a: v17 }).b;
    let mut v19: u8 = v18; }
    let _ = once(|| mk(v10)); }
    let mut v23: Option<D> = Some(mk((match E::B(1, false) { E::A(v20) => 4u8, E::B(v21, v22) if v22 => v21, _ => 2u8 })));
    for v24 in 0..3u8 { let v25: E = E::B(v24, (((8u8) * 8u8 % 20) == (v24 * 3u8 % 20)));
if true { continue }     show!(true); }
    E::A(D(3))
}
fn f3(a0: Option<P>, a1: D, a2: (D, usize)) -> i32 {
    if ((match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v26) => false, None => false }) || (match E::B(4, false) { E::A(v27) => true, E::B(v28, v29) if v29 => true, _ => false })) { for v30 in 0..2u8 { let v31: D = D(5); }
    let v32: P = P { a: D(3), b: 3, c: D(13) }; } else { if false { if false { if true { return 4; }
    show!(6usize); } } else { let v33: D = a1; } }
    7
}
fn f4(a0: E, a1: (&'static str, D), a2: (D, D)) -> D {
    for v39 in 0..4u8 { if (if false { false } else { if let Some(v40) = Some(true) { for v41 in 0..4u8 { if false { break }     if false { let v43 = |v42: u8| { 5 }; let _ = v43(5u8); let _ = v43(3); } }
    show!(8u8); } let v44: u8 = 1u8; false }) { continue }     let mut v45: Option<u8> = None::<u8>; }
    D(6)
}
fn f5(a0: Vec<u8>) -> u8 {
    p((D(4)).get())
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let mut v9: D = D(3); E::B(1, false) }));
    show!("f1"); let _ = f1(E::B(5u8, false));
    show!("f1"); let _ = f1(E::A(D(3)));
    show!("f1"); let _ = f1(E::B(1, false));
    show!("f2"); let _ = f2((7u8, 7usize));
    show!("f2"); let _ = f2(pick(true, (8u8, 7usize), (3u8, 8usize)));
    show!("f2"); let _ = f2((5u8, 8usize));
    show!("f2"); let _ = f2((2u8, 6usize));
    show!("f3"); let _ = f3(({ let mut v34: u8 = 6u8; Some(P { a: D(4), b: 4, c: D(14) }) }), D(8), (D(5), 3usize));
    show!("f3"); let _ = f3(Some(P { a: D(5), b: 5, c: D(15) }), (if false { let v36 = |v35: u8| { show!(4u8); D(2) }; let _ = v36(6u8); let _ = v36(2); show!(7); D(5) } else { for v37 in 0..2u8 { for v38 in 0..4u8 { show!(6); } } D(0) }), (D(3), 1usize));
    show!("f3"); let _ = f3(Some(P { a: D(5), b: 5, c: D(15) }), D(3u8), (D(8), 5usize));
    show!("f3"); let _ = f3(Some(P { a: D(2), b: 2, c: D(12) }), (P { a: D(3), b: 3, c: D(13) }).c, (D(4), 5usize));
    show!("f4"); let _ = f4(E::A(D(0)), ("yy", D(1)), (D(4), D(3)));
    show!("f4"); let _ = f4(E::A(D(7)), (match E::C { E::A(v46) => ("", D(7)), E::B(v47, v48) if v48 => ("x", D(5)), _ => ("x", D(0)) }), (D(3), D(4)));
    show!("f4"); let _ = f4(E::A(D(5)), (match Some(E::B(7, true)) { Some(v49) => ("", D(3)), None => ("x", D(5)) }), (D(4), D(0)));
    show!("f4"); let _ = f4(({ E::A(D(6)) }), ("x", D(8)), (D(3), D(4)));
    show!("f5"); let _ = f5(({ let mut v50: Vec<u8> = Vec::new(); v50.push(3u8); v50 }));
    show!("f5"); let _ = f5(Vec::<u8>::new());
    show!("f5"); let _ = f5(({ let mut v51: Vec<u8> = Vec::new(); v51.push(6u8); v51 }));
    show!("f5"); let _ = f5((match Some(E::C) { Some(v52) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
}

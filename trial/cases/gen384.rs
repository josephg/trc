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
fn f0() -> (D, P) {
    ({ let _ = Some(D(2)); (D(7), P { a: D(7), b: 7, c: D(17) }) })
}
fn f1() -> (u8, E) {
    let v1: (u8, i32) = ((P { a: D(5), b: 5, c: D(15) }).b, 8);
    (7u8, E::C)
}
fn f2() -> Vec<usize> {
    if ((5u8) < (5u8)) { let v2: bool = true; }
    Vec::<usize>::new()
}
fn f3(a0: P, a1: E, a2: &'static str) -> i32 {
    pick(true, 5, 8)
}
fn f4() -> (D, E) {
    for v24 in 0..4u8 { if once(|| ((4usize) < (3usize))) { if (match (if true { let _ = Some(app(|_| pick(true, P { a: D(0), b: 0, c: D(10) }, P { a: D(6), b: 6, c: D(16) }), 5u8)); Some(8u8) } else { if let Some(v25) = Some(Some(5usize)) { let v27 = |v26: u8| { let v28: u8 = v24; true }; let _ = v27(2u8); let _ = v27(4); } Some(2u8) }) { Some(v29) => false, None => false }) {  } else { for v30 in 0..2u8 { if let Some(v31) = None::<bool> { let v32: u8 = 0u8;
    let mut v33: Vec<(D, E)> = Vec::<(D, E)>::new(); }
    for v34 in 0..3u8 { let _ = (E::B(4, false), D(0));
if true { break }     show!(3); } } }
    if let Some(v35) = Some(6u8) { let mut v36: i32 = 5;
    v36 = v36; } } else { if let Some(v37) = Some(1u8) { let v39 = |v38: u8| { let mut v40: &'static str = ""; D(2) }; let _ = v39(8u8); let _ = v39(2);
    let _ = D(1); } }
    let mut v41: Vec<u8> = Vec::<u8>::new(); }
    (D(0), E::C)
}
fn f5(a0: u8, a1: Vec<usize>, a2: D) -> E {
    pick(true, E::B(7, true), E::A(D(3)))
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
    show!("f3"); let _ = f3(P { c: D(3), b: 4u8, a: D(4) }, E::A(D(0)), "");
    show!("f3"); let _ = f3((if false { P { a: D(7), b: 7, c: D(17) } } else { for v3 in 0..2u8 { if false { let mut v4: i32 = 5;
    let mut v5: &'static str = "yy"; } else { let v7 = |v6: u8| { for v8 in 0..3u8 { if true { for v9 in 0..4u8 { for v10 in 0..3u8 { let _ = (P { a: D(8), b: 8, c: D(18) }, true);
    let v11: E = E::A(D(6)); }
    let v13 = |v12: u8| { let v15 = |v14: u8| { let v16: bool = true; "x" }; let _ = v15(8u8); let _ = v15(1); "yy" }; let _ = v13(7u8); let _ = v13(3); }
    show!(0usize); } else { let v17: Option<i32> = Some(8); }
if true { break }     let _ = D(7); } for v18 in 0..3u8 { if true { if true { if true { show!("x");
    let _ = (D(8), E::A(D(0))); } else { let mut v19: bool = false; }
    let mut v20: &'static str = "yy"; }
    let v21: u8 = v3; }
    let mut v22: bool = true; } 5u8 }; let _ = v7(4u8); let _ = v7(6); }
    show!(3u8); } P { a: D(7), b: 7, c: D(17) } }), E::A(D(3)), "x");
    show!("f3"); let _ = f3(({ show!(8u8); let v23: u8 = 1u8; P { a: D(1), b: 1, c: D(11) } }), E::A(D(3)), "");
    show!("f3"); let _ = f3(P { a: D(4), b: 4, c: D(14) }, E::A(D(1)), "x");
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(6u8, f2(), once(|| D(2)));
    show!("f5"); let _ = f5(((7u8 + 7u8) % 60), Vec::<usize>::new(), D(0));
    show!("f5"); let _ = f5(((6u8 + 1u8) % 60), Vec::<usize>::new(), D(6));
    show!("f5"); let _ = f5((D(6)).get(), f2(), D(4));
}

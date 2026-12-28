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
fn f0() -> E {
    if let Some(v2) = pick((match Some(2usize) { Some(v1) => true, None => false }), Some(3u8), Some(1u8)) { for v3 in 0..3u8 { let _ = (if ({ (true || true) }) { let v4: bool = false; let mut v5: (D, &'static str) = (D(2), "x"); (D(5), 8u8) } else { let mut v6: Option<bool> = None::<bool>; (D(2), 2u8) });
if false { continue }     let _ = Some(true); }
    show!(false); }
    E::C
}
fn f1(a0: P, a1: bool, a2: u8) -> Vec<&'static str> {
    let mut v7: u8 = a2;
    let mut v8: bool = ((4usize) < (once(|| 2usize)));
    if (match E::C { E::A(v9) => v8, E::B(v10, v11) if v11 => (v11 && true), _ => a1 }) { v7 = (v7 + 1u8) % 50;
    if true { let mut v12: P = a0;
    for v13 in 0..3u8 { show!(6);
    let v14: u8 = 6u8; } } else { v7 = 1u8; } }
    Vec::<&'static str>::new()
}
fn f2(a0: &'static str, a1: D) -> Vec<i32> {
    Vec::<i32>::new()
}
fn f3(a0: usize, a1: P) -> (i32, u8) {
    (8, 8u8)
}
fn f4() -> D {
    ({ for v29 in 0..2u8 { show!(4u8);
if true { continue }     show!(3usize); } let _ = D(4); P { a: D(4), b: 4, c: D(14) } }).c
}
fn f5(a0: &'static str) -> (u8, &'static str) {
    for v30 in 0..2u8 { let v31: u8 = v30;
if true { continue }     if let Some(v33) = (Some(5u8)).map(|v32| None::<u8>) { let v35 = |v34: u8| { let mut v36: i32 = 6; Vec::<&'static str>::new() }; let _ = v35(7u8); let _ = v35(7); } }
    (5u8, "")
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(P { c: D(0), b: 5u8, a: D(8) }, true, 5u8);
    show!("f1"); let _ = f1((match E::C { E::A(v15) => P { a: D(3), b: 3, c: D(13) }, E::B(v16, v17) if v17 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(1), b: 1, c: D(11) } }), true, 6u8);
    show!("f1"); let _ = f1(P { c: D(0), b: 6u8, a: D(7) }, false, 0u8);
    show!("f1"); let _ = f1((match Some("") { Some(v18) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(8), b: 8, c: D(18) } }), false, 1u8);
    show!("f2"); let _ = f2(p("yy"), mk(2u8));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v19) => "", E::B(v20, v21) if v21 => "", _ => "x" }), D(3));
    show!("f2"); let _ = f2("x", (match E::A(D(6)) { E::A(v22) => D(3), E::B(v23, v24) if v24 => D(7), _ => D(8) }));
    show!("f2"); let _ = f2(p("yy"), (match Some((E::B(1, false), D(5))) { Some(v25) => D(2), None => D(8) }));
    show!("f3"); let _ = f3(7usize, P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3(("x").len(), P { c: D(7), b: 3u8, a: D(4) });
    show!("f3"); let _ = f3((1 as usize), (match E::C { E::A(v26) => P { a: D(3), b: 3, c: D(13) }, E::B(v27, v28) if v28 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(6), b: 6, c: D(16) } }));
    show!("f3"); let _ = f3(pick(true, 1usize, 4usize), P { a: D(2), b: 2, c: D(12) });
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5((match E::C { E::A(v37) => "", E::B(v38, v39) if v39 => "yy", _ => "x" }));
}

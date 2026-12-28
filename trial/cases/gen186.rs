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
fn f0(a0: (D, P), a1: bool, a2: Vec<P>) -> D {
    if (match Some(D(7)) { Some(v1) => a1, None => a1 }) { return ({ let v2: &'static str = p("yy"); D(8) }); }
    app(|_| mk(2u8), 4u8)
}
fn f1() -> u8 {
    let _ = (match E::A(f0((D(2), P { a: D(3), b: 3, c: D(13) }), true, Vec::<P>::new())) { E::A(v4) => (None::<u8>).map(|v7| v7), E::B(v5, v6) if v6 => (match (None::<u8>).map(|v8| false) { Some(v9) => Some(8u8), None => Some(v5) }), _ => ({ let v11 = |v10: u8| { let _ = (D(5), E::C); if true { show!(6u8);
    let v13 = |v12: u8| { "" }; let _ = v13(1u8); let _ = v13(1); } else { let _ = Vec::<D>::new(); } 8usize }; let _ = v11(0u8); let _ = v11(1); None::<u8> }) });
    5u8
}
fn f2(a0: D, a1: D, a2: Vec<P>) -> D {
    let _ = ((if (if true { show!("x"); true } else { let v14: u8 = 1u8; true }) { 1usize } else { let _ = a0; 6usize }), P { a: D(4), b: 4, c: D(14) });
    D(3)
}
fn f3(a0: Option<i32>, a1: D, a2: i32) -> u8 {
    ({ if false { return 4u8; } 7u8 })
}
fn f4() -> i32 {
    p((if true { let mut v24: u8 = 7u8; 7 } else { let v25: &'static str = ""; 7 }))
}
fn f5(a0: bool, a1: D, a2: P) -> (D, u8) {
    (if a0 { for v26 in 0..3u8 { let mut v27: (bool, &'static str) = (false, "");
if true { continue }     let mut v28: bool = true; } let v30 = |v29: u8| { show!(7usize); None::<D> }; let _ = v30(8u8); let _ = v30(3); (D(3), 0u8) } else { (D(4), 0u8) })
}
fn main() {
    show!("f0"); let _ = f0((D(1), P { a: D(7), b: 7, c: D(17) }), true, Vec::<P>::new());
    show!("f0"); let _ = f0((match Some((E::B(4, false), 7u8)) { Some(v3) => (D(1), P { a: D(4), b: 4, c: D(14) }), None => (D(4), P { a: D(1), b: 1, c: D(11) }) }), false, Vec::<P>::new());
    show!("f0"); let _ = f0((D(4), P { a: D(5), b: 5, c: D(15) }), ({ false }), Vec::<P>::new());
    show!("f0"); let _ = f0(({ (D(4), P { a: D(3), b: 3, c: D(13) }) }), (1 < 6), Vec::<P>::new());
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(mk(5u8), (match E::C { E::A(v15) => D(7), E::B(v16, v17) if v17 => D(1), _ => D(2) }), Vec::<P>::new());
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v18) => D(5), E::B(v19, v20) if v20 => D(8), _ => D(6) }), D(3), Vec::<P>::new());
    show!("f2"); let _ = f2(once(|| D(4)), D(4u8), Vec::<P>::new());
    show!("f2"); let _ = f2(mk(3u8), (P { a: D(8), b: 8, c: D(18) }).c, Vec::<P>::new());
    show!("f3"); let _ = f3(Some(0), (match Some(5u8) { Some(v21) => D(6), None => D(5) }), 6);
    show!("f3"); let _ = f3((None::<u8>).map(|v22| 7), D(3), 2);
    show!("f3"); let _ = f3(Some(3), D(6u8), 0);
    show!("f3"); let _ = f3((match Some((true, 7u8)) { Some(v23) => Some(5), None => None::<i32> }), D(7), 0);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((true || false), D(3), P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5(({ if false { let v32 = |v31: u8| { 7usize }; let _ = v32(6u8); let _ = v32(2);
    for v33 in 0..2u8 { if true { let mut v34: P = P { a: D(8), b: 8, c: D(18) }; } else { if true { let _ = P { a: D(0), b: 0, c: D(10) };
    if true { let mut v35: (u8, D) = (1u8, D(8));
    let v37 = |v36: u8| { let mut v38: Vec<(E, D)> = Vec::<(E, D)>::new(); E::A(D(3)) }; let _ = v37(7u8); let _ = v37(7); } } else { let _ = Vec::<bool>::new(); } }
    let _ = P { a: D(4), b: 4, c: D(14) }; } } else { let v40 = |v39: u8| { if true { show!("x");
    show!(false); } else {  } 7 }; let _ = v40(3u8); let _ = v40(1); } true }), D(1), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5((8 < 1), D(6), P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5((false && false), D(0), P { a: D(4), b: 4, c: D(14) });
}

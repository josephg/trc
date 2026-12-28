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
fn f0(a0: P, a1: (D, bool), a2: u8) -> u8 {
    2u8
}
fn f1(a0: u8, a1: &'static str, a2: Vec<u8>) -> D {
    if (match None::<bool> { Some(v2) => v2, None => false }) { return D(7); }
    D(6)
}
fn f2(a0: (D, D), a1: u8, a2: u8) -> (E, D) {
    for v6 in 0..2u8 { if let Some(v10) = (match None::<usize> { Some(v7) => Some((8u8, E::C)), None => (if true { None::<(u8, E)> } else { let mut v8: &'static str = p(""); let mut v9: usize = (((((4u8) as usize) * 0usize % 20) + 0usize) % 60); Some((2u8, E::A(D(0)))) }) }) { if false { if let Some(v11) = Some(2u8) { if let Some(v12) = None::<Option<u8>> { let v14 = |v13: u8| { show!("yy"); E::B(4, false) }; let _ = v14(3u8); let _ = v14(6);
    for v15 in 0..4u8 { show!("yy"); } }
    let mut v16: Option<Option<i32>> = None::<Option<i32>>; } } }
    let mut v17: P = P { a: D(6), b: 6, c: D(16) }; }
    (E::A(D(0)), D(3))
}
fn f3(a0: (i32, usize)) -> Option<u8> {
    if app(|_| !true, 7u8) { let mut v19: E = (Some(E::A(D(6))))?;
    let _ = (match v19 { E::A(v20) => Some(E::C), E::B(v21, v22) if v22 => Some(E::C), _ => Some(E::A(D(6))) }); } else {  }
    Some(8u8)
}
fn f4() -> u8 {
    let mut v24: Option<(D, bool)> = Some((D(4u8), ((2usize) < (4usize))));
    let v26 = |v25: u8| { for v27 in 0..4u8 { let v28: D = D(7);
if false { continue } } let mut v29: P = P { a: D(1), b: 1, c: D(11) }; None::<E> }; let _ = v26(6u8); let _ = v26(3);
    3u8
}
fn f5(a0: i32, a1: usize, a2: bool) -> Option<u8> {
    once(|| (match Some(D(5)) { Some(v30) => Some(2u8), None => Some(5u8) }))
}
fn main() {
    show!("f0"); let _ = f0(P { a: D(3), b: 3, c: D(13) }, pick(true, (D(8), true), (D(8), true)), 1u8);
    show!("f0"); let _ = f0((if true { let mut v1: u8 = 0u8; show!(3usize); P { a: D(0), b: 0, c: D(10) } } else { P { a: D(0), b: 0, c: D(10) } }), (D(0), false), 3u8);
    show!("f0"); let _ = f0(P { c: D(5), b: 7u8, a: D(4) }, (D(8), true), 6u8);
    show!("f0"); let _ = f0(P { c: D(7), b: 3u8, a: D(8) }, (D(0), true), 8u8);
    show!("f1"); let _ = f1(((0u8 + 5u8) % 60), "x", Vec::<u8>::new());
    show!("f1"); let _ = f1(({ 2u8 }), p(""), Vec::<u8>::new());
    show!("f1"); let _ = f1(((7u8 + 0u8) % 60), "yy", Vec::<u8>::new());
    show!("f1"); let _ = f1((match E::C { E::A(v3) => 7u8, E::B(v4, v5) if v5 => 6u8, _ => 5u8 }), "", Vec::<u8>::new());
    show!("f2"); let _ = f2(once(|| (D(0), D(8))), risk(3u8), 6u8);
    show!("f2"); let _ = f2((D(4), D(1)), risk(5u8), 7u8);
    show!("f2"); let _ = f2((match Some("x") { Some(v18) => (D(3), D(8)), None => (D(2), D(2)) }), 6u8, 2u8);
    show!("f2"); let _ = f2(once(|| (D(2), D(8))), (P { a: D(4), b: 4, c: D(14) }).b, 1u8);
    show!("f3"); let _ = f3((5, 3usize));
    show!("f3"); let _ = f3(({ (7, 3usize) }));
    show!("f3"); let _ = f3(pick(false, (0, 5usize), (1, 6usize)));
    show!("f3"); let _ = f3((match Some(true) { Some(v23) => (8, 8usize), None => (4, 7usize) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { show!(false); 8 } else { 5 }), 6usize, true);
    show!("f5"); let _ = f5(4, ((3usize) * 3usize % 20), false);
    show!("f5"); let _ = f5(4, ("").len(), true);
    show!("f5"); let _ = f5(app(|_| 5, 7u8), (match E::B(1, false) { E::A(v31) => 5usize, E::B(v32, v33) if v33 => 5usize, _ => 0usize }), true);
}

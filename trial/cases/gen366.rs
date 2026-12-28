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
fn f0(a0: u8, a1: u8, a2: P) -> u8 {
    if let Some(v2) = (if ((4usize) < (0usize)) { (Some(3u8)).map(|v1| true) } else { None::<bool> }) { let v3: Vec<i32> = Vec::<i32>::new();
    show!(false); }
    a1
}
fn f1(a0: usize, a1: E) -> &'static str {
    if let Some(v12) = ({ if let Some(v10) = ({ let mut v9: bool = pick(true, true, false); Some(4usize) }) { let _ = ({ let mut v11: Vec<u8> = Vec::new(); v11.push(((8u8 + 5u8) % 60)); v11 });
    show!(((p(risk(8u8)) + 2u8) % 60)); } None::<(i32, u8)> }) { let v14 = |v13: u8| { show!((if (match Some(None::<u8>) { Some(v15) => (if true { let v17 = |v16: u8| { E::A(D(6)) }; let _ = v17(2u8); let _ = v17(1); let _ = P { a: D(1), b: 1, c: D(11) }; true } else { let mut v18: &'static str = "x"; true }), None => false }) { let v19: P = P { a: D(1), b: 1, c: D(11) }; v13 } else { let mut v20: u8 = v13; 1u8 })); show!(4); E::B(1, false) }; let _ = v14(0u8); let _ = v14(0);
    if true {  } }
    ""
}
fn f2(a0: i32, a1: bool, a2: u8) -> i32 {
    let v22: D = mk(a2);
    if (a1 || true) { return a0; }
    if pick(a1, a1, a1) { return a0; }
    a0
}
fn f3(a0: P, a1: u8, a2: Option<usize>) -> E {
    pick(false, E::A(D(6)), E::A(D(3)))
}
fn f4(a0: u8) -> u8 {
    if ((2u8) < (7u8)) { return a0; }
    let v35: D = (if (({ let v31: u8 = a0; for v32 in 0..3u8 { show!("");
    let v34 = |v33: u8| { show!(0usize); let _ = Vec::<E>::new(); (1, 6u8) }; let _ = v34(0u8); let _ = v34(4); } true }) && true) { D(4) } else { D(4) });
    a0
}
fn f5(a0: u8, a1: D, a2: u8) -> bool {
    let v37: u8 = a0;
    (match once(|| E::A(D(6))) { E::A(v38) => false, E::B(v39, v40) if v40 => true, _ => false })
}
fn main() {
    show!("f0"); let _ = f0((match Some((4usize, D(4))) { Some(v4) => 6u8, None => 7u8 }), 8u8, P { a: D(6), b: 6, c: D(16) });
    show!("f0"); let _ = f0((if true { let mut v5: i32 = 3; let v6: (E, usize) = (E::A(D(0)), 0usize); 3u8 } else { for v7 in 0..4u8 { show!(8usize);
    show!(""); } 5u8 }), 1u8, P { a: D(3), b: 3, c: D(13) });
    show!("f0"); let _ = f0(pick(true, 6u8, 8u8), 7u8, P { a: D(2), b: 2, c: D(12) });
    show!("f0"); let _ = f0(((7usize) as u8), (match None::<P> { Some(v8) => 4u8, None => 4u8 }), P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1(0usize, E::A(D(6)));
    show!("f1"); let _ = f1(((8usize + 0usize) % 60), E::C);
    show!("f1"); let _ = f1(((0usize) * 8usize % 20), E::A(D(7)));
    show!("f1"); let _ = f1((match None::<bool> { Some(v21) => 4usize, None => 6usize }), E::A(D(6)));
    show!("f2"); let _ = f2(({ 4 }), (match Some(true) { Some(v23) => v23, None => true }), 1u8);
    show!("f2"); let _ = f2((match None::<u8> { Some(v24) => 2, None => 2 }), false, 6u8);
    show!("f2"); let _ = f2(3, (match E::C { E::A(v25) => false, E::B(v26, v27) if v27 => true, _ => false }), 5u8);
    show!("f2"); let _ = f2(4, ({ let _ = (false, 8u8); false }), 2u8);
    show!("f3"); let _ = f3(P { c: D(3), b: 8u8, a: D(4) }, 0u8, Some(8usize));
    show!("f3"); let _ = f3((if true { for v28 in 0..4u8 { if false { if true { show!(0usize);
    let _ = D(5); } else { let v29: bool = true; } }
if true { break }     let v30: i32 = 1; } P { a: D(2), b: 2, c: D(12) } } else { P { a: D(7), b: 7, c: D(17) } }), 6u8, None::<usize>);
    show!("f3"); let _ = f3(P { c: D(4), b: 8u8, a: D(7) }, 7u8, None::<usize>);
    show!("f3"); let _ = f3(P { a: D(3), b: 3, c: D(13) }, pick(true, 7u8, 7u8), None::<usize>);
    show!("f4"); let _ = f4(((4u8) * 8u8 % 20));
    show!("f4"); let _ = f4(p(8u8));
    show!("f4"); let _ = f4(pick(true, 4u8, 0u8));
    show!("f4"); let _ = f4((match Some(true) { Some(v36) => 1u8, None => 1u8 }));
    show!("f5"); let _ = f5(({ let _ = Vec::<bool>::new(); let v41: u8 = 6u8; v41 }), D(1), 5u8);
    show!("f5"); let _ = f5((match Some(E::B(7, true)) { Some(v42) => 8u8, None => 0u8 }), D(2), 5u8);
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v43) => 6u8, E::B(v44, v45) if v45 => 8u8, _ => 7u8 }), D(7), 3u8);
    show!("f5"); let _ = f5(once(|| 4u8), (match E::A(D(0)) { E::A(v46) => D(1), E::B(v47, v48) if v48 => D(8), _ => D(8) }), 2u8);
}

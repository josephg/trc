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
fn f0(a0: D, a1: i32) -> bool {
    show!(0usize);
    let mut v12: Option<&'static str> = ({ for v1 in 0..3u8 { let mut v10: u8 = (match (match E::B(4, false) { E::A(v2) => E::A(v2), E::B(v3, v4) if v4 => ({ if let Some(v5) = Some("x") { if let Some(v6) = Some(Vec::<u8>::new()) {  } } E::B(7, true) }), _ => E::C }) { E::A(v7) => 1u8, E::B(v8, v9) if v9 => 8u8, _ => v1 });
    let mut v11: D = D(6); } Some("yy") });
    true
}
fn f1(a0: P) -> P {
    P { c: mk(2u8), b: 5u8, a: D(4) }
}
fn f2(a0: usize, a1: P, a2: E) -> P {
    P { c: D(3u8), b: 3u8, a: D(8) }
}
fn f3(a0: Vec<usize>) -> &'static str {
    if ((match E::A(D(3)) { E::A(v14) => 6, E::B(v15, v16) if v16 => 2, _ => 0 }) < ((7usize) as i32)) { let _ = (if ((true || true) || (match Some(Vec::<i32>::new()) { Some(v17) => true, None => true })) { let mut v21: P = f2(pick(pick(true, true, false), (match E::C { E::A(v18) => 5usize, E::B(v19, v20) if v20 => 6usize, _ => 4usize }), 5usize), f1(P { a: D(2), b: 2, c: D(12) }), E::C); if true { v21 = v21; } P { a: D(5), b: 5, c: D(15) } } else { P { a: D(1), b: 1, c: D(11) } });
    if true { return "x"; } } else { let v23 = |v22: u8| { let mut v24: u8 = 2u8; None::<bool> }; let _ = v23(2u8); let _ = v23(3); }
    ""
}
fn f4(a0: Vec<P>, a1: Option<D>, a2: i32) -> bool {
    (match ({ if let Some(v28) = None::<u8> { let _ = E::C; } Some(None::<usize>) }) { Some(v29) => false, None => true })
}
fn f5(a0: usize, a1: (i32, &'static str), a2: i32) -> Vec<&'static str> {
    if (true || true) { return Vec::<&'static str>::new(); }
    Vec::<&'static str>::new()
}
fn main() {
    show!("f0"); let _ = f0(app(|_| D(4), 6u8), ((8u8) as i32));
    show!("f0"); let _ = f0(app(|_| D(7), 8u8), pick(true, 5, 2));
    show!("f0"); let _ = f0((P { a: D(8), b: 8, c: D(18) }).c, ((1usize) as i32));
    show!("f0"); let _ = f0(D(7u8), ((1usize) as i32));
    show!("f1"); let _ = f1(P { c: D(2), b: 2u8, a: D(4) });
    show!("f1"); let _ = f1(P { c: D(4), b: 4u8, a: D(5) });
    show!("f1"); let _ = f1(P { a: D(2), b: 2, c: D(12) });
    show!("f1"); let _ = f1(P { c: D(7), b: 7u8, a: D(0) });
    show!("f2"); let _ = f2(4usize, P { a: D(3), b: 3, c: D(13) }, E::B(4, false));
    show!("f2"); let _ = f2(app(|_| 3usize, 3u8), pick(true, P { a: D(6), b: 6, c: D(16) }, P { a: D(7), b: 7, c: D(17) }), E::C);
    show!("f2"); let _ = f2(7usize, P { c: D(6), b: 4u8, a: D(2) }, E::A(D(3)));
    show!("f2"); let _ = f2(app(|_| 0usize, 2u8), (match Some(7u8) { Some(v13) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(6), b: 6, c: D(16) } }), E::C);
    show!("f3"); let _ = f3(({ let mut v25: Vec<usize> = Vec::new(); v25.push(7usize); v25 }));
    show!("f3"); let _ = f3(({ let mut v26: Vec<usize> = Vec::new(); v26.push(1usize); v26 }));
    show!("f3"); let _ = f3((match Some(1u8) { Some(v27) => Vec::<usize>::new(), None => Vec::<usize>::new() }));
    show!("f3"); let _ = f3(({ Vec::<usize>::new() }));
    show!("f4"); let _ = f4(({ let mut v30: u8 = 3u8; Vec::<P>::new() }), None::<D>, 5);
    show!("f4"); let _ = f4(Vec::<P>::new(), Some(D(2)), 4);
    show!("f4"); let _ = f4((if true { Vec::<P>::new() } else { let v32 = |v31: u8| { let v33: D = D(5); (E::C, E::A(D(6))) }; let _ = v32(3u8); let _ = v32(7); Vec::<P>::new() }), Some(D(1)), 2);
    show!("f4"); let _ = f4(({ let mut v34: i32 = 7; if false { if true { let mut v35: &'static str = "yy";
    let v36: usize = 0usize; } else { let _ = D(0); } } else { let mut v37: D = D(7); } Vec::<P>::new() }), Some(D(3)), 8);
    show!("f5"); let _ = f5(0usize, (match E::B(1, false) { E::A(v38) => (8, "yy"), E::B(v39, v40) if v40 => (3, "x"), _ => (1, "x") }), 0);
    show!("f5"); let _ = f5(3usize, (6, "yy"), 8);
    show!("f5"); let _ = f5(8usize, (6, "yy"), 0);
    show!("f5"); let _ = f5(app(|_| 0usize, 3u8), (2, "x"), 2);
}

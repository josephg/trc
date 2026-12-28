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
fn f0(a0: i32, a1: bool) -> Vec<u8> {
    if ((5usize) == (6usize)) { return Vec::<u8>::new(); }
    Vec::<u8>::new()
}
fn f1() -> usize {
    (match E::B(7u8, false) { E::A(v3) => 6usize, E::B(v4, v5) if v5 => 6usize, _ => 5usize })
}
fn f2(a0: i32, a1: i32, a2: u8) -> u8 {
    (match (match None::<usize> { Some(v6) => E::A(D(3)), None => E::B(7, true) }) { E::A(v7) => 8u8, E::B(v8, v9) if v9 => a2, _ => a2 })
}
fn f3() -> u8 {
    if (match E::B(8u8, true) { E::A(v10) => ((6u8) < (5u8)), E::B(v11, v12) if v12 => v12, _ => pick(false, true, true) }) { let mut v18: D = D(({ let v14 = |v13: u8| { show!(p("x")); pick(({ true }), E::A(D(6)), (match E::A(D(0)) { E::A(v15) => E::B(7, true), E::B(v16, v17) if v17 => E::A(D(6)), _ => E::C })) }; let _ = v14(5u8); let _ = v14(8); f2(6, 7, 8u8) }));
    if let Some(v22) = (match E::B(4, false) { E::A(v19) => None::<usize>, E::B(v20, v21) if v21 => None::<usize>, _ => Some(8usize) }) { let v24 = |v23: u8| { let v25: P = P { a: D(1), b: 1, c: D(11) }; D(1) }; let _ = v24(3u8); let _ = v24(6);
    if let Some(v26) = Some(Vec::<i32>::new()) { show!(2u8);
    if let Some(v27) = Some("") { let mut v28: D = v18;
    if false { let _ = Vec::<E>::new();
    show!(4); } else { v28 = D(6); } } } } } else { if false { return 5u8; } }
    6u8
}
fn f4(a0: usize, a1: Vec<i32>) -> D {
    app(|_| (match E::A(D(6)) { E::A(v29) => D(0), E::B(v30, v31) if v31 => D(8), _ => D(8) }), 2u8)
}
fn f5(a0: (P, D), a1: Vec<&'static str>) -> u8 {
    if (true && true) { for v36 in 0..3u8 { show!((if (match once(|| E::A(D(3))) { E::A(v37) => pick(true, true, true), E::B(v38, v39) if v39 => app(|_| v39, 4u8), _ => app(|_| true, 5u8) }) { show!((P { c: D(2), b: 2u8, a: D(6) }).b); (match E::B(0u8, false) { E::A(v40) => "", E::B(v41, v42) if v42 => "yy", _ => "x" }) } else { let mut v43: usize = 2usize; "x" }));
    let mut v44: D = D(2); }
    let v45: E = E::A(D(0)); }
    8u8
}
fn main() {
    show!("f0"); let _ = f0(((1u8) as i32), ((6usize) < (4usize)));
    show!("f0"); let _ = f0(((4u8) as i32), (match None::<usize> { Some(v1) => true, None => false }));
    show!("f0"); let _ = f0(5, ((6usize) < (1usize)));
    show!("f0"); let _ = f0(({ let v2: Option<u8> = Some(4u8); show!(0u8); 8 }), false);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(3, 7, 1u8);
    show!("f2"); let _ = f2(pick(false, 7, 2), 8, 5u8);
    show!("f2"); let _ = f2((6 * 8 % 20), ((3u8) as i32), 4u8);
    show!("f2"); let _ = f2(4, app(|_| 1, 5u8), 5u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(7usize, Vec::<i32>::new());
    show!("f4"); let _ = f4(pick(true, 5usize, 6usize), Vec::<i32>::new());
    show!("f4"); let _ = f4((match Some(P { a: D(6), b: 6, c: D(16) }) { Some(v32) => 1usize, None => 2usize }), Vec::<i32>::new());
    show!("f4"); let _ = f4(("yy").len(), (match E::A(D(6)) { E::A(v33) => Vec::<i32>::new(), E::B(v34, v35) if v35 => Vec::<i32>::new(), _ => Vec::<i32>::new() }));
    show!("f5"); let _ = f5(({ let _ = Vec::<u8>::new(); let v47 = |v46: u8| { let _ = P { a: D(8), b: 8, c: D(18) }; let _ = D(0); ("", 3usize) }; let _ = v47(5u8); let _ = v47(3); (P { a: D(1), b: 1, c: D(11) }, D(3)) }), Vec::<&'static str>::new());
    show!("f5"); let _ = f5((P { a: D(0), b: 0, c: D(10) }, D(3)), Vec::<&'static str>::new());
    show!("f5"); let _ = f5(({ let mut v48: Option<u8> = Some(5u8); (P { a: D(2), b: 2, c: D(12) }, D(6)) }), Vec::<&'static str>::new());
    show!("f5"); let _ = f5((match Some(5) { Some(v49) => (P { a: D(5), b: 5, c: D(15) }, D(3)), None => (P { a: D(4), b: 4, c: D(14) }, D(5)) }), Vec::<&'static str>::new());
}

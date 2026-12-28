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
fn f0(a0: Vec<u8>, a1: E, a2: D) -> bool {
    let mut v2: (Option<u8>, D) = (Some(((4u8) * 3u8 % 20)), (match Some(Vec::<u8>::new()) { Some(v1) => D(5), None => D(3) }));
    false
}
fn f1(a0: Option<i32>, a1: Vec<E>) -> u8 {
    if (false || true) { return 2u8; }
    7u8
}
fn f2(a0: (usize, D)) -> E {
    let mut v13: bool = ((match Some(E::C) { Some(v12) => true, None => true }) && (((7u8) * 3u8 % 20) == ((1usize) as u8)));
    let mut v25: Option<Vec<P>> = (if (((7usize) * 3usize % 20) < (pick(v13, 8usize, 5usize))) { if let Some(v15) = once(|| (match Some(D(4)) { Some(v14) => Some(4usize), None => Some(6usize) })) { let v16: usize = pick(v13, 3usize, v15);
    let v18 = |v17: u8| { E::B(7, true) }; let _ = v18(5u8); let _ = v18(2); } let mut v23: E = (match ({ let mut v19: D = D(8); E::C }) { E::A(v20) => E::B(4, false), E::B(v21, v22) if v22 => E::A(D(0)), _ => E::A(D(3)) }); Some(Vec::<P>::new()) } else { v13 = true; let mut v24: bool = v13; None::<Vec<P>> });
    E::A(D(6))
}
fn f3(a0: P, a1: P) -> D {
    let mut v31: u8 = f1(({ show!(({ "yy" })); Some(1) }), ({ let mut v30: Vec<E> = Vec::new(); v30.push(E::B(5u8, true)); v30 }));
    D(3)
}
fn f4(a0: D, a1: Vec<bool>) -> u8 {
    let mut v32: (D, usize) = (pick(app(|_| true, 5u8), D(7), a0), 0usize);
    3u8
}
fn f5() -> usize {
    let v37 = |v36: u8| { let mut v38: usize = 2usize; "yy" }; let _ = v37(5u8); let _ = v37(7);
    1usize
}
fn main() {
    show!("f0"); let _ = f0((if true { Vec::<u8>::new() } else { let v4 = |v3: u8| { "x" }; let _ = v4(1u8); let _ = v4(8); if false { for v5 in 0..3u8 { let v6: Vec<D> = Vec::<D>::new();
    let _ = Vec::<D>::new(); }
    let mut v7: &'static str = "yy"; } Vec::<u8>::new() }), E::C, D(1));
    show!("f0"); let _ = f0(({ let mut v8: Vec<u8> = Vec::new(); v8.push(5u8); v8 }), E::B(1u8, true), D(0));
    show!("f0"); let _ = f0(once(|| Vec::<u8>::new()), E::B(4u8, false), D(7));
    show!("f0"); let _ = f0(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), E::C, D(1));
    show!("f1"); let _ = f1((Some(6u8)).map(|v9| 3), Vec::<E>::new());
    show!("f1"); let _ = f1((Some(2u8)).map(|v10| 2), Vec::<E>::new());
    show!("f1"); let _ = f1((Some(1u8)).map(|v11| 2), Vec::<E>::new());
    show!("f1"); let _ = f1(Some(1), Vec::<E>::new());
    show!("f2"); let _ = f2((match Some(3usize) { Some(v26) => (4usize, D(3)), None => (5usize, D(2)) }));
    show!("f2"); let _ = f2(once(|| (7usize, D(2))));
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v27) => (1usize, D(1)), E::B(v28, v29) if v29 => (6usize, D(5)), _ => (3usize, D(5)) }));
    show!("f2"); let _ = f2(pick(false, (5usize, D(8)), (7usize, D(5))));
    show!("f3"); let _ = f3(P { a: D(6), b: 6, c: D(16) }, pick(false, P { a: D(4), b: 4, c: D(14) }, P { a: D(1), b: 1, c: D(11) }));
    show!("f3"); let _ = f3(P { c: D(5), b: 7u8, a: D(1) }, P { a: D(8), b: 8, c: D(18) });
    show!("f3"); let _ = f3(P { c: D(6), b: 1u8, a: D(6) }, P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(({ let _ = D(1); P { a: D(0), b: 0, c: D(10) } }), P { a: D(1), b: 1, c: D(11) });
    show!("f4"); let _ = f4(({ show!(1u8); show!(7u8); D(7) }), Vec::<bool>::new());
    show!("f4"); let _ = f4(mk(5u8), pick(true, Vec::<bool>::new(), Vec::<bool>::new()));
    show!("f4"); let _ = f4(D(0u8), app(|_| Vec::<bool>::new(), 0u8));
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v33) => D(1), E::B(v34, v35) if v35 => D(5), _ => D(8) }), Vec::<bool>::new());
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

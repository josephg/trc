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
fn f0() -> Vec<E> {
    show!(app(|_| ((match Some(E::A(D(0))) { Some(v1) => 5u8, None => 0u8 }) as i32), 1u8));
    Vec::<E>::new()
}
fn f1(a0: E, a1: D, a2: Option<D>) -> u8 {
    let _ = a0;
    ((5u8) * 3u8 % 20)
}
fn f2(a0: (usize, P), a1: D) -> usize {
    show!(risk(size(pick(true, D(0), D(4)))));
    let v5: &'static str = p("x");
    if let Some(v6) = Some(app(|_| 0, 2u8)) { for v7 in 0..3u8 { show!("");
if true { continue }     show!(true); }
    let mut v8: D = a1; }
    0usize
}
fn f3(a0: E) -> (&'static str, u8) {
    pick(pick(true, true, false), ("", 8u8), ("yy", 7u8))
}
fn f4() -> (bool, u8) {
    let v19 = |v18: u8| { (match app(|_| E::C, 2u8) { E::A(v20) => 8, E::B(v21, v22) if v22 => 8, _ => 3 }) }; let _ = v19(4u8); let _ = v19(2);
    (true, 3u8)
}
fn f5(a0: P) -> (D, i32) {
    let mut v30: Vec<i32> = ({ let mut v23: Vec<i32> = Vec::new(); v23.push((if (true && true) { let mut v24: D = D(((app(|_| 2, 0u8)) as u8)); let mut v25: u8 = 8u8; ((4u8) as i32) } else { (if true { let _ = (match (match E::A(D(3)) { E::A(v26) => Some(E::B(1, false)), E::B(v27, v28) if v28 => Some(E::A(D(3))), _ => app(|_| Some(E::A(D(6))), 2u8) }) { Some(v29) => Some(p(2usize)), None => Some(3usize) }); 4 } else { let _ = pick((false || ((6u8) == (5u8))), E::A(D(0)), E::B(7, true)); 6 }) })); v23 });
    (D(6), 5)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(app(|_| E::A(D(0)), 1u8), ({ let _ = D(7); D(6) }), Some(D(4)));
    show!("f1"); let _ = f1(E::C, (match None::<u8> { Some(v2) => D(1), None => D(8) }), None::<D>);
    show!("f1"); let _ = f1((match Some(E::C) { Some(v3) => E::A(D(3)), None => E::C }), D(6), Some(D(8)));
    show!("f1"); let _ = f1((match None::<u8> { Some(v4) => E::A(D(6)), None => E::A(D(0)) }), D(3), Some(D(1)));
    show!("f2"); let _ = f2(app(|_| (2usize, P { a: D(6), b: 6, c: D(16) }), 3u8), mk(2u8));
    show!("f2"); let _ = f2((match E::C { E::A(v9) => (7usize, P { a: D(3), b: 3, c: D(13) }), E::B(v10, v11) if v11 => (7usize, P { a: D(0), b: 0, c: D(10) }), _ => (0usize, P { a: D(6), b: 6, c: D(16) }) }), D(5));
    show!("f2"); let _ = f2((match E::C { E::A(v12) => (5usize, P { a: D(5), b: 5, c: D(15) }), E::B(v13, v14) if v14 => (0usize, P { a: D(8), b: 8, c: D(18) }), _ => (7usize, P { a: D(2), b: 2, c: D(12) }) }), D(0));
    show!("f2"); let _ = f2((6usize, P { a: D(5), b: 5, c: D(15) }), D(0));
    show!("f3"); let _ = f3(E::A(D(4)));
    show!("f3"); let _ = f3(pick(true, E::A(D(6)), E::B(7, true)));
    show!("f3"); let _ = f3(E::B(0u8, true));
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v15) => E::C, E::B(v16, v17) if v17 => E::A(D(6)), _ => E::B(1, false) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(P { c: D(7), b: 2u8, a: D(2) });
    show!("f5"); let _ = f5(P { c: D(3), b: 1u8, a: D(0) });
    show!("f5"); let _ = f5(P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5(P { a: D(4), b: 4, c: D(14) });
}

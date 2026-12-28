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
fn f0() -> Option<i32> {
    let mut v1: u8 = pick((1 < 6), 5u8, 2u8);
    Some(0)
}
fn f1(a0: D, a1: (P, bool), a2: D) -> Vec<D> {
    ({ let mut v2: Vec<D> = Vec::new(); v2.push(D(6u8)); v2 })
}
fn f2(a0: P) -> &'static str {
    let _ = a0;
    (match app(|_| E::B(7, true), 6u8) { E::A(v4) => "", E::B(v5, v6) if v6 => "", _ => "x" })
}
fn f3(a0: usize, a1: u8) -> (u8, D) {
    let v12: Option<&'static str> = Some((match Some(8usize) { Some(v8) => f2(P { a: D(2), b: 2, c: D(12) }), None => (match E::C { E::A(v9) => "", E::B(v10, v11) if v11 => "", _ => "yy" }) }));
    (5u8, D(5))
}
fn f4() -> P {
    let _ = (match (if (true && true) { let mut v14: Vec<u8> = ({ let mut v13: Vec<u8> = Vec::new(); v13.push(((p(3)) as u8)); v13 }); E::A(D(3)) } else { pick(false, E::A(D(6)), E::A(D(0))) }) { E::A(v15) => Some(E::B(1, false)), E::B(v16, v17) if v17 => Some(E::A(D(0))), _ => Some(E::B(1, false)) });
    P { a: D(6), b: 6, c: D(16) }
}
fn f5(a0: bool, a1: D, a2: usize) -> i32 {
    let mut v23: usize = ({ if let Some(v18) = once(|| Some(3u8)) { for v19 in 0..4u8 { for v20 in 0..2u8 { let mut v21: D = mk(risk(v18));
    show!((a0 || ((8usize) == (2usize)))); }
    let _ = ({ let _ = D(5); D(2) }); }
    for v22 in 0..3u8 { if a0 { break }     let _ = D(1); } } 6usize });
    4
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(mk(2u8), ({ (P { a: D(1), b: 1, c: D(11) }, true) }), D(0));
    show!("f1"); let _ = f1(mk(1u8), (P { a: D(0), b: 0, c: D(10) }, true), D(4));
    show!("f1"); let _ = f1((if true { let mut v3: (usize, D) = (6usize, D(1)); D(3) } else { let _ = ("", D(1)); D(6) }), (P { a: D(1), b: 1, c: D(11) }, true), D(3));
    show!("f1"); let _ = f1(D(5u8), (P { a: D(2), b: 2, c: D(12) }, false), D(1));
    show!("f2"); let _ = f2(pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(2), b: 2, c: D(12) }));
    show!("f2"); let _ = f2((if false { show!(7u8); P { a: D(3), b: 3, c: D(13) } } else { P { a: D(8), b: 8, c: D(18) } }));
    show!("f2"); let _ = f2(P { c: D(1), b: 2u8, a: D(3) });
    show!("f2"); let _ = f2((match Some(false) { Some(v7) => P { a: D(7), b: 7, c: D(17) }, None => P { a: D(4), b: 4, c: D(14) } }));
    show!("f3"); let _ = f3(7usize, p(0u8));
    show!("f3"); let _ = f3(pick(false, 0usize, 4usize), 6u8);
    show!("f3"); let _ = f3(p(8usize), (if false { let _ = Vec::<D>::new(); let _ = D(7); 8u8 } else { show!(7u8); 1u8 }));
    show!("f3"); let _ = f3(((4usize + 5usize) % 60), 1u8);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((true || false), D(4), 1usize);
    show!("f5"); let _ = f5((false || true), D(2), 5usize);
    show!("f5"); let _ = f5(((0usize) < (8usize)), D(6), 2usize);
    show!("f5"); let _ = f5((match Some(Vec::<&'static str>::new()) { Some(v24) => true, None => false }), D(2), 6usize);
}

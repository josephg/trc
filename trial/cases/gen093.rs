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
fn f0(a0: (&'static str, u8), a1: (i32, usize)) -> P {
    P { c: (P { a: D(6), b: 6, c: D(16) }).a, b: 1u8, a: D(2) }
}
fn f1(a0: D) -> Option<E> {
    for v4 in 0..4u8 { let v6 = |v5: u8| { pick(true, false, true) }; let _ = v6(6u8); let _ = v6(7);
if true { break }     let v8 = |v7: u8| { let _ = ("yy", 4u8); Vec::<D>::new() }; let _ = v8(1u8); let _ = v8(8); }
    None::<E>
}
fn f2(a0: D, a1: D) -> D {
    let _ = pick(pick(false, false, false), (match None::<E> { Some(v11) => (false, P { a: D(1), b: 1, c: D(11) }), None => (true, P { a: D(4), b: 4, c: D(14) }) }), (false, P { a: D(5), b: 5, c: D(15) }));
    let _ = mk(({ ((4u8 + 1u8) % 60) }));
    if ((1u8) < (0u8)) { return a1; }
    let v13 = |v12: u8| { ((app(|_| 7usize, 2u8)) == (if true { let mut v14: (usize, bool) = pick(!(if false { let _ = (P { c: D(5), b: 8u8, a: D(4) }).a; show!(((app(|_| 8usize, 5u8)) < (4usize))); true } else { show!(((v12 + v12) % 60)); true }), pick(((0usize) < (3usize)), once(|| (7usize, false)), (2usize, true)), (5usize, false)); show!(3usize); 1usize } else { let mut v15: D = D(4); let v17 = |v16: u8| { P { a: D(5), b: 5, c: D(15) } }; let _ = v17(4u8); let _ = v17(0); 6usize })) }; let _ = v13(8u8); let _ = v13(6);
    a0
}
fn f3(a0: usize, a1: D) -> (i32, D) {
    (({ 6 }), D(1))
}
fn f4() -> E {
    if let Some(v22) = Some(E::B(1u8, true)) { if false { return v22; } }
    E::B(1, false)
}
fn f5() -> D {
    mk(((0u8 + 2u8) % 60))
}
fn main() {
    show!("f0"); let _ = f0(("x", 1u8), (3, 3usize));
    show!("f0"); let _ = f0(("yy", 2u8), (1, 3usize));
    show!("f0"); let _ = f0(("", 4u8), (8, 4usize));
    show!("f0"); let _ = f0((match E::B(4, false) { E::A(v1) => ("x", 0u8), E::B(v2, v3) if v3 => ("x", 8u8), _ => ("x", 5u8) }), (1, 3usize));
    show!("f1"); let _ = f1(pick(false, D(4), D(5)));
    show!("f1"); let _ = f1(mk(2u8));
    show!("f1"); let _ = f1(pick(true, D(4), D(8)));
    show!("f1"); let _ = f1((if true { let mut v9: Vec<u8> = Vec::<u8>::new(); let _ = P { a: D(5), b: 5, c: D(15) }; D(2) } else { let v10: E = E::A(D(0)); D(1) }));
    show!("f2"); let _ = f2((match E::C { E::A(v18) => D(7), E::B(v19, v20) if v20 => D(8), _ => D(6) }), D(2));
    show!("f2"); let _ = f2(pick(true, D(2), D(6)), D(6));
    show!("f2"); let _ = f2(app(|_| D(1), 8u8), once(|| D(3)));
    show!("f2"); let _ = f2(mk(8u8), D(6));
    show!("f3"); let _ = f3((match None::<E> { Some(v21) => 2usize, None => 8usize }), D(1));
    show!("f3"); let _ = f3(2usize, D(8u8));
    show!("f3"); let _ = f3(pick(true, 4usize, 8usize), D(7));
    show!("f3"); let _ = f3(2usize, pick(true, D(1), D(1)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

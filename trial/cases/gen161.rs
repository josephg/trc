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
fn f0(a0: (bool, D), a1: D, a2: D) -> &'static str {
    let mut v1: D = pick(!(false || true), mk(((3usize) as u8)), ({ show!(a2.eat()); a1 }));
    p("yy")
}
fn f1(a0: Option<D>, a1: usize) -> D {
    let v4: Option<E> = (match pick(((6u8) < (8u8)), Some(P { a: D(2), b: 2, c: D(12) }), once(|| Some(P { a: D(7), b: 7, c: D(17) }))) { Some(v3) => Some(E::B(4, false)), None => Some(E::C) });
    D(7)
}
fn f2(a0: i32, a1: P, a2: E) -> i32 {
    a0
}
fn f3() -> E {
    let mut v12: u8 = (pick((match E::B(7, true) { E::A(v9) => true, E::B(v10, v11) if v11 => true, _ => false }), pick(false, D(5), D(8)), mk(5u8))).eat();
    let mut v13: i32 = ((app(|_| v12, 1u8)) as i32);
    E::C
}
fn f4(a0: D, a1: (u8, u8), a2: usize) -> D {
    let mut v14: E = E::A(mk(1u8));
    let v21: (bool, D) = (((match None::<(usize, &'static str)> { Some(v15) => false, None => false }) && ({ let mut v20: Vec<bool> = once(|| (match (match E::C { E::A(v16) => Some(D(0)), E::B(v17, v18) if v18 => Some(D(3)), _ => Some(D(8)) }) { Some(v19) => Vec::<bool>::new(), None => Vec::<bool>::new() })); show!(7usize); false })), D(3));
    D(1)
}
fn f5(a0: &'static str, a1: u8, a2: P) -> D {
    show!(app(|_| ((3usize + 8usize) % 60), 7u8));
    D(3)
}
fn main() {
    show!("f0"); let _ = f0(once(|| (true, D(7))), (match None::<E> { Some(v2) => D(2), None => D(4) }), D(5));
    show!("f0"); let _ = f0((false, D(6)), D(4), D(8));
    show!("f0"); let _ = f0((true, D(3)), D(3), D(5));
    show!("f0"); let _ = f0((false, D(0)), D(7), D(1));
    show!("f1"); let _ = f1(Some(D(5)), 7usize);
    show!("f1"); let _ = f1(Some(D(4)), pick(true, 1usize, 8usize));
    show!("f1"); let _ = f1(Some(D(6)), (match None::<(D, &'static str)> { Some(v5) => 3usize, None => 4usize }));
    show!("f1"); let _ = f1(app(|_| Some(D(4)), 5u8), 8usize);
    show!("f2"); let _ = f2(((0 + 1) % 60), P { a: D(0), b: 0, c: D(10) }, E::C);
    show!("f2"); let _ = f2(({ let _ = Vec::<D>::new(); 1 }), P { a: D(4), b: 4, c: D(14) }, E::A(D(3)));
    show!("f2"); let _ = f2(p(3), (match None::<usize> { Some(v6) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(1), b: 1, c: D(11) } }), E::A(D(3)));
    show!("f2"); let _ = f2(({ let v7: D = D(6); let mut v8: usize = 3usize; 8 }), P { a: D(2), b: 2, c: D(12) }, E::A(D(0)));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(once(|| D(8)), (match None::<D> { Some(v22) => (6u8, 2u8), None => (5u8, 8u8) }), 1usize);
    show!("f4"); let _ = f4(mk(5u8), (if true { (3u8, 3u8) } else { show!(true); (3u8, 6u8) }), 4usize);
    show!("f4"); let _ = f4(D(6u8), pick(true, (6u8, 5u8), (0u8, 5u8)), 1usize);
    show!("f4"); let _ = f4(f1(None::<D>, 1usize), (8u8, 0u8), 2usize);
    show!("f5"); let _ = f5(pick(false, "yy", "x"), 7u8, P { a: D(3), b: 3, c: D(13) });
    show!("f5"); let _ = f5(p("yy"), (if true { let mut v23: Option<u8> = Some(2u8); let _ = (6, D(7)); 6u8 } else { let mut v24: Vec<E> = Vec::<E>::new(); 4u8 }), P { a: D(6), b: 6, c: D(16) });
    show!("f5"); let _ = f5("x", once(|| 1u8), P { a: D(2), b: 2, c: D(12) });
    show!("f5"); let _ = f5(p("x"), (match E::A(D(0)) { E::A(v25) => 6u8, E::B(v26, v27) if v27 => v26, _ => 0u8 }), P { a: D(0), b: 0, c: D(10) });
}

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
fn f0(a0: E, a1: Vec<E>, a2: usize) -> D {
    let v2 = |v1: u8| { let _ = P { c: mk(v1), b: v1, a: D((match E::A(D(0)) { E::A(v3) => 4u8, E::B(v4, v5) if v5 => 4u8, _ => v1 })) }; a2 }; let _ = v2(2u8); let _ = v2(3);
    mk(once(|| 7u8))
}
fn f1(a0: P) -> D {
    if !((1u8) == (3u8)) { if false { return D(2); } }
    D(5)
}
fn f2() -> bool {
    let v14 = |v13: u8| { (if (match E::C { E::A(v15) => false, E::B(v16, v17) if v17 => false, _ => true }) { ({ let v18: u8 = 5u8; let v19: bool = false; None::<u8> }) } else { show!(1usize); show!(false); Some(1u8) }) }; let _ = v14(3u8); let _ = v14(7);
    false
}
fn f3(a0: D, a1: (i32, usize), a2: D) -> D {
    a2
}
fn f4() -> Option<E> {
    if (true && true) { return app(|_| None::<E>, 0u8); }
    if pick(((1usize) == (3usize)), (match E::A(D(0)) { E::A(v24) => true, E::B(v25, v26) if v26 => v26, _ => true }), true) { show!(0u8);
    let mut v27: E = E::A(D(0)); } else {  }
    Some(E::A(D(6)))
}
fn f5(a0: (usize, u8), a1: D, a2: E) -> Vec<u8> {
    let v29 = |v28: u8| { let v33: i32 = ({ let _ = E::A(D(v28)); (match (if true { let mut v30: i32 = (((p(7u8) + v28) % 60) as i32); let _ = (if false { let _ = D(7); let mut v31: (i32, bool) = (4, true); Vec::<E>::new() } else { Vec::<E>::new() }); Some(D(1)) } else { show!(v28); Some(D(8)) }) { Some(v32) => 3, None => 7 }) }); Some(8u8) }; let _ = v29(7u8); let _ = v29(2);
    Vec::<u8>::new()
}
fn main() {
    show!("f0"); let _ = f0(pick(true, E::C, E::C), Vec::<E>::new(), 2usize);
    show!("f0"); let _ = f0(pick(true, E::C, E::B(7, true)), Vec::<E>::new(), 4usize);
    show!("f0"); let _ = f0((if true { let v6: i32 = 7; show!(true); E::A(D(6)) } else { let v8 = |v7: u8| { 0u8 }; let _ = v8(4u8); let _ = v8(1); if false { let mut v9: usize = 4usize; } else { let mut v10: Option<Option<usize>> = Some(Some(2usize)); } E::C }), Vec::<E>::new(), 2usize);
    show!("f0"); let _ = f0(({ let mut v11: P = P { a: D(7), b: 7, c: D(17) }; E::B(7, true) }), Vec::<E>::new(), 2usize);
    show!("f1"); let _ = f1((match Some("x") { Some(v12) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(1), b: 1, c: D(11) } }));
    show!("f1"); let _ = f1(P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(P { c: D(5), b: 2u8, a: D(1) });
    show!("f1"); let _ = f1(pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(5), b: 5, c: D(15) }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match Some(D(4)) { Some(v20) => D(0), None => D(3) }), (1, 5usize), D(8));
    show!("f3"); let _ = f3(mk(1u8), (7, 7usize), D(5));
    show!("f3"); let _ = f3(mk(6u8), (0, 4usize), D(2));
    show!("f3"); let _ = f3(({ D(0) }), (match E::B(1, false) { E::A(v21) => (0, 7usize), E::B(v22, v23) if v23 => (0, 8usize), _ => (3, 0usize) }), D(5));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((6usize, 0u8), mk(0u8), E::B(4, false));
    show!("f5"); let _ = f5(pick(true, (8usize, 8u8), (7usize, 8u8)), D(0), E::C);
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v34) => (2usize, 7u8), E::B(v35, v36) if v36 => (8usize, 8u8), _ => (5usize, 0u8) }), D(1), E::B(1, false));
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v37) => (1usize, 6u8), E::B(v38, v39) if v39 => (3usize, 4u8), _ => (4usize, 3u8) }), D(5), E::A(D(6)));
}

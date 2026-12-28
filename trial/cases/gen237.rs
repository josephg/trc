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
fn f0(a0: u8) -> i32 {
    let mut v1: bool = ((pick((true || true), ({ 2 }), 8)) < 5);
    3
}
fn f1(a0: D, a1: E) -> (E, u8) {
    (if ((7u8) < (3u8)) { let v5 = |v4: u8| { let _ = Some(E::B(1, false)); D(2) }; let _ = v5(2u8); let _ = v5(5); (E::C, 5u8) } else { if let Some(v6) = None::<D> { let mut v7: Option<D> = Some(D(8));
    let mut v8: P = P { a: D(0), b: 0, c: D(10) }; } (E::C, 6u8) })
}
fn f2(a0: D, a1: D) -> Vec<E> {
    (match Some(D(1)) { Some(v14) => Vec::<E>::new(), None => Vec::<E>::new() })
}
fn f3() -> Option<u8> {
    (match None::<usize> { Some(v22) => None::<u8>, None => None::<u8> })
}
fn f4(a0: usize) -> Option<D> {
    if (false && true) { return Some(D(3)); }
    None::<D>
}
fn f5(a0: u8) -> D {
    pick((match E::B(4, false) { E::A(v23) => false, E::B(v24, v25) if v25 => v25, _ => false }), D(6), D(4))
}
fn main() {
    show!("f0"); let _ = f0(({ let v2: &'static str = ""; 8u8 }));
    show!("f0"); let _ = f0((match None::<i32> { Some(v3) => 2u8, None => 0u8 }));
    show!("f0"); let _ = f0(risk(0u8));
    show!("f0"); let _ = f0(p(6u8));
    show!("f1"); let _ = f1(D(8u8), (match E::B(1, false) { E::A(v9) => E::B(1, false), E::B(v10, v11) if v11 => E::A(D(3)), _ => E::B(1, false) }));
    show!("f1"); let _ = f1((if true { let v12: u8 = 5u8; D(3) } else { D(1) }), E::B(4, false));
    show!("f1"); let _ = f1(D(2u8), (match Some(D(2)) { Some(v13) => E::C, None => E::B(1, false) }));
    show!("f1"); let _ = f1(D(0u8), E::A(D(7)));
    show!("f2"); let _ = f2((match None::<P> { Some(v15) => D(8), None => D(6) }), D(3));
    show!("f2"); let _ = f2(D(4), (match E::B(1, false) { E::A(v16) => D(7), E::B(v17, v18) if v18 => D(8), _ => D(0) }));
    show!("f2"); let _ = f2(D(4u8), D(0u8));
    show!("f2"); let _ = f2((match E::C { E::A(v19) => D(0), E::B(v20, v21) if v21 => D(7), _ => D(4) }), D(6));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((7usize + 7usize) % 60));
    show!("f4"); let _ = f4(((6usize + 7usize) % 60));
    show!("f4"); let _ = f4(pick(true, 2usize, 5usize));
    show!("f4"); let _ = f4(((7usize + 0usize) % 60));
    show!("f5"); let _ = f5(8u8);
    show!("f5"); let _ = f5((P { a: D(7), b: 7, c: D(17) }).b);
    show!("f5"); let _ = f5((match None::<D> { Some(v26) => 4u8, None => 1u8 }));
    show!("f5"); let _ = f5(app(|_| 6u8, 3u8));
}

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
fn f0(a0: bool, a1: &'static str, a2: D) -> P {
    if ((once(|| 3u8)) < (7u8)) { if a0 { return P { a: D(5), b: 5, c: D(15) }; }
    let v1: Option<(D, u8)> = None::<(D, u8)>; }
    P { a: D(5), b: 5, c: D(15) }
}
fn f1() -> E {
    app(|_| E::A(D(7)), 0u8)
}
fn f2(a0: Option<u8>, a1: u8, a2: Option<D>) -> &'static str {
    p("")
}
fn f3(a0: u8, a1: (u8, u8)) -> D {
    mk(once(|| 0u8))
}
fn f4(a0: u8, a1: Option<i32>) -> Vec<E> {
    ({ let mut v8: Vec<E> = Vec::new(); v8.push(once(|| E::A(D(3)))); v8 })
}
fn f5() -> usize {
    (if !true { if let Some(v12) = None::<(usize, bool)> { let mut v13: (D, u8) = (D(3), 6u8);
    if let Some(v14) = Some(E::C) { if let Some(v15) = Some(false) { if v15 { v13 = (D(6), 2u8);
    let mut v16: usize = 7usize; } else { if true { return 4usize; } }
    let v18 = |v17: u8| { show!(0); let _ = E::C; E::C }; let _ = v18(6u8); let _ = v18(2); }
    show!(6); } } if false { let v19: P = P { a: D(5), b: 5, c: D(15) };
    let _ = D(1); } 5usize } else { let v21 = |v20: u8| { if false { show!("yy");
    show!(4usize); } Vec::<E>::new() }; let _ = v21(3u8); let _ = v21(0); 2usize })
}
fn main() {
    show!("f0"); let _ = f0((false && false), "yy", D(0));
    show!("f0"); let _ = f0(((3u8) == (1u8)), "", D(8));
    show!("f0"); let _ = f0((if true { false } else { true }), "x", D(4));
    show!("f0"); let _ = f0(({ show!(6u8); true }), "", D(0));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if false { Some(4u8) } else { None::<u8> }), 5u8, Some(D(5)));
    show!("f2"); let _ = f2((Some(5u8)).map(|v2| 0u8), 3u8, Some(D(4)));
    show!("f2"); let _ = f2(None::<u8>, (match None::<Vec<P>> { Some(v3) => 7u8, None => 0u8 }), None::<D>);
    show!("f2"); let _ = f2(app(|_| Some(5u8), 7u8), (match E::C { E::A(v4) => 4u8, E::B(v5, v6) if v6 => 8u8, _ => 1u8 }), Some(D(3)));
    show!("f3"); let _ = f3(((8usize) as u8), (2u8, 1u8));
    show!("f3"); let _ = f3(({ let _ = Some(D(8)); let _ = E::A(D(3)); 7u8 }), (4u8, 3u8));
    show!("f3"); let _ = f3(((2u8) * 1u8 % 20), pick(false, (2u8, 6u8), (3u8, 7u8)));
    show!("f3"); let _ = f3(0u8, (match Some(D(8)) { Some(v7) => (4u8, 0u8), None => (1u8, 2u8) }));
    show!("f4"); let _ = f4(((4u8) * 5u8 % 20), Some(1));
    show!("f4"); let _ = f4(((3u8) * 7u8 % 20), once(|| Some(8)));
    show!("f4"); let _ = f4(((7u8 + 6u8) % 60), Some(4));
    show!("f4"); let _ = f4(p(5u8), (match E::B(4, false) { E::A(v9) => None::<i32>, E::B(v10, v11) if v11 => None::<i32>, _ => Some(5) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

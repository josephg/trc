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
fn f0(a0: bool, a1: (usize, &'static str)) -> P {
    let mut v1: D = D(pick(a0, ((6u8 + 8u8) % 60), (if true { 0u8 } else { let _ = E::B(pick(a0, ((8u8 + 8u8) % 60), (P { a: D(1), b: 1, c: D(11) }).b), a0); 7u8 })));
    P { a: D(1), b: 1, c: D(11) }
}
fn f1(a0: Vec<&'static str>, a1: usize, a2: P) -> usize {
    if let Some(v3) = Some(D(3u8)) { let mut v4: E = E::B(app(|_| (P { a: D(3), b: 3, c: D(13) }).b, 3u8), true);
    let _ = Vec::<u8>::new(); }
    7usize
}
fn f2() -> D {
    let v14: bool = ((if true { 7 } else { let mut v13: bool = ((8u8) == ((5usize) as u8)); 8 }) < 5);
    D(7)
}
fn f3() -> D {
    D(p(6u8))
}
fn f4(a0: bool, a1: P, a2: bool) -> E {
    ({ if let Some(v15) = Some(7usize) {  } E::B(4, false) })
}
fn f5() -> D {
    if let Some(v17) = Some(Some(P { a: D(0), b: 0, c: D(10) })) { if true { let mut v18: u8 = 4u8;
    let mut v19: E = E::B(7, true); } }
    D(8)
}
fn main() {
    show!("f0"); let _ = f0((match None::<i32> { Some(v2) => true, None => false }), (2usize, ""));
    show!("f0"); let _ = f0((if true { let _ = D(1); true } else { false }), (2usize, ""));
    show!("f0"); let _ = f0(((6u8) < (7u8)), (8usize, ""));
    show!("f0"); let _ = f0(pick(false, true, false), (7usize, "x"));
    show!("f1"); let _ = f1(({ let v5: usize = 2usize; let mut v6: Option<E> = Some(E::C); Vec::<&'static str>::new() }), 6usize, P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1(({ let mut v7: Vec<&'static str> = Vec::new(); v7.push(""); v7 }), (match E::A(D(6)) { E::A(v8) => 8usize, E::B(v9, v10) if v10 => 0usize, _ => 3usize }), P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1(({ let mut v11: Vec<&'static str> = Vec::new(); v11.push("x"); v11 }), ("").len(), P { a: D(5), b: 5, c: D(15) });
    show!("f1"); let _ = f1(({ let mut v12: Vec<&'static str> = Vec::new(); v12.push("x"); v12 }), p(3usize), P { a: D(4), b: 4, c: D(14) });
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(once(|| false), f0(true, (2usize, "")), true);
    show!("f4"); let _ = f4(app(|_| true, 8u8), pick(false, P { a: D(3), b: 3, c: D(13) }, P { a: D(4), b: 4, c: D(14) }), true);
    show!("f4"); let _ = f4(({ true }), (match None::<u8> { Some(v16) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(4), b: 4, c: D(14) } }), true);
    show!("f4"); let _ = f4(pick(false, true, false), P { a: D(4), b: 4, c: D(14) }, true);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

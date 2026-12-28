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
fn f0(a0: Vec<E>, a1: (D, bool)) -> Vec<&'static str> {
    let mut v3: usize = (if ((match None::<u8> { Some(v1) => 7, None => 1 }) < 4) { let _ = Vec::<bool>::new(); 5usize } else { let v2: bool = false; 8usize });
    Vec::<&'static str>::new()
}
fn f1(a0: P, a1: usize, a2: D) -> D {
    a2
}
fn f2(a0: &'static str) -> (u8, E) {
    (pick(false, 2u8, 4u8), E::B(7, true))
}
fn f3(a0: Vec<i32>, a1: E) -> D {
    mk(((1u8 + 7u8) % 60))
}
fn f4(a0: usize, a1: E) -> i32 {
    let mut v21: P = (if !(app(|_| true, 6u8)) { P { c: (match a1 { E::A(v18) => D(3), E::B(v19, v20) if v20 => D(0), _ => D(6) }), b: ((4u8 + 3u8) % 60), a: D(7) } } else { P { a: D(6), b: 6, c: D(16) } });
    0
}
fn f5() -> Vec<u8> {
    show!(pick(((match Some(("yy", P { a: D(3), b: 3, c: D(13) })) { Some(v24) => 4u8, None => 1u8 }) < (1u8)), "yy", "x"));
    Vec::<u8>::new()
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v4) => Vec::<E>::new(), E::B(v5, v6) if v6 => Vec::<E>::new(), _ => Vec::<E>::new() }), (D(0), false));
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v7) => Vec::<E>::new(), E::B(v8, v9) if v9 => Vec::<E>::new(), _ => Vec::<E>::new() }), (D(3), false));
    show!("f0"); let _ = f0(({ let mut v10: Vec<E> = Vec::new(); v10.push(E::C); v10 }), (D(5), false));
    show!("f0"); let _ = f0(app(|_| Vec::<E>::new(), 1u8), (D(4), false));
    show!("f1"); let _ = f1(P { a: D(7), b: 7, c: D(17) }, ((0u8) as usize), D(8));
    show!("f1"); let _ = f1(({ let mut v11: u8 = 8u8; P { a: D(3), b: 3, c: D(13) } }), 2usize, D(4));
    show!("f1"); let _ = f1(once(|| P { a: D(1), b: 1, c: D(11) }), (match E::B(1, false) { E::A(v12) => 6usize, E::B(v13, v14) if v14 => 0usize, _ => 8usize }), D(4));
    show!("f1"); let _ = f1(P { c: D(7), b: 0u8, a: D(1) }, 1usize, D(7));
    show!("f2"); let _ = f2(p("x"));
    show!("f2"); let _ = f2((if true { "" } else { "" }));
    show!("f2"); let _ = f2(p("yy"));
    show!("f2"); let _ = f2(({ "" }));
    show!("f3"); let _ = f3((match Some(P { a: D(5), b: 5, c: D(15) }) { Some(v15) => Vec::<i32>::new(), None => Vec::<i32>::new() }), E::A(D(3)));
    show!("f3"); let _ = f3(Vec::<i32>::new(), ({ let mut v16: Vec<Vec<D>> = Vec::<Vec<D>>::new(); E::B(7, true) }));
    show!("f3"); let _ = f3(pick(true, Vec::<i32>::new(), Vec::<i32>::new()), E::C);
    show!("f3"); let _ = f3(Vec::<i32>::new(), (if true { if false { let _ = Vec::<D>::new(); } else { let _ = Vec::<E>::new(); } E::B(7, true) } else { let v17: u8 = 7u8; E::A(D(6)) }));
    show!("f4"); let _ = f4(("").len(), E::A(D(2)));
    show!("f4"); let _ = f4(("yy").len(), E::A(D(7)));
    show!("f4"); let _ = f4(({ let v22: Option<u8> = Some(3u8); let _ = None::<u8>; 5usize }), E::C);
    show!("f4"); let _ = f4(((8usize) * 0usize % 20), (match None::<u8> { Some(v23) => E::C, None => E::C }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

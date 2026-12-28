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
fn f0(a0: Vec<E>) -> &'static str {
    (match E::B(3u8, false) { E::A(v1) => "", E::B(v2, v3) if v3 => "x", _ => "" })
}
fn f1() -> i32 {
    let v7 = |v6: u8| { show!((match E::A(D(6)) { E::A(v8) => false, E::B(v9, v10) if v10 => v10, _ => false })); v6 }; let _ = v7(8u8); let _ = v7(7);
    5
}
fn f2(a0: (u8, usize)) -> P {
    pick(((6usize) < (3usize)), P { a: D(0), b: 0, c: D(10) }, P { a: D(5), b: 5, c: D(15) })
}
fn f3(a0: bool, a1: P, a2: D) -> (u8, bool) {
    let mut v15: bool = a0;
    let mut v22: (Option<D>, bool) = (pick((if true { let _ = a2; if true { if a0 { return (4u8, true); } } false } else { let v17 = |v16: u8| { let mut v18: &'static str = "x"; for v19 in 0..3u8 { show!(7usize);
    let v20: Vec<E> = Vec::<E>::new(); } Some(D(4)) }; let _ = v17(0u8); let _ = v17(6); if let Some(v21) = Some(D(8)) { v15 = true; } v15 }), Some(D(4)), Some(D(5))), false);
    (1u8, true)
}
fn f4() -> Vec<bool> {
    let mut v29: bool = app(|_| ((p(2)) == ({ let v28: (D, Vec<D>) = (pick(true, D(5), D(5)), ({ let mut v27: Vec<D> = Vec::new(); v27.push(D(7)); v27 })); 2 })), 2u8);
    Vec::<bool>::new()
}
fn f5(a0: usize, a1: Vec<usize>) -> Vec<P> {
    ({ let mut v30: Vec<P> = Vec::new(); v30.push(({ P { a: D(7), b: 7, c: D(17) } })); v30 })
}
fn main() {
    show!("f0"); let _ = f0((match None::<Vec<i32>> { Some(v4) => Vec::<E>::new(), None => Vec::<E>::new() }));
    show!("f0"); let _ = f0(({ let mut v5: Vec<E> = Vec::new(); v5.push(E::B(1, false)); v5 }));
    show!("f0"); let _ = f0(Vec::<E>::new());
    show!("f0"); let _ = f0(pick(true, Vec::<E>::new(), Vec::<E>::new()));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if false { show!(0); (8u8, 3usize) } else { let v11: (u8, u8) = (4u8, 1u8); (4u8, 1usize) }));
    show!("f2"); let _ = f2((8u8, 6usize));
    show!("f2"); let _ = f2((if true { let v12: Option<u8> = Some(8u8); let v13: P = P { a: D(1), b: 1, c: D(11) }; (7u8, 3usize) } else { let v14: (D, &'static str) = (D(2), "x"); (2u8, 8usize) }));
    show!("f2"); let _ = f2((8u8, 4usize));
    show!("f3"); let _ = f3((true && true), P { a: D(8), b: 8, c: D(18) }, D(2));
    show!("f3"); let _ = f3((match E::A(D(6)) { E::A(v23) => true, E::B(v24, v25) if v25 => v25, _ => false }), P { a: D(8), b: 8, c: D(18) }, D(8));
    show!("f3"); let _ = f3((if true { let v26: Option<i32> = Some(7); false } else { true }), P { a: D(5), b: 5, c: D(15) }, D(5));
    show!("f3"); let _ = f3(((8u8) < (7u8)), P { a: D(7), b: 7, c: D(17) }, D(1));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(once(|| 4usize), pick(true, Vec::<usize>::new(), Vec::<usize>::new()));
    show!("f5"); let _ = f5((match Some((D(1), D(0))) { Some(v31) => 8usize, None => 5usize }), Vec::<usize>::new());
    show!("f5"); let _ = f5(("yy").len(), ({ let mut v32: Vec<usize> = Vec::new(); v32.push(0usize); v32 }));
    show!("f5"); let _ = f5(app(|_| 8usize, 1u8), ({ Vec::<usize>::new() }));
}

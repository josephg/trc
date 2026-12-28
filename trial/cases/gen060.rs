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
fn f0(a0: D) -> bool {
    if let Some(v3) = ((Some(0u8)).map(|v2| 1u8)).map(|v1| ((4usize) < (1usize))) { let mut v7: usize = (match E::B(1, false) { E::A(v4) => 6usize, E::B(v5, v6) if v6 => 4usize, _ => 6usize });
    v7 = 2usize; }
    true
}
fn f1(a0: Option<u8>) -> u8 {
    ({ if true { return 1u8; } 7u8 })
}
fn f2() -> usize {
    ((4usize) * 2usize % 20)
}
fn f3(a0: Vec<usize>, a1: (D, D), a2: Option<usize>) -> (D, P) {
    (match app(|_| E::A(D(0)), 0u8) { E::A(v11) => (D(6), P { a: D(0), b: 0, c: D(10) }), E::B(v12, v13) if v13 => (D(4), P { a: D(1), b: 1, c: D(11) }), _ => (D(2), P { a: D(4), b: 4, c: D(14) }) })
}
fn f4(a0: u8, a1: D) -> i32 {
    show!(((match Some(D(1)) { Some(v20) => (if true { for v21 in 0..2u8 { if let Some(v22) = None::<bool> { let mut v23: i32 = 5;
    let mut v24: P = P { a: D(0), b: 0, c: D(10) }; }
    let mut v25: i32 = 6; } false } else { let v27 = |v26: u8| { let mut v28: Vec<usize> = Vec::<usize>::new(); (0usize, "x") }; let _ = v27(6u8); let _ = v27(6); let v29: i32 = 3; true }), None => true }) || false));
    5
}
fn f5(a0: u8, a1: D, a2: i32) -> Option<E> {
    let mut v36: Vec<usize> = (if (match E::A(D(3)) { E::A(v32) => true, E::B(v33, v34) if v34 => true, _ => false }) { if true { return None::<E>; } let v35: E = E::A(D(0)); Vec::<usize>::new() } else { Vec::<usize>::new() });
    None::<E>
}
fn main() {
    show!("f0"); let _ = f0(pick(true, D(5), D(3)));
    show!("f0"); let _ = f0(mk(0u8));
    show!("f0"); let _ = f0((P { a: D(8), b: 8, c: D(18) }).a);
    show!("f0"); let _ = f0(mk(6u8));
    show!("f1"); let _ = f1(Some(3u8));
    show!("f1"); let _ = f1(Some(2u8));
    show!("f1"); let _ = f1(({ let mut v8: Option<usize> = None::<usize>; let v9: u8 = 0u8; Some(5u8) }));
    show!("f1"); let _ = f1((None::<u8>).map(|v10| v10));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match E::A(D(6)) { E::A(v14) => Vec::<usize>::new(), E::B(v15, v16) if v16 => Vec::<usize>::new(), _ => Vec::<usize>::new() }), (D(1), D(7)), Some(6usize));
    show!("f3"); let _ = f3(({ let mut v17: Vec<usize> = Vec::new(); v17.push(2usize); v17 }), (match Some(Some(7)) { Some(v18) => (D(2), D(2)), None => (D(4), D(8)) }), Some(2usize));
    show!("f3"); let _ = f3(Vec::<usize>::new(), ({ (D(1), D(1)) }), None::<usize>);
    show!("f3"); let _ = f3((if false { let mut v19: D = D(7); let _ = D(5); Vec::<usize>::new() } else { let _ = D(4); Vec::<usize>::new() }), (D(1), D(5)), None::<usize>);
    show!("f4"); let _ = f4((D(1)).eat(), ({ D(1) }));
    show!("f4"); let _ = f4(((8u8) * 2u8 % 20), mk(6u8));
    show!("f4"); let _ = f4((match Some(D(3)) { Some(v30) => 8u8, None => 6u8 }), D(7));
    show!("f4"); let _ = f4((match None::<E> { Some(v31) => 8u8, None => 1u8 }), D(2));
    show!("f5"); let _ = f5(((0u8 + 7u8) % 60), D(6), 3);
    show!("f5"); let _ = f5((match None::<u8> { Some(v37) => v37, None => 3u8 }), D(5), 6);
    show!("f5"); let _ = f5(((0u8) * 1u8 % 20), ({ let _ = P { a: D(2), b: 2, c: D(12) }; D(6) }), 7);
    show!("f5"); let _ = f5(app(|_| 2u8, 4u8), (match None::<E> { Some(v38) => D(4), None => D(6) }), 6);
}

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
fn f0() -> bool {
    (((8u8) == (7u8)) || true)
}
fn f1(a0: D, a1: u8, a2: D) -> D {
    a0
}
fn f2(a0: usize, a1: Vec<D>) -> Option<u8> {
    let mut v4: Option<Vec<P>> = Some(({ let mut v3: Vec<P> = Vec::new(); v3.push(P { a: D(2), b: 2, c: D(12) }); v3 }));
    for v5 in 0..4u8 { let _ = Some(D(7u8));
    let mut v6: Vec<usize> = Vec::<usize>::new(); }
    Some(1u8)
}
fn f3(a0: bool) -> i32 {
    ((7usize) as i32)
}
fn f4(a0: Vec<u8>, a1: usize, a2: u8) -> Option<D> {
    Some(mk(3u8))
}
fn f5(a0: D, a1: Vec<u8>, a2: Option<bool>) -> usize {
    if f0() { return (match None::<Vec<E>> { Some(v17) => 7usize, None => 5usize }); }
    let v18: E = app(|_| E::A((P { a: D(7), b: 7, c: D(17) }).a), 5u8);
    if let Some(v22) = (match E::B(4u8, true) { E::A(v19) => None::<usize>, E::B(v20, v21) if v21 => Some(6usize), _ => Some(7usize) }) { if let Some(v23) = Some((7, "")) { let mut v24: &'static str = "yy";
    if let Some(v25) = a2 { if v25 { return 6usize; }
    let _ = E::C; } }
    let mut v26: Vec<bool> = Vec::<bool>::new(); }
    3usize
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(once(|| D(6)), (match None::<u8> { Some(v1) => v1, None => 8u8 }), D(1));
    show!("f1"); let _ = f1(D(3u8), ((1usize) as u8), D(7));
    show!("f1"); let _ = f1((if false { let v2: Option<usize> = None::<usize>; D(7) } else { D(5) }), 1u8, D(3));
    show!("f1"); let _ = f1(D(5), 7u8, D(7));
    show!("f2"); let _ = f2(1usize, ({ let mut v7: Vec<D> = Vec::new(); v7.push(D(6)); v7 }));
    show!("f2"); let _ = f2(((0usize) * 4usize % 20), ({ let mut v8: Vec<D> = Vec::new(); v8.push(D(5)); v8 }));
    show!("f2"); let _ = f2(6usize, ({ show!(7u8); Vec::<D>::new() }));
    show!("f2"); let _ = f2(("x").len(), ({ let mut v9: Vec<D> = Vec::new(); v9.push(D(1)); v9 }));
    show!("f3"); let _ = f3((true && false));
    show!("f3"); let _ = f3((true || true));
    show!("f3"); let _ = f3(pick(true, true, true));
    show!("f3"); let _ = f3(app(|_| true, 4u8));
    show!("f4"); let _ = f4(Vec::<u8>::new(), ({ show!(1usize); 0usize }), 6u8);
    show!("f4"); let _ = f4(({ let mut v10: Vec<u8> = Vec::new(); v10.push(4u8); v10 }), (5 as usize), 7u8);
    show!("f4"); let _ = f4(({ let mut v11: Vec<u8> = Vec::new(); v11.push(3u8); v11 }), (match E::A(D(0)) { E::A(v12) => 5usize, E::B(v13, v14) if v14 => 7usize, _ => 2usize }), 6u8);
    show!("f4"); let _ = f4(({ let mut v15: Vec<u8> = Vec::new(); v15.push(3u8); v15 }), ({ let _ = None::<usize>; if true { let mut v16: i32 = 6;
    show!(true); } 6usize }), 8u8);
    show!("f5"); let _ = f5(f1(D(4), 0u8, D(0)), Vec::<u8>::new(), None::<bool>);
    show!("f5"); let _ = f5((if true { show!(false); D(8) } else { D(8) }), Vec::<u8>::new(), Some(true));
    show!("f5"); let _ = f5(({ D(5) }), ({ let mut v27: Vec<u8> = Vec::new(); v27.push(0u8); v27 }), Some(true));
    show!("f5"); let _ = f5(once(|| D(5)), ({ let mut v28: Vec<u8> = Vec::new(); v28.push(2u8); v28 }), Some(false));
}

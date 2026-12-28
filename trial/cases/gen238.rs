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
fn f0() -> D {
    show!(7);
    for v1 in 0..4u8 { show!(pick(false, 3usize, 3usize)); }
    D(1)
}
fn f1(a0: usize) -> D {
    let mut v2: &'static str = p("");
    if let Some(v3) = pick(pick(true, true, true), Some(2), None::<i32>) { let v5 = |v4: u8| { (1usize, 3u8) }; let _ = v5(2u8); let _ = v5(8);
    let _ = D(4); }
    D(5)
}
fn f2(a0: usize, a1: P, a2: (E, E)) -> &'static str {
    for v6 in 0..3u8 { let v7: u8 = pick(((v6 < (5u8)) && (8 < 3)), 7u8, 1u8); }
    "x"
}
fn f3() -> P {
    if let Some(v8) = Some(P { c: D(3), b: 2u8, a: D(4) }) { let _ = D(8);
    let mut v9: Vec<&'static str> = Vec::<&'static str>::new(); }
    P { a: D(4), b: 4, c: D(14) }
}
fn f4() -> usize {
    let v14: i32 = ({ let mut v10: i32 = ((if false { let _ = app(|_| once(|| P { c: D(6), b: 0u8, a: D(1) }), 1u8); 8usize } else { 0usize }) as i32); (match E::A(D(1)) { E::A(v11) => v10, E::B(v12, v13) if v13 => 2, _ => 7 }) });
    7usize
}
fn f5(a0: Vec<D>, a1: Vec<P>, a2: Option<E>) -> E {
    for v15 in 0..2u8 { show!(v15);
    show!(((a1.len() + ((6usize) * 8usize % 20)) % 60)); }
    E::B(1, false)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(pick(true, 6usize, 7usize));
    show!("f1"); let _ = f1(((2usize) * 1usize % 20));
    show!("f1"); let _ = f1(pick(true, 8usize, 7usize));
    show!("f1"); let _ = f1(once(|| 7usize));
    show!("f2"); let _ = f2(("").len(), P { a: D(0), b: 0, c: D(10) }, (E::A(D(6)), E::B(7, true)));
    show!("f2"); let _ = f2(((1usize + 7usize) % 60), P { a: D(0), b: 0, c: D(10) }, (E::A(D(0)), E::C));
    show!("f2"); let _ = f2(5usize, P { c: D(6), b: 5u8, a: D(7) }, (E::B(7, true), E::B(4, false)));
    show!("f2"); let _ = f2(("x").len(), P { c: D(5), b: 5u8, a: D(5) }, (E::C, E::C));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ let mut v16: Vec<D> = Vec::new(); v16.push(D(8)); v16 }), ({ let mut v17: Vec<P> = Vec::new(); v17.push(P { a: D(5), b: 5, c: D(15) }); v17 }), None::<E>);
    show!("f5"); let _ = f5(({ let mut v18: Vec<D> = Vec::new(); v18.push(D(1)); v18 }), ({ let mut v19: Vec<P> = Vec::new(); v19.push(P { a: D(3), b: 3, c: D(13) }); v19 }), Some(E::A(D(6))));
    show!("f5"); let _ = f5(({ let mut v20: Vec<D> = Vec::new(); v20.push(D(1)); v20 }), ({ let mut v21: Vec<P> = Vec::new(); v21.push(P { a: D(6), b: 6, c: D(16) }); v21 }), Some(E::C));
    show!("f5"); let _ = f5((if true { show!(2usize); Vec::<D>::new() } else { Vec::<D>::new() }), Vec::<P>::new(), None::<E>);
}

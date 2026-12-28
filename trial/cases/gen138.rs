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
fn f0() -> usize {
    show!(pick(((if true { true } else { let _ = P { a: D(3), b: 3, c: D(13) }; true }) || true), 4usize, 1usize));
    4usize
}
fn f1(a0: Vec<P>, a1: Vec<D>, a2: Vec<&'static str>) -> u8 {
    1u8
}
fn f2() -> (D, P) {
    (D(0), (match E::C { E::A(v6) => P { a: D(2), b: 2, c: D(12) }, E::B(v7, v8) if v8 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(0), b: 0, c: D(10) } }))
}
fn f3(a0: (P, D)) -> usize {
    show!((if (((8u8) as usize) < ((2usize) * 8usize % 20)) { 0 } else { let _ = ({ let mut v9: Vec<P> = Vec::new(); v9.push(P { c: mk(3u8), b: pick(false, 0u8, 7u8), a: (if false { D(5) } else { D(2) }) }); v9 }); ({ app(|_| 4, 2u8) }) }));
    6usize
}
fn f4(a0: bool) -> u8 {
    app(|_| f1(Vec::<P>::new(), Vec::<D>::new(), Vec::<&'static str>::new()), 8u8)
}
fn f5(a0: bool) -> i32 {
    once(|| pick(a0, 2, 8))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let mut v1: Vec<P> = Vec::new(); v1.push(P { a: D(3), b: 3, c: D(13) }); v1 }), ({ let mut v2: Vec<D> = Vec::new(); v2.push(D(0)); v2 }), Vec::<&'static str>::new());
    show!("f1"); let _ = f1(({ let mut v3: Vec<P> = Vec::new(); v3.push(P { a: D(5), b: 5, c: D(15) }); v3 }), pick(false, Vec::<D>::new(), Vec::<D>::new()), Vec::<&'static str>::new());
    show!("f1"); let _ = f1(once(|| Vec::<P>::new()), (match Some(D(5)) { Some(v4) => Vec::<D>::new(), None => Vec::<D>::new() }), Vec::<&'static str>::new());
    show!("f1"); let _ = f1(Vec::<P>::new(), ({ let mut v5: Vec<D> = Vec::new(); v5.push(D(2)); v5 }), Vec::<&'static str>::new());
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((P { a: D(6), b: 6, c: D(16) }, D(5)));
    show!("f3"); let _ = f3((P { a: D(1), b: 1, c: D(11) }, D(7)));
    show!("f3"); let _ = f3((if false { let v11 = |v10: u8| { let mut v12: Vec<Option<E>> = Vec::<Option<E>>::new(); "x" }; let _ = v11(2u8); let _ = v11(6); show!("x"); (P { a: D(5), b: 5, c: D(15) }, D(3)) } else { let v14 = |v13: u8| { D(7) }; let _ = v14(2u8); let _ = v14(6); (P { a: D(0), b: 0, c: D(10) }, D(6)) }));
    show!("f3"); let _ = f3((P { a: D(7), b: 7, c: D(17) }, D(2)));
    show!("f4"); let _ = f4((match E::C { E::A(v15) => true, E::B(v16, v17) if v17 => v17, _ => true }));
    show!("f4"); let _ = f4(true);
    show!("f4"); let _ = f4((match E::B(7, true) { E::A(v18) => false, E::B(v19, v20) if v20 => true, _ => false }));
    show!("f4"); let _ = f4(true);
    show!("f5"); let _ = f5((if true { show!(8usize); if true { let v22 = |v21: u8| { let v24 = |v23: u8| { for v25 in 0..3u8 { let v26: u8 = v23;
    let v27: usize = 7usize; } D(3) }; let _ = v24(8u8); let _ = v24(0); v21 }; let _ = v22(0u8); let _ = v22(3);
    let _ = Vec::<&'static str>::new(); } else { let _ = D(4); } false } else { let mut v28: bool = true; let _ = None::<D>; v28 }));
    show!("f5"); let _ = f5(!true);
    show!("f5"); let _ = f5(false);
    show!("f5"); let _ = f5(pick(true, false, true));
}

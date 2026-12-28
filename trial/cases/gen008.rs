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
fn f0(a0: Vec<usize>, a1: usize) -> Option<P> {
    ({ Some(P { a: D(1), b: 1, c: D(11) }) })
}
fn f1() -> Option<u8> {
    once(|| app(|_| Some(6u8), 5u8))
}
fn f2(a0: Option<P>, a1: bool) -> D {
    (match (None::<u8>).map(|v3| v3) { Some(v4) => D(8), None => D(0) })
}
fn f3(a0: u8) -> D {
    let v7 = |v6: u8| { E::A((if true { if (if (v6 < v6) { let mut v8: usize = (((("").len()) * 8usize % 20) * 4usize % 20); (if false { let mut v9: P = P { a: D(0), b: 0, c: D(10) }; false } else { let mut v10: u8 = a0; show!(3u8); false }) } else { for v11 in 0..2u8 { show!(8);
    let _ = D(0); } false }) { let v12: Option<D> = Some(D(4));
    let _ = D(8); } else { if true { let v14 = |v13: u8| { let mut v15: bool = false; Vec::<usize>::new() }; let _ = v14(8u8); let _ = v14(8);
    let v16: D = D(1); } else { let mut v17: Option<Vec<D>> = None::<Vec<D>>; } } D(7) } else { D(8) })) }; let _ = v7(7u8); let _ = v7(7);
    D(1)
}
fn f4(a0: P) -> i32 {
    pick(true, 1, 1)
}
fn f5(a0: P) -> i32 {
    pick((if true { if false { let _ = P { a: D(7), b: 7, c: D(17) }; } else { let mut v20: Vec<D> = Vec::<D>::new(); } false } else { true }), 4, 3)
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v1: Vec<usize> = Vec::new(); v1.push(0usize); v1 }), ("").len());
    show!("f0"); let _ = f0(pick(false, Vec::<usize>::new(), Vec::<usize>::new()), 0usize);
    show!("f0"); let _ = f0(pick(true, Vec::<usize>::new(), Vec::<usize>::new()), 4usize);
    show!("f0"); let _ = f0(({ let mut v2: Vec<usize> = Vec::new(); v2.push(4usize); v2 }), 2usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match None::<u8> { Some(v5) => None::<P>, None => None::<P> }), true);
    show!("f2"); let _ = f2(Some(P { a: D(7), b: 7, c: D(17) }), ({ true }));
    show!("f2"); let _ = f2(f0(Vec::<usize>::new(), 8usize), false);
    show!("f2"); let _ = f2(Some(P { a: D(6), b: 6, c: D(16) }), ((2usize) == (6usize)));
    show!("f3"); let _ = f3((if false { let mut v18: (P, P) = (P { a: D(0), b: 0, c: D(10) }, P { a: D(3), b: 3, c: D(13) }); 4u8 } else { let mut v19: &'static str = "yy"; 0u8 }));
    show!("f3"); let _ = f3(risk(0u8));
    show!("f3"); let _ = f3(once(|| 8u8));
    show!("f3"); let _ = f3((P { a: D(8), b: 8, c: D(18) }).b);
    show!("f4"); let _ = f4(P { c: D(3), b: 3u8, a: D(0) });
    show!("f4"); let _ = f4(P { c: D(4), b: 5u8, a: D(4) });
    show!("f4"); let _ = f4(P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4(P { c: D(4), b: 8u8, a: D(1) });
    show!("f5"); let _ = f5((if true { P { a: D(1), b: 1, c: D(11) } } else { P { a: D(1), b: 1, c: D(11) } }));
    show!("f5"); let _ = f5(P { c: D(3), b: 1u8, a: D(4) });
    show!("f5"); let _ = f5((if true { let _ = P { a: D(8), b: 8, c: D(18) }; let v22 = |v21: u8| { let _ = D(0); Vec::<bool>::new() }; let _ = v22(3u8); let _ = v22(0); P { a: D(7), b: 7, c: D(17) } } else { P { a: D(8), b: 8, c: D(18) } }));
    show!("f5"); let _ = f5(P { c: D(3), b: 3u8, a: D(2) });
}

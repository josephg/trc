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
fn f0(a0: u8) -> (&'static str, E) {
    (if once(|| true) { let v1: Vec<i32> = Vec::<i32>::new(); let mut v2: &'static str = "x"; ("x", E::B(4, false)) } else { let _ = P { a: D(3), b: 3, c: D(13) }; if true { return ("x", E::B(4, false)); } ("yy", E::B(7, true)) })
}
fn f1(a0: (D, u8)) -> i32 {
    show!(p("x"));
    (if (false || false) { let _ = E::B(1, false); let mut v4: D = D(8); 0 } else { let v6 = |v5: u8| { let mut v7: ((P, u8), D) = ((P { a: D(7), b: 7, c: D(17) }, 8u8), D(5)); (D(4), D(3)) }; let _ = v6(4u8); let _ = v6(4); 5 })
}
fn f2(a0: (P, D), a1: u8) -> D {
    (match Some(2usize) { Some(v8) => D(2), None => D(8) })
}
fn f3(a0: Vec<D>, a1: (u8, i32), a2: Vec<D>) -> E {
    (match Some(D(3)) { Some(v12) => E::A(v12), None => E::A(D(6)) })
}
fn f4(a0: u8) -> (u8, u8) {
    let mut v18: E = pick((if (match None::<usize> { Some(v17) => false, None => true }) { (false || true) } else { show!(a0); false }), E::C, E::A(D(3)));
    (0u8, 4u8)
}
fn f5(a0: P, a1: u8, a2: Vec<u8>) -> Vec<P> {
    ({ let mut v21: Vec<P> = Vec::new(); v21.push(P { a: D(8), b: 8, c: D(18) }); v21 })
}
fn main() {
    show!("f0"); let _ = f0((P { a: D(4), b: 4, c: D(14) }).b);
    show!("f0"); let _ = f0(((0u8) * 6u8 % 20));
    show!("f0"); let _ = f0(((1u8) * 4u8 % 20));
    show!("f0"); let _ = f0((if true { let mut v3: &'static str = "x"; 7u8 } else { 1u8 }));
    show!("f1"); let _ = f1((D(7), 7u8));
    show!("f1"); let _ = f1((if false { (D(1), 6u8) } else { (D(4), 8u8) }));
    show!("f1"); let _ = f1((D(0), 3u8));
    show!("f1"); let _ = f1((D(8), 1u8));
    show!("f2"); let _ = f2((P { a: D(3), b: 3, c: D(13) }, D(3)), 7u8);
    show!("f2"); let _ = f2((P { a: D(6), b: 6, c: D(16) }, D(2)), 8u8);
    show!("f2"); let _ = f2(app(|_| (P { a: D(3), b: 3, c: D(13) }, D(2)), 8u8), (match E::C { E::A(v9) => 0u8, E::B(v10, v11) if v11 => 1u8, _ => 8u8 }));
    show!("f2"); let _ = f2((P { a: D(7), b: 7, c: D(17) }, D(5)), 3u8);
    show!("f3"); let _ = f3(Vec::<D>::new(), (0u8, 3), Vec::<D>::new());
    show!("f3"); let _ = f3(({ let mut v13: Vec<D> = Vec::new(); v13.push(D(6)); v13 }), (match E::C { E::A(v14) => (6u8, 4), E::B(v15, v16) if v16 => (5u8, 6), _ => (3u8, 4) }), Vec::<D>::new());
    show!("f3"); let _ = f3(({ Vec::<D>::new() }), (7u8, 3), Vec::<D>::new());
    show!("f3"); let _ = f3(Vec::<D>::new(), (5u8, 7), Vec::<D>::new());
    show!("f4"); let _ = f4(4u8);
    show!("f4"); let _ = f4(({ let v19: usize = 1usize; let v20: u8 = 1u8; 5u8 }));
    show!("f4"); let _ = f4(({ 5u8 }));
    show!("f4"); let _ = f4(p(4u8));
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v22) => P { a: D(0), b: 0, c: D(10) }, E::B(v23, v24) if v24 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(6), b: 6, c: D(16) } }), 1u8, Vec::<u8>::new());
    show!("f5"); let _ = f5((if true { P { a: D(6), b: 6, c: D(16) } } else { P { a: D(3), b: 3, c: D(13) } }), 8u8, Vec::<u8>::new());
    show!("f5"); let _ = f5(P { a: D(0), b: 0, c: D(10) }, (match Some(D(6)) { Some(v25) => 4u8, None => 6u8 }), Vec::<u8>::new());
    show!("f5"); let _ = f5((if true { P { a: D(0), b: 0, c: D(10) } } else { let mut v26: (Option<u8>, Vec<i32>) = (Some(1u8), Vec::<i32>::new()); P { a: D(4), b: 4, c: D(14) } }), 1u8, Vec::<u8>::new());
}

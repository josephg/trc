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
fn f0(a0: D, a1: u8, a2: u8) -> D {
    a0
}
fn f1(a0: D, a1: (&'static str, bool), a2: E) -> u8 {
    if let Some(v2) = ({ Some((D(0), 4usize)) }) { show!(p("x")); }
    (match None::<i32> { Some(v3) => Some(D(5)), None => Some(D(4)) }).more()
}
fn f2(a0: P) -> E {
    let mut v8: usize = (match (match None::<D> { Some(v4) => E::B(1, false), None => E::C }) { E::A(v5) => 7usize, E::B(v6, v7) if v7 => 6usize, _ => 2usize });
    E::B(7, true)
}
fn f3(a0: i32) -> D {
    let mut v13: bool = pick(pick((true && false), (match E::A(D(6)) { E::A(v10) => false, E::B(v11, v12) if v12 => v12, _ => false }), app(|_| false, 0u8)), (false || true), ((!false) && true));
    D(0)
}
fn f4(a0: Vec<D>, a1: u8, a2: P) -> (u8, i32) {
    if !false { return (if true { (7u8, 5) } else { if false { return (1u8, 0); } show!("x"); (0u8, 1) }); }
    (1u8, 7)
}
fn f5() -> Vec<bool> {
    for v18 in 0..2u8 { let v20 = |v19: u8| { show!(""); let v21: D = D(5); "x" }; let _ = v20(0u8); let _ = v20(6);
    let _ = E::A(D(6)); }
    Vec::<bool>::new()
}
fn main() {
    show!("f0"); let _ = f0(pick(false, D(8), D(8)), 1u8, 3u8);
    show!("f0"); let _ = f0(mk(6u8), app(|_| 2u8, 3u8), 1u8);
    show!("f0"); let _ = f0(app(|_| D(6), 2u8), (if true { 4u8 } else { show!(4u8); 3u8 }), 2u8);
    show!("f0"); let _ = f0((match None::<E> { Some(v1) => D(0), None => D(3) }), 5u8, 1u8);
    show!("f1"); let _ = f1((P { a: D(7), b: 7, c: D(17) }).c, ("x", false), E::C);
    show!("f1"); let _ = f1(D(5u8), ("", false), E::B(4, false));
    show!("f1"); let _ = f1(D(5u8), ("yy", true), E::B(7, true));
    show!("f1"); let _ = f1(D(2u8), ("yy", false), E::A(D(0)));
    show!("f2"); let _ = f2(P { c: D(0), b: 2u8, a: D(8) });
    show!("f2"); let _ = f2(P { c: D(5), b: 0u8, a: D(2) });
    show!("f2"); let _ = f2(({ let v9: Vec<&'static str> = Vec::<&'static str>::new(); let _ = Vec::<u8>::new(); P { a: D(6), b: 6, c: D(16) } }));
    show!("f2"); let _ = f2(once(|| P { a: D(4), b: 4, c: D(14) }));
    show!("f3"); let _ = f3(1);
    show!("f3"); let _ = f3(0);
    show!("f3"); let _ = f3(((4usize) as i32));
    show!("f3"); let _ = f3((match Some((5usize, true)) { Some(v14) => 0, None => 5 }));
    show!("f4"); let _ = f4(pick(true, Vec::<D>::new(), Vec::<D>::new()), 8u8, P { a: D(2), b: 2, c: D(12) });
    show!("f4"); let _ = f4(({ let mut v15: Vec<D> = Vec::new(); v15.push(D(8)); v15 }), risk(6u8), P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4(({ let mut v16: Vec<D> = Vec::new(); v16.push(D(2)); v16 }), ((4u8 + 5u8) % 60), P { a: D(7), b: 7, c: D(17) });
    show!("f4"); let _ = f4((if false { show!(4u8); Vec::<D>::new() } else { let _ = P { a: D(4), b: 4, c: D(14) }; let mut v17: P = P { a: D(3), b: 3, c: D(13) }; Vec::<D>::new() }), 8u8, P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

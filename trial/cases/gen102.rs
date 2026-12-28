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
fn f0(a0: usize, a1: D, a2: i32) -> Option<u8> {
    if (true || true) { return Some(2u8); }
    Some(1u8)
}
fn f1(a0: u8) -> Vec<&'static str> {
    let v3: D = pick((if pick(true, true, true) { true } else { let mut v2: (Vec<usize>, i32) = (Vec::<usize>::new(), 4); let _ = P { a: D(0), b: 0, c: D(10) }; false }), D(5), D(5));
    Vec::<&'static str>::new()
}
fn f2(a0: u8) -> &'static str {
    let mut v10: &'static str = p("");
    let _ = mk(a0);
    v10 = v10;
    show!(p((match (match Some(E::B(1, false)) { Some(v11) => Some("yy"), None => None::<&'static str> }) { Some(v12) => 1usize, None => 0usize })));
    v10
}
fn f3() -> i32 {
    ((match E::B(7, true) { E::A(v14) => 3usize, E::B(v15, v16) if v16 => 7usize, _ => 7usize }) as i32)
}
fn f4(a0: usize, a1: P, a2: Option<&'static str>) -> usize {
    p(app(|_| a0, 1u8))
}
fn f5(a0: D, a1: &'static str) -> D {
    a0
}
fn main() {
    show!("f0"); let _ = f0(pick(true, 3usize, 0usize), D(6), 5);
    show!("f0"); let _ = f0(("x").len(), (match None::<(i32, E)> { Some(v1) => D(1), None => D(2) }), 0);
    show!("f0"); let _ = f0(((2usize + 8usize) % 60), D(8), 6);
    show!("f0"); let _ = f0(pick(false, 1usize, 4usize), D(5), 4);
    show!("f1"); let _ = f1((match E::C { E::A(v4) => 3u8, E::B(v5, v6) if v6 => 8u8, _ => 7u8 }));
    show!("f1"); let _ = f1((if false { 3u8 } else { if true { let _ = Vec::<D>::new();
    let mut v7: u8 = 1u8; } else {  } let v9 = |v8: u8| { 5u8 }; let _ = v9(4u8); let _ = v9(2); 4u8 }));
    show!("f1"); let _ = f1(risk(3u8));
    show!("f1"); let _ = f1((P { a: D(4), b: 4, c: D(14) }).b);
    show!("f2"); let _ = f2(2u8);
    show!("f2"); let _ = f2(pick(true, 5u8, 5u8));
    show!("f2"); let _ = f2((if true { let mut v13: P = P { a: D(5), b: 5, c: D(15) }; 6u8 } else { let _ = E::C; 1u8 }));
    show!("f2"); let _ = f2(risk(3u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match Some(D(8)) { Some(v17) => 6usize, None => 2usize }), P { a: D(2), b: 2, c: D(12) }, None::<&'static str>);
    show!("f4"); let _ = f4(("x").len(), P { a: D(2), b: 2, c: D(12) }, Some("yy"));
    show!("f4"); let _ = f4(((0usize) * 8usize % 20), pick(false, P { a: D(6), b: 6, c: D(16) }, P { a: D(8), b: 8, c: D(18) }), Some("yy"));
    show!("f4"); let _ = f4(((5usize + 7usize) % 60), P { a: D(1), b: 1, c: D(11) }, None::<&'static str>);
    show!("f5"); let _ = f5(D(6u8), (if false { "" } else { let mut v18: Option<D> = Some(D(0)); "" }));
    show!("f5"); let _ = f5((P { a: D(4), b: 4, c: D(14) }).a, (match None::<u8> { Some(v19) => "x", None => "yy" }));
    show!("f5"); let _ = f5(({ let v20: Option<Option<P>> = Some(Some(P { a: D(7), b: 7, c: D(17) })); D(6) }), "yy");
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v21) => D(4), E::B(v22, v23) if v23 => D(3), _ => D(1) }), "");
}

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
fn f0(a0: i32, a1: (D, usize), a2: Option<i32>) -> Option<u8> {
    if (if true { if let Some(v1) = Some(Some(D(6))) { if false { return None::<u8>; }
    let v2: D = D(8); } if let Some(v3) = a2 { let v4: u8 = 5u8;
    let v5: Option<i32> = a2; } None::<bool> } else { if true { let mut v6: E = E::A(D(0));
    let v8 = |v7: u8| { Vec::<u8>::new() }; let _ = v8(7u8); let _ = v8(4); } if let Some(v9) = None::<usize> { let v10: usize = 4usize;
    show!(7usize); } Some(true) })? { if let Some(v11) = Some(E::A(D(6))) { for v12 in 0..2u8 { let mut v13: u8 = 0u8;
    let mut v14: (&'static str, D) = ("x", D(1)); } }
    let v16 = |v15: u8| { 8usize }; let _ = v16(6u8); let _ = v16(2); }
    None::<u8>
}
fn f1(a0: P) -> u8 {
    ({ (8 as u8) })
}
fn f2(a0: i32, a1: (i32, u8), a2: i32) -> Option<D> {
    show!(a0);
    Some(D(2))
}
fn f3(a0: &'static str, a1: D) -> bool {
    if let Some(v28) = (match E::B(7, true) { E::A(v24) => (None::<u8>).map(|v27| 4usize), E::B(v25, v26) if v26 => Some(2usize), _ => Some(7usize) }) { if true { return false; }
    let v29: E = E::C; }
    false
}
fn f4() -> (D, D) {
    let _ = (0u8, once(|| D(1)));
    (D(6), D(0))
}
fn f5(a0: &'static str, a1: bool, a2: u8) -> (D, u8) {
    pick((false || false), (D(8), 5u8), (D(5), 8u8))
}
fn main() {
    show!("f0"); let _ = f0(8, (D(1), 6usize), Some(6));
    show!("f0"); let _ = f0((4 * 7 % 20), (D(7), 0usize), Some(2));
    show!("f0"); let _ = f0(8, (D(6), 2usize), None::<i32>);
    show!("f0"); let _ = f0((match None::<u8> { Some(v17) => 3, None => 3 }), (D(2), 6usize), Some(7));
    show!("f1"); let _ = f1(pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(2), b: 2, c: D(12) }));
    show!("f1"); let _ = f1(P { c: D(8), b: 6u8, a: D(1) });
    show!("f1"); let _ = f1(app(|_| P { a: D(2), b: 2, c: D(12) }, 3u8));
    show!("f1"); let _ = f1((match E::C { E::A(v18) => P { a: D(2), b: 2, c: D(12) }, E::B(v19, v20) if v20 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(3), b: 3, c: D(13) } }));
    show!("f2"); let _ = f2(p(3), (2, 0u8), 2);
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v21) => 2, E::B(v22, v23) if v23 => 0, _ => 0 }), (8, 4u8), 5);
    show!("f2"); let _ = f2(8, (7, 2u8), 2);
    show!("f2"); let _ = f2(7, (3, 4u8), 4);
    show!("f3"); let _ = f3((match None::<Option<bool>> { Some(v30) => "x", None => "yy" }), D(0));
    show!("f3"); let _ = f3((match Some(P { a: D(1), b: 1, c: D(11) }) { Some(v31) => "", None => "" }), D(8));
    show!("f3"); let _ = f3(p(""), mk(8u8));
    show!("f3"); let _ = f3(app(|_| "yy", 8u8), (match E::B(1, false) { E::A(v32) => D(3), E::B(v33, v34) if v34 => D(6), _ => D(5) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(app(|_| "x", 8u8), (false && false), 0u8);
    show!("f5"); let _ = f5(p("x"), (false && false), 6u8);
    show!("f5"); let _ = f5((match None::<P> { Some(v35) => "x", None => "yy" }), true, 1u8);
    show!("f5"); let _ = f5(app(|_| "x", 3u8), (true || true), 0u8);
}

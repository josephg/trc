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
fn f0(a0: P, a1: usize) -> Option<E> {
    Some((None::<E>)?)
}
fn f1(a0: &'static str) -> E {
    show!(pick(pick((if false { for v2 in 0..2u8 { if let Some(v3) = Some(Some(0u8)) { show!(true);
    if let Some(v4) = None::<u8> { if false { let v5: (usize, D) = (6usize, D(5));
    if true { let mut v6: u8 = 5u8;
    let _ = E::A(D(3)); } else {  } }
    let v8 = |v7: u8| { show!(3u8); show!(3u8); 8u8 }; let _ = v8(7u8); let _ = v8(1); } }
    for v9 in 0..3u8 { show!(2u8);
    if let Some(v10) = Some(None::<u8>) {  } } } false } else { false }), false, true), "yy", a0));
    E::B(1, false)
}
fn f2() -> (i32, usize) {
    if ((3usize) < (7usize)) { return (0, 4usize); }
    (1, 1usize)
}
fn f3(a0: Option<&'static str>) -> Option<bool> {
    if let Some(v17) = Some(app(|_| D(3), 0u8)) { let v18: D = v17;
    let _ = D(1); }
    None::<bool>
}
fn f4(a0: bool, a1: (E, usize)) -> (D, &'static str) {
    let v23: u8 = (P { c: mk(7u8), b: ((7u8 + 5u8) % 60), a: D(1u8) }).b;
    let mut v24: u8 = once(|| v23);
    v24 = v23;
    (D(4u8), "x")
}
fn f5() -> Vec<u8> {
    let mut v29: D = ({ (match E::A(D(2)) { E::A(v26) => D(1), E::B(v27, v28) if v28 => D(8), _ => D(7) }) });
    Vec::<u8>::new()
}
fn main() {
    show!("f0"); let _ = f0((if false { let v1: (usize, i32) = (5usize, 2); P { a: D(5), b: 5, c: D(15) } } else { P { a: D(4), b: 4, c: D(14) } }), 5usize);
    show!("f0"); let _ = f0(P { c: D(7), b: 5u8, a: D(8) }, 4usize);
    show!("f0"); let _ = f0(P { c: D(1), b: 4u8, a: D(2) }, 0usize);
    show!("f0"); let _ = f0(P { c: D(1), b: 7u8, a: D(6) }, 4usize);
    show!("f1"); let _ = f1((match Some(Some("yy")) { Some(v11) => "x", None => "x" }));
    show!("f1"); let _ = f1(p("x"));
    show!("f1"); let _ = f1((if true { for v12 in 0..4u8 { let mut v13: usize = 5usize;
    let mut v14: bool = true; } let mut v15: &'static str = ""; v15 } else { let mut v16: u8 = 3u8; "" }));
    show!("f1"); let _ = f1(({ "x" }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ let v19: u8 = 4u8; let v20: i32 = 7; None::<&'static str> }));
    show!("f3"); let _ = f3(Some("x"));
    show!("f3"); let _ = f3((match Some(P { a: D(5), b: 5, c: D(15) }) { Some(v21) => Some(""), None => Some("x") }));
    show!("f3"); let _ = f3((Some(4u8)).map(|v22| "x"));
    show!("f4"); let _ = f4(true, (E::A(D(3)), 7usize));
    show!("f4"); let _ = f4(false, (E::A(D(6)), 6usize));
    show!("f4"); let _ = f4(((5usize) < (1usize)), (E::A(D(3)), 4usize));
    show!("f4"); let _ = f4((match Some(Some(D(7))) { Some(v25) => false, None => false }), (E::C, 5usize));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

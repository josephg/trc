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
fn f0(a0: E, a1: bool, a2: D) -> D {
    let v2 = |v1: u8| { p("x") }; let _ = v2(8u8); let _ = v2(8);
    a2
}
fn f1(a0: &'static str, a1: i32) -> Vec<u8> {
    let mut v9: E = (match pick(pick(true, false, false), Some(D(1)), Some(D(6))) { Some(v8) => E::B(4, false), None => E::B(7, true) });
    Vec::<u8>::new()
}
fn f2() -> Vec<bool> {
    pick(({ let mut v13: (Option<i32>, Vec<usize>) = (None::<i32>, Vec::<usize>::new()); let _ = E::A(D(6)); true }), Vec::<bool>::new(), Vec::<bool>::new())
}
fn f3(a0: (&'static str, usize)) -> bool {
    pick((if true { if false { let mut v14: Option<Option<&'static str>> = Some(None::<&'static str>);
    let v16 = |v15: u8| { let v17: Option<bool> = None::<bool>; show!(8u8); P { a: D(5), b: 5, c: D(15) } }; let _ = v16(0u8); let _ = v16(6); } else {  } true } else { false }), false, true)
}
fn f4(a0: P, a1: P) -> D {
    a1.a
}
fn f5(a0: Option<D>) -> usize {
    0usize
}
fn main() {
    show!("f0"); let _ = f0((match E::B(1, false) { E::A(v3) => E::B(7, true), E::B(v4, v5) if v5 => E::C, _ => E::C }), false, D(7));
    show!("f0"); let _ = f0(({ show!(""); let mut v6: bool = false; E::A(D(6)) }), true, D(7));
    show!("f0"); let _ = f0((if false { let mut v7: Vec<usize> = Vec::<usize>::new(); let _ = Vec::<E>::new(); E::A(D(0)) } else { E::A(D(0)) }), true, D(3));
    show!("f0"); let _ = f0(E::B(1, false), ({ true }), D(3));
    show!("f1"); let _ = f1(({ "x" }), 2);
    show!("f1"); let _ = f1("yy", (match E::A(D(0)) { E::A(v10) => 4, E::B(v11, v12) if v12 => 5, _ => 7 }));
    show!("f1"); let _ = f1(p("yy"), 8);
    show!("f1"); let _ = f1("yy", ((4u8) as i32));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(pick(true, ("x", 8usize), ("yy", 1usize)));
    show!("f3"); let _ = f3(once(|| ("", 8usize)));
    show!("f3"); let _ = f3(app(|_| ("yy", 7usize), 4u8));
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v18) => ("x", 5usize), E::B(v19, v20) if v20 => ("x", 6usize), _ => ("yy", 3usize) }));
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v21) => P { a: D(5), b: 5, c: D(15) }, E::B(v22, v23) if v23 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(8), b: 8, c: D(18) } }), P { a: D(7), b: 7, c: D(17) });
    show!("f4"); let _ = f4(P { c: D(0), b: 5u8, a: D(1) }, P { a: D(1), b: 1, c: D(11) });
    show!("f4"); let _ = f4(app(|_| P { a: D(5), b: 5, c: D(15) }, 0u8), P { a: D(6), b: 6, c: D(16) });
    show!("f4"); let _ = f4(app(|_| P { a: D(5), b: 5, c: D(15) }, 7u8), P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5(app(|_| Some(D(1)), 5u8));
    show!("f5"); let _ = f5(app(|_| None::<D>, 4u8));
    show!("f5"); let _ = f5((match None::<bool> { Some(v24) => Some(D(2)), None => Some(D(8)) }));
    show!("f5"); let _ = f5(Some(D(7)));
}

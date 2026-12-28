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
    D(4u8)
}
fn f1() -> Option<&'static str> {
    Some(p(""))
}
fn f2(a0: &'static str, a1: bool, a2: u8) -> Option<bool> {
    if a1 { return Some(true); }
    let mut v1: P = P { c: D((Some(7u8))?), b: p(a2), a: D(((a2 + 4u8) % 60)) };
    Some((match Some(D(3)) { Some(v2) => true, None => false }))
}
fn f3(a0: (bool, bool)) -> Vec<usize> {
    let _ = P { c: (match E::A(D(0)) { E::A(v7) => D(3u8), E::B(v8, v9) if v9 => D(7), _ => D(5) }), b: 1u8, a: D(6) };
    Vec::<usize>::new()
}
fn f4(a0: D) -> usize {
    if let Some(v12) = (match Some(None::<bool>) { Some(v10) => (Some(1u8)).map(|v11| false), None => (if true { Some(true) } else { Some(true) }) }) { if true { return 4usize; }
    let v14 = |v13: u8| { let _ = P { a: D(0), b: 0, c: D(10) }; show!(4); E::A(D(3)) }; let _ = v14(7u8); let _ = v14(1); }
    0usize
}
fn f5(a0: Option<&'static str>, a1: E) -> D {
    let v17 = |v16: u8| { (if (match Some(P { a: D(2), b: 2, c: D(12) }) { Some(v18) => false, None => true }) { let mut v19: u8 = 1u8; false } else { show!(2); true }) }; let _ = v17(4u8); let _ = v17(2);
    D(1)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match E::C { E::A(v3) => "yy", E::B(v4, v5) if v5 => "yy", _ => "yy" }), true, 4u8);
    show!("f2"); let _ = f2(({ "yy" }), ((0usize) < (8usize)), 2u8);
    show!("f2"); let _ = f2("x", ((3usize) == (1usize)), 0u8);
    show!("f2"); let _ = f2((match Some(D(1)) { Some(v6) => "yy", None => "yy" }), true, 6u8);
    show!("f3"); let _ = f3((false, false));
    show!("f3"); let _ = f3((true, false));
    show!("f3"); let _ = f3(pick(false, (true, true), (true, false)));
    show!("f3"); let _ = f3(({ (true, true) }));
    show!("f4"); let _ = f4(D(8u8));
    show!("f4"); let _ = f4(D(0u8));
    show!("f4"); let _ = f4(({ let mut v15: i32 = 3; let _ = Vec::<D>::new(); D(5) }));
    show!("f4"); let _ = f4(mk(4u8));
    show!("f5"); let _ = f5(f1(), E::B(2u8, true));
    show!("f5"); let _ = f5((match Some(None::<E>) { Some(v20) => None::<&'static str>, None => None::<&'static str> }), E::C);
    show!("f5"); let _ = f5(pick(false, None::<&'static str>, Some("yy")), E::C);
    show!("f5"); let _ = f5((None::<u8>).map(|v21| "yy"), E::B(4, false));
}

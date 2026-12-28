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
fn f0() -> Option<u8> {
    app(|_| Some(0u8), 1u8)
}
fn f1(a0: u8, a1: (u8, u8)) -> u8 {
    risk(a0)
}
fn f2(a0: u8, a1: u8) -> &'static str {
    let v4: bool = (match (f0()).map(|v2| "") { Some(v3) => true, None => true });
    "yy"
}
fn f3(a0: (bool, usize), a1: usize) -> u8 {
    let v6 = |v5: u8| { (if (true && true) { (v5, v5) } else { let v7: usize = app(|_| a1, 4u8); pick(false, (6u8, 5u8), (4u8, 3u8)) }) }; let _ = v6(7u8); let _ = v6(3);
    0u8
}
fn f4(a0: u8, a1: u8) -> (u8, usize) {
    let mut v12: usize = ((a0 as i32) as usize);
    show!(p(""));
    for v13 in 0..2u8 { for v14 in 0..2u8 { if !((0usize) < v12) { show!(v12);
    if once(|| (if true { true } else { false })) { show!(v14);
    let mut v15: Option<&'static str> = pick(pick(true, ((7usize) < (1usize)), (true && true)), Some(p("yy")), Some(p("x"))); } else { v12 = v12; } } else { let v16: u8 = v14; }
    v12 = ((v12 + v12) % 60); }
if true { continue }     let _ = None::<bool>; }
    (4u8, 1usize)
}
fn f5(a0: &'static str, a1: &'static str) -> usize {
    ((("x").len()) * 4usize % 20)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(((5usize) as u8), (0u8, 8u8));
    show!("f1"); let _ = f1(pick(false, 2u8, 6u8), (4u8, 5u8));
    show!("f1"); let _ = f1(((2u8) * 5u8 % 20), once(|| (2u8, 6u8)));
    show!("f1"); let _ = f1(((4usize) as u8), (match Some(Some(8u8)) { Some(v1) => (7u8, 0u8), None => (4u8, 2u8) }));
    show!("f2"); let _ = f2(4u8, ((1u8 + 0u8) % 60));
    show!("f2"); let _ = f2(((4u8 + 1u8) % 60), 5u8);
    show!("f2"); let _ = f2(risk(2u8), ((3u8 + 0u8) % 60));
    show!("f2"); let _ = f2(((1u8 + 6u8) % 60), 4u8);
    show!("f3"); let _ = f3(({ (false, 6usize) }), (if true { show!(false); let _ = Some(6u8); 2usize } else { let _ = (2usize, true); let _ = Some(7u8); 1usize }));
    show!("f3"); let _ = f3((if false { (true, 1usize) } else { let mut v8: usize = 8usize; let v10 = |v9: u8| { let mut v11: (u8, &'static str) = (3u8, "x"); v8 }; let _ = v10(8u8); let _ = v10(2); (true, 8usize) }), 2usize);
    show!("f3"); let _ = f3((false, 1usize), 4usize);
    show!("f3"); let _ = f3((true, 0usize), 5usize);
    show!("f4"); let _ = f4(risk(1u8), risk(5u8));
    show!("f4"); let _ = f4(risk(7u8), f1(1u8, (7u8, 8u8)));
    show!("f4"); let _ = f4(p(4u8), ((4u8) * 5u8 % 20));
    show!("f4"); let _ = f4(risk(8u8), ((3u8) * 5u8 % 20));
    show!("f5"); let _ = f5((if false { show!(0usize); "x" } else { show!(1usize); if false { let mut v17: u8 = 4u8;
    show!("x"); } "" }), "x");
    show!("f5"); let _ = f5((if false { "" } else { let _ = (6u8, 7u8); show!(6u8); "yy" }), "x");
    show!("f5"); let _ = f5(p("x"), p(""));
    show!("f5"); let _ = f5(p("x"), p(""));
}

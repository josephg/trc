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
    ({ D(7) })
}
fn f1() -> u8 {
    let _ = ({ let mut v1: Vec<i32> = Vec::new(); v1.push(((1u8) as i32)); v1 });
    let mut v2: u8 = 5u8;
    let _ = ((match E::A(D(0)) { E::A(v3) => P { a: D(7), b: 7, c: D(17) }, E::B(v4, v5) if v5 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(3), b: 3, c: D(13) } }), true);
    0u8
}
fn f2(a0: Option<&'static str>, a1: E, a2: E) -> u8 {
    if ((1usize) < (0usize)) { return 1u8; }
    2u8
}
fn f3(a0: Vec<bool>, a1: &'static str, a2: E) -> u8 {
    f2(Some(""), E::B(7, true), a2)
}
fn f4(a0: usize, a1: E) -> P {
    let v16 = |v15: u8| { let _ = once(|| mk(v15)); let _ = E::A(mk(7u8)); 0 }; let _ = v16(1u8); let _ = v16(4);
    P { a: D(4), b: 4, c: D(14) }
}
fn f5(a0: D) -> bool {
    (if !false { false } else { false })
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
    show!("f2"); let _ = f2((None::<u8>).map(|v6| ""), E::B(4, false), E::B(7, true));
    show!("f2"); let _ = f2(Some(""), E::A(D(5)), E::C);
    show!("f2"); let _ = f2((match Some(2u8) { Some(v7) => Some("yy"), None => None::<&'static str> }), E::C, E::A(D(0)));
    show!("f2"); let _ = f2((Some(2u8)).map(|v8| ""), E::A(D(3)), E::A(D(3)));
    show!("f3"); let _ = f3(({ let mut v9: Vec<bool> = Vec::new(); v9.push(false); v9 }), p(""), E::C);
    show!("f3"); let _ = f3(({ let mut v10: Vec<bool> = Vec::new(); v10.push(true); v10 }), p("x"), E::B(7, true));
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v11) => Vec::<bool>::new(), E::B(v12, v13) if v13 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), "yy", E::A(D(3)));
    show!("f3"); let _ = f3(({ let mut v14: Vec<bool> = Vec::new(); v14.push(true); v14 }), "x", E::C);
    show!("f4"); let _ = f4(("yy").len(), (match E::A(D(0)) { E::A(v17) => E::C, E::B(v18, v19) if v19 => E::A(D(3)), _ => E::C }));
    show!("f4"); let _ = f4(({ let mut v20: D = D(7); if true { let mut v21: i32 = 4;
    let mut v22: u8 = 8u8; } else { let v23: P = P { a: D(0), b: 0, c: D(10) }; } 0usize }), E::A(D(6)));
    show!("f4"); let _ = f4(app(|_| 7usize, 1u8), (match E::B(1, false) { E::A(v24) => E::A(D(0)), E::B(v25, v26) if v26 => E::B(1, false), _ => E::A(D(0)) }));
    show!("f4"); let _ = f4(pick(true, 0usize, 5usize), E::C);
    show!("f5"); let _ = f5(once(|| D(6)));
    show!("f5"); let _ = f5(mk(7u8));
    show!("f5"); let _ = f5(D(6u8));
    show!("f5"); let _ = f5((P { a: D(1), b: 1, c: D(11) }).a);
}

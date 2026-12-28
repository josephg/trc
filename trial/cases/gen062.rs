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
fn f0() -> bool {
    let _ = once(|| (match Some(6usize) { Some(v1) => ({ let mut v2: Vec<&'static str> = Vec::new(); v2.push("x"); v2 }), None => ({ let mut v3: Vec<&'static str> = Vec::new(); v3.push("x"); v3 }) }));
    (match E::C { E::A(v4) => false, E::B(v5, v6) if v6 => v6, _ => true })
}
fn f1() -> P {
    let mut v7: u8 = risk(((5u8) * 5u8 % 20));
    if ({ if let Some(v8) = ({ Some(D(8)) }) { show!("yy");
    let mut v9: D = v8; } true }) { let mut v10: bool = false;
    let _ = (D(7), true); } else { if let Some(v11) = Some((0usize, D(1))) { v7 = v7; } }
    P { a: D(3), b: 3, c: D(13) }
}
fn f2() -> &'static str {
    let _ = E::A(app(|_| (match E::C { E::A(v12) => D(2), E::B(v13, v14) if v14 => D(4), _ => D(1) }), 6u8));
    show!((match Some((if true { if let Some(v15) = Some(0u8) { let _ = D(0);
    if let Some(v16) = Some("yy") { let mut v17: Option<(D, i32)> = Some((D(7), 5));
    if false { return "yy"; } } } let v18: Option<Vec<i32>> = Some(Vec::<i32>::new()); 0u8 } else { if false { return "yy"; } 0u8 })) { Some(v19) => 7, None => 5 }));
    ""
}
fn f3(a0: bool) -> u8 {
    (3 as u8)
}
fn f4(a0: (u8, i32)) -> i32 {
    p(2)
}
fn f5(a0: usize, a1: u8) -> u8 {
    a1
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
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((if false { false } else { true }));
    show!("f3"); let _ = f3((match E::C { E::A(v20) => false, E::B(v21, v22) if v22 => false, _ => false }));
    show!("f3"); let _ = f3(((4u8) < (8u8)));
    show!("f3"); let _ = f3(((0usize) < (3usize)));
    show!("f4"); let _ = f4(app(|_| (5u8, 1), 6u8));
    show!("f4"); let _ = f4((3u8, 5));
    show!("f4"); let _ = f4((1u8, 8));
    show!("f4"); let _ = f4((8u8, 1));
    show!("f5"); let _ = f5((match None::<u8> { Some(v23) => 5usize, None => 7usize }), 0u8);
    show!("f5"); let _ = f5((if true { let mut v24: Option<P> = Some(P { a: D(3), b: 3, c: D(13) }); let mut v25: Option<u8> = None::<u8>; 4usize } else { 1usize }), 7u8);
    show!("f5"); let _ = f5(((6u8) as usize), ({ 1u8 }));
    show!("f5"); let _ = f5((7 as usize), (P { a: D(7), b: 7, c: D(17) }).b);
}

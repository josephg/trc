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
fn f0(a0: i32) -> Option<u8> {
    once(|| once(|| Some(8u8)))
}
fn f1() -> u8 {
    (if (true || true) { 8u8 } else { let v1: u8 = 5u8; v1 })
}
fn f2(a0: u8, a1: u8) -> &'static str {
    p("x")
}
fn f3(a0: (u8, u8), a1: &'static str, a2: i32) -> (i32, u8) {
    let mut v2: Option<(bool, bool)> = pick(((7usize) == (7usize)), Some((true, true)), pick((a2 == a2), Some((true, false)), Some((true, false))));
    (1, 4u8)
}
fn f4(a0: usize, a1: u8, a2: i32) -> bool {
    if let Some(v15) = ({ let v14: u8 = 4u8; Some((6, 1u8)) }) { if false { return true; }
    let mut v16: &'static str = "yy"; }
    true
}
fn f5(a0: usize, a1: u8) -> u8 {
    show!(pick(((pick(true, true, true)) || (7 == 5)), a0, (a0 * 2usize % 20)));
    a1
}
fn main() {
    show!("f0"); let _ = f0(p(0));
    show!("f0"); let _ = f0(((3u8) as i32));
    show!("f0"); let _ = f0(((8u8) as i32));
    show!("f0"); let _ = f0(once(|| 8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(p(6u8), p(2u8));
    show!("f2"); let _ = f2(((2u8 + 2u8) % 60), 4u8);
    show!("f2"); let _ = f2((8 as u8), (6 as u8));
    show!("f2"); let _ = f2(risk(0u8), f1());
    show!("f3"); let _ = f3((match Some(false) { Some(v3) => (5u8, 8u8), None => (3u8, 0u8) }), "x", 6);
    show!("f3"); let _ = f3((match Some((7, false)) { Some(v4) => (2u8, 8u8), None => (7u8, 6u8) }), "yy", 6);
    show!("f3"); let _ = f3(({ for v5 in 0..3u8 { for v6 in 0..4u8 { show!(6);
    for v7 in 0..2u8 { let v8: u8 = 2u8;
    for v9 in 0..3u8 { let mut v10: Option<&'static str> = Some("x"); } } }
if true { break }     show!(7usize); } let v12 = |v11: u8| { show!(4); let mut v13: ((u8, usize), (usize, bool)) = ((7u8, 4usize), (8usize, false)); "yy" }; let _ = v12(3u8); let _ = v12(8); (4u8, 1u8) }), "x", 6);
    show!("f3"); let _ = f3((6u8, 0u8), "", 6);
    show!("f4"); let _ = f4(((5usize + 0usize) % 60), 7u8, 0);
    show!("f4"); let _ = f4(("x").len(), risk(8u8), 4);
    show!("f4"); let _ = f4(((5u8) as usize), risk(2u8), 3);
    show!("f4"); let _ = f4(((2usize + 7usize) % 60), 6u8, 8);
    show!("f5"); let _ = f5(((5usize + 8usize) % 60), 7u8);
    show!("f5"); let _ = f5(p(0usize), ({ 0u8 }));
    show!("f5"); let _ = f5(((3usize) * 8usize % 20), pick(true, 3u8, 0u8));
    show!("f5"); let _ = f5(("x").len(), (match None::<(usize, bool)> { Some(v17) => 0u8, None => 4u8 }));
}

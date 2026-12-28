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
fn f0(a0: usize, a1: (u8, u8), a2: usize) -> bool {
    for v1 in 0..2u8 { show!(v1);
    if let Some(v2) = Some(pick(true, 8u8, 8u8)) { let mut v4: bool = ((((if true { let v3: bool = (((3u8) == (4u8)) && false); 8 } else { 6 }) + 8) % 60) < 4);
    show!(8u8); } }
    false
}
fn f1(a0: usize, a1: Option<u8>) -> u8 {
    let v5: (i32, usize) = (once(|| ((7 + 7) % 60)), a0);
    ((8u8) * 6u8 % 20)
}
fn f2() -> u8 {
    pick((match None::<(u8, u8)> { Some(v7) => true, None => false }), 4u8, 6u8)
}
fn f3(a0: (bool, i32), a1: i32, a2: (usize, i32)) -> i32 {
    let mut v9: Option<&'static str> = pick((({ if true { return 5; } if false { let v8: u8 = 3u8;
    show!(0u8); } true }) || false), Some("yy"), None::<&'static str>);
    a1
}
fn f4(a0: i32, a1: u8) -> &'static str {
    let mut v13: bool = ((a1 < (3u8)) || false);
    "yy"
}
fn f5(a0: u8) -> u8 {
    a0
}
fn main() {
    show!("f0"); let _ = f0((0 as usize), (if true { (4u8, 4u8) } else { let _ = (8usize, 7u8); show!(true); (1u8, 4u8) }), 1usize);
    show!("f0"); let _ = f0(p(6usize), (8u8, 1u8), 5usize);
    show!("f0"); let _ = f0(((1usize + 1usize) % 60), (8u8, 2u8), 0usize);
    show!("f0"); let _ = f0(pick(false, 5usize, 4usize), (2u8, 6u8), 3usize);
    show!("f1"); let _ = f1(("").len(), pick(false, Some(0u8), None::<u8>));
    show!("f1"); let _ = f1(({ 4usize }), ({ let mut v6: &'static str = "x"; None::<u8> }));
    show!("f1"); let _ = f1(((2usize + 7usize) % 60), Some(0u8));
    show!("f1"); let _ = f1(pick(true, 5usize, 1usize), Some(7u8));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((false, 7), 0, (1usize, 2));
    show!("f3"); let _ = f3(({ (true, 7) }), 6, (1usize, 5));
    show!("f3"); let _ = f3(({ let mut v10: &'static str = "yy"; let mut v11: Option<(u8, usize)> = Some((1u8, 1usize)); (false, 7) }), 3, (4usize, 5));
    show!("f3"); let _ = f3((match Some((0u8, 5u8)) { Some(v12) => (true, 0), None => (false, 2) }), 3, (2usize, 4));
    show!("f4"); let _ = f4(f3((true, 3), 7, (4usize, 2)), 0u8);
    show!("f4"); let _ = f4((match Some(0usize) { Some(v14) => 8, None => 2 }), 8u8);
    show!("f4"); let _ = f4(((0 + 4) % 60), 5u8);
    show!("f4"); let _ = f4(1, ({ show!(true); 6u8 }));
    show!("f5"); let _ = f5(((6u8) * 1u8 % 20));
    show!("f5"); let _ = f5((5 as u8));
    show!("f5"); let _ = f5((match Some(8u8) { Some(v15) => v15, None => 3u8 }));
    show!("f5"); let _ = f5(p(6u8));
}

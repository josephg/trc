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
fn f0(a0: usize, a1: u8, a2: u8) -> u8 {
    a2
}
fn f1(a0: u8, a1: bool) -> &'static str {
    p("yy")
}
fn f2(a0: &'static str, a1: usize) -> (i32, bool) {
    (3, false)
}
fn f3(a0: &'static str) -> i32 {
    let _ = Some((if false { (match Some(4usize) { Some(v8) => 4u8, None => 5u8 }) } else { let mut v9: u8 = pick(once(|| ((2u8) < (4u8))), 3u8, ((f0(5usize, 7u8, 4u8) + ((0u8 + 7u8) % 60)) % 60)); if (match ({ let mut v10: Option<(&'static str, u8)> = Some(pick(true, ("x", 4u8), ("yy", 2u8))); None::<&'static str> }) { Some(v11) => true, None => true }) { show!(v9);
    let mut v12: u8 = 4u8; } 0u8 }));
    6
}
fn f4(a0: u8, a1: i32, a2: i32) -> bool {
    ((if false { 5usize } else { show!(2usize); let _ = ("x", true); 0usize }) < (1usize))
}
fn f5(a0: bool) -> bool {
    ((4 as usize) < (0usize))
}
fn main() {
    show!("f0"); let _ = f0(2usize, (if false { if false { if true { let v2 = |v1: u8| { (1usize, 5u8) }; let _ = v2(1u8); let _ = v2(2);
    let _ = None::<bool>; }
    let _ = ("x", 3u8); } 6u8 } else { let v3: ((bool, u8), u8) = ((false, 0u8), 0u8); 3u8 }), 1u8);
    show!("f0"); let _ = f0(((5u8) as usize), (if false { 5u8 } else { 0u8 }), 8u8);
    show!("f0"); let _ = f0(app(|_| 7usize, 3u8), ((1u8) * 7u8 % 20), 1u8);
    show!("f0"); let _ = f0(once(|| 1usize), risk(0u8), 8u8);
    show!("f1"); let _ = f1(((8u8) * 8u8 % 20), (true || true));
    show!("f1"); let _ = f1(((3u8 + 7u8) % 60), true);
    show!("f1"); let _ = f1(pick(false, 7u8, 6u8), false);
    show!("f1"); let _ = f1(((5u8) * 4u8 % 20), ({ show!(4u8); true }));
    show!("f2"); let _ = f2((if false { "yy" } else { show!(2); "" }), 2usize);
    show!("f2"); let _ = f2((if true { for v4 in 0..3u8 { let mut v5: u8 = 5u8;
    let v6: bool = false; } let mut v7: u8 = 0u8; "x" } else { let _ = (6u8, 4usize); "" }), 7usize);
    show!("f2"); let _ = f2(p(""), pick(false, 2usize, 0usize));
    show!("f2"); let _ = f2(f1(0u8, false), 8usize);
    show!("f3"); let _ = f3((match Some(false) { Some(v13) => "", None => "x" }));
    show!("f3"); let _ = f3(p("x"));
    show!("f3"); let _ = f3(f1(7u8, true));
    show!("f3"); let _ = f3(app(|_| "", 1u8));
    show!("f4"); let _ = f4(p(6u8), (2 * 6 % 20), 6);
    show!("f4"); let _ = f4(((5u8 + 5u8) % 60), 7, 7);
    show!("f4"); let _ = f4((if true { for v14 in 0..4u8 { if true { break }     let mut v15: u8 = v14; } 7u8 } else { let mut v16: i32 = 0; 7u8 }), 6, 0);
    show!("f4"); let _ = f4(((5u8 + 5u8) % 60), 7, 1);
    show!("f5"); let _ = f5((7 == 0));
    show!("f5"); let _ = f5(((8usize) == (8usize)));
    show!("f5"); let _ = f5((false || false));
    show!("f5"); let _ = f5((false && false));
}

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
fn f0(a0: bool, a1: &'static str, a2: u8) -> (i32, u8) {
    (7, (match None::<(&'static str, u8)> { Some(v1) => 8u8, None => a2 }))
}
fn f1() -> i32 {
    for v3 in 0..4u8 { if (3 < (if false { show!(once(|| once(|| !true))); if let Some(v5) = (pick(true, Some(8u8), Some(2u8))).map(|v4| (if false { 5 } else { let _ = None::<u8>; show!(v3); 8 })) { show!(v5); } 2 } else { show!(v3); let v6: ((&'static str, &'static str), usize) = (("yy", "yy"), 7usize); 2 })) { if let Some(v7) = Some(4u8) { for v8 in 0..4u8 { let mut v9: ((i32, bool), usize) = ((1, false), 4usize);
    let mut v10: u8 = v7; }
    let _ = (0, 6usize); } } else { show!("x"); }
    show!(false); }
    1
}
fn f2(a0: i32, a1: (u8, u8), a2: (bool, i32)) -> (i32, u8) {
    once(|| ({ (6, 6u8) }))
}
fn f3(a0: (i32, &'static str)) -> i32 {
    (((8 * 5 % 20) + (4 * 3 % 20)) % 60)
}
fn f4(a0: (i32, usize), a1: usize, a2: i32) -> (u8, u8) {
    for v13 in 0..2u8 { if ((1usize) < a1) { let v15: &'static str = (match Some(v13) { Some(v14) => "", None => "x" });
    let mut v16: i32 = a2; }
    let v17: i32 = 6; }
    (0u8, 2u8)
}
fn f5(a0: (i32, bool)) -> (u8, bool) {
    show!(pick((({ 0 }) < ((6u8) as i32)), ((risk(4u8) + risk(4u8)) % 60), risk(app(|_| 6u8, 5u8))));
    show!(risk(risk((if false { let v18: (usize, i32) = pick(true, (1usize, 5), (4usize, 3)); 6u8 } else { 1u8 }))));
    (8u8, true)
}
fn main() {
    show!("f0"); let _ = f0(((3usize) < (5usize)), "yy", 3u8);
    show!("f0"); let _ = f0(((2usize) < (7usize)), "", 8u8);
    show!("f0"); let _ = f0((match Some(2u8) { Some(v2) => true, None => false }), "x", 2u8);
    show!("f0"); let _ = f0((false || true), "yy", 2u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match None::<usize> { Some(v11) => 1, None => 7 }), (1u8, 8u8), (true, 6));
    show!("f2"); let _ = f2(((0usize) as i32), (6u8, 4u8), (false, 3));
    show!("f2"); let _ = f2(((1usize) as i32), (3u8, 4u8), (true, 7));
    show!("f2"); let _ = f2(((8 + 7) % 60), (3u8, 5u8), (true, 3));
    show!("f3"); let _ = f3(app(|_| (8, "x"), 1u8));
    show!("f3"); let _ = f3((match Some("x") { Some(v12) => (4, "x"), None => (6, "") }));
    show!("f3"); let _ = f3((7, ""));
    show!("f3"); let _ = f3((if true { (1, "yy") } else { (6, "yy") }));
    show!("f4"); let _ = f4((3, 3usize), 0usize, 4);
    show!("f4"); let _ = f4((5, 8usize), 1usize, 6);
    show!("f4"); let _ = f4((2, 5usize), 7usize, 2);
    show!("f4"); let _ = f4((6, 6usize), 4usize, 8);
    show!("f5"); let _ = f5((0, false));
    show!("f5"); let _ = f5((4, true));
    show!("f5"); let _ = f5(({ (8, true) }));
    show!("f5"); let _ = f5((4, false));
}

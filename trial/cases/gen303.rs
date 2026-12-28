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
fn f0(a0: &'static str, a1: (i32, bool)) -> u8 {
    2u8
}
fn f1() -> Option<u8> {
    let v4: i32 = ({ let _ = ("yy", 5usize); let v3 = |v2: u8| { "" }; let _ = v3(2u8); let _ = v3(2); 4 });
    Some(2u8)
}
fn f2() -> u8 {
    let v6 = |v5: u8| { let v7: (u8, &'static str) = (risk(v5), p("")); let mut v8: u8 = v5; ((v8 + pick(false, 5u8, v5)) % 60) }; let _ = v6(1u8); let _ = v6(4);
    3u8
}
fn f3(a0: (&'static str, u8)) -> i32 {
    show!((((pick(false, 6u8, 8u8)) * 6u8 % 20) as i32));
    let v13: (usize, i32) = ((((if true { let mut v9: &'static str = p(""); show!(({ (((3u8 + 1u8) % 60) as i32) })); 8usize } else { let v11 = |v10: u8| { (match Some(4u8) { Some(v12) => (false, 1usize), None => (false, 0usize) }) }; let _ = v11(8u8); let _ = v11(8); let _ = (true, 8); 4usize }) + 1usize) % 60), 5);
    6
}
fn f4() -> bool {
    ((risk(2u8)) < (2u8))
}
fn f5(a0: (&'static str, usize), a1: usize) -> usize {
    pick((true || true), 1usize, a1)
}
fn main() {
    show!("f0"); let _ = f0(p("x"), app(|_| (2, false), 6u8));
    show!("f0"); let _ = f0(app(|_| "x", 7u8), (4, false));
    show!("f0"); let _ = f0(p(""), (match Some(7usize) { Some(v1) => (2, true), None => (8, true) }));
    show!("f0"); let _ = f0(app(|_| "yy", 4u8), (2, false));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(("x", 2u8));
    show!("f3"); let _ = f3(({ ("yy", 2u8) }));
    show!("f3"); let _ = f3(("yy", 1u8));
    show!("f3"); let _ = f3(("yy", 0u8));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ ("x", 5usize) }), ((6usize + 0usize) % 60));
    show!("f5"); let _ = f5(({ let mut v14: u8 = 0u8; ("yy", 3usize) }), 2usize);
    show!("f5"); let _ = f5(("", 3usize), 7usize);
    show!("f5"); let _ = f5(("yy", 2usize), 5usize);
}

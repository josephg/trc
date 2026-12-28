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
fn f0(a0: Option<u8>) -> &'static str {
    p("x")
}
fn f1(a0: u8, a1: u8, a2: &'static str) -> u8 {
    a1
}
fn f2() -> &'static str {
    let mut v7: bool = once(|| (match ({ let mut v4: u8 = ((f1(((0u8) * 7u8 % 20), 6u8, "yy") + 1u8) % 60); let v5: (&'static str, usize) = ("x", 8usize); Some(false) }) { Some(v6) => v6, None => false }));
    "x"
}
fn f3(a0: i32) -> (u8, &'static str) {
    (match Some(0u8) { Some(v8) => (7u8, ""), None => (7u8, "yy") })
}
fn f4(a0: bool, a1: u8, a2: i32) -> (usize, bool) {
    let mut v10: u8 = a1;
    (p(4usize), false)
}
fn f5(a0: (i32, &'static str)) -> i32 {
    let mut v11: i32 = ((p(((3u8 + 2u8) % 60))) as i32);
    if app(|_| true, 7u8) { return ((v11 + { v11 = 5; v11 }) % 90); }
    (v11 * 3 % 20)
}
fn main() {
    show!("f0"); let _ = f0((if true { let mut v1: usize = 5usize; Some(4u8) } else { for v2 in 0..4u8 { show!(v2);
if false { continue }     let _ = (5u8, ""); } Some(3u8) }));
    show!("f0"); let _ = f0((Some(2u8)).map(|v3| v3));
    show!("f0"); let _ = f0(Some(1u8));
    show!("f0"); let _ = f0(Some(0u8));
    show!("f1"); let _ = f1(pick(true, 3u8, 7u8), 8u8, "x");
    show!("f1"); let _ = f1(({ 2u8 }), risk(1u8), "");
    show!("f1"); let _ = f1(({ let _ = (0u8, true); 2u8 }), 3u8, "yy");
    show!("f1"); let _ = f1(((5u8 + 8u8) % 60), 0u8, "x");
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((if true { 7 } else { show!(3usize); if false { if false { let _ = (false, 4usize); } } 4 }));
    show!("f3"); let _ = f3(0);
    show!("f3"); let _ = f3((if true { if true { let _ = (5u8, false); } else { let mut v9: bool = false; } show!(true); 2 } else { show!(5u8); 5 }));
    show!("f3"); let _ = f3((if false { show!(7usize); 2 } else { 8 }));
    show!("f4"); let _ = f4((true || false), 3u8, 6);
    show!("f4"); let _ = f4(false, 8u8, 3);
    show!("f4"); let _ = f4(once(|| false), ((0u8 + 4u8) % 60), 2);
    show!("f4"); let _ = f4(pick(false, true, false), 2u8, 4);
    show!("f5"); let _ = f5((if true { show!(0u8); (0, "") } else { let mut v12: &'static str = ""; (1, "yy") }));
    show!("f5"); let _ = f5((5, ""));
    show!("f5"); let _ = f5((5, "yy"));
    show!("f5"); let _ = f5((if true { let v13: u8 = 0u8; if false { for v14 in 0..2u8 { let _ = ("x", true);
if true { continue }     show!(5); }
    if true { show!(6);
    let v16 = |v15: u8| { if true { let v18 = |v17: u8| { 6 }; let _ = v18(7u8); let _ = v18(2);
    let mut v19: u8 = 3u8; } else { show!(8); } let mut v20: bool = true; 3 }; let _ = v16(6u8); let _ = v16(6); } else {  } } (8, "") } else { let _ = (7u8, "yy"); let mut v21: i32 = 8; (8, "x") }));
}

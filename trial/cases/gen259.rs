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
fn f0(a0: u8, a1: u8, a2: (u8, u8)) -> (usize, u8) {
    (4usize, a1)
}
fn f1() -> &'static str {
    let v3: u8 = app(|_| once(|| ({ for v1 in 0..3u8 { let v2: &'static str = p("");
    let _ = (v2, v1); } 7u8 })), 2u8);
    p("")
}
fn f2(a0: i32, a1: Option<i32>) -> usize {
    ((7usize) * 8usize % 20)
}
fn f3(a0: &'static str, a1: i32) -> i32 {
    a1
}
fn f4(a0: u8, a1: u8) -> i32 {
    let v11: i32 = ({ if (match pick(false, Some(4u8), Some(8u8)) { Some(v8) => !false, None => !false }) { let v10 = |v9: u8| { show!(false); (2u8, true) }; let _ = v10(7u8); let _ = v10(2); } 1 });
    v11
}
fn f5(a0: u8, a1: (u8, u8), a2: bool) -> bool {
    show!(risk(((pick(a2, a0, a0) + ((a0 + a0) % 60)) % 60)));
    true
}
fn main() {
    show!("f0"); let _ = f0(once(|| 6u8), ((2u8) * 5u8 % 20), (1u8, 1u8));
    show!("f0"); let _ = f0(pick(true, 4u8, 1u8), 4u8, (2u8, 2u8));
    show!("f0"); let _ = f0(once(|| 2u8), ((3u8 + 0u8) % 60), (6u8, 7u8));
    show!("f0"); let _ = f0(p(8u8), ((3u8) * 3u8 % 20), (4u8, 1u8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((1 + 2) % 60), Some(5));
    show!("f2"); let _ = f2(((7usize) as i32), (Some(1u8)).map(|v4| 8));
    show!("f2"); let _ = f2(((5usize) as i32), ({ let mut v5: i32 = 3; Some(8) }));
    show!("f2"); let _ = f2(app(|_| 6, 3u8), (match Some(("yy", 7)) { Some(v6) => Some(3), None => Some(3) }));
    show!("f3"); let _ = f3(p("yy"), (match Some(7u8) { Some(v7) => 6, None => 1 }));
    show!("f3"); let _ = f3(p("yy"), 5);
    show!("f3"); let _ = f3(p(""), ((4 + 4) % 60));
    show!("f3"); let _ = f3((if true { show!(true); "" } else { let _ = (1u8, "x"); "x" }), 7);
    show!("f4"); let _ = f4(({ 8u8 }), ((4u8 + 5u8) % 60));
    show!("f4"); let _ = f4(pick(true, 2u8, 4u8), 8u8);
    show!("f4"); let _ = f4(risk(7u8), p(5u8));
    show!("f4"); let _ = f4(risk(4u8), risk(4u8));
    show!("f5"); let _ = f5((match Some(2u8) { Some(v12) => 7u8, None => 6u8 }), (8u8, 0u8), false);
    show!("f5"); let _ = f5((match Some("") { Some(v13) => 4u8, None => 2u8 }), (4u8, 4u8), true);
    show!("f5"); let _ = f5(p(7u8), (if false { show!(1u8); (5u8, 2u8) } else { (8u8, 6u8) }), true);
    show!("f5"); let _ = f5(((4usize) as u8), pick(true, (6u8, 0u8), (4u8, 1u8)), true);
}

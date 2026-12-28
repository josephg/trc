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
fn f0(a0: u8, a1: u8, a2: i32) -> bool {
    let _ = (a1, (if ((6usize) == (0usize)) { if let Some(v1) = pick(true, None::<Option<&'static str>>, Some(Some(""))) { let v3 = |v2: u8| { let v4: u8 = 2u8; 6usize }; let _ = v3(4u8); let _ = v3(6);
    let _ = Some(2u8); } 3 } else { a2 }));
    true
}
fn f1(a0: u8) -> usize {
    let v5: i32 = (((5u8 + a0) % 60) as i32);
    6usize
}
fn f2(a0: u8, a1: Option<usize>, a2: u8) -> (bool, bool) {
    once(|| pick(true, (false, true), (true, true)))
}
fn f3() -> &'static str {
    once(|| pick(true, "x", "x"))
}
fn f4(a0: Option<bool>, a1: u8, a2: (u8, &'static str)) -> &'static str {
    p("")
}
fn f5(a0: u8) -> bool {
    ((f0(a0, 3u8, 5)) && false)
}
fn main() {
    show!("f0"); let _ = f0((1 as u8), 6u8, 5);
    show!("f0"); let _ = f0(((7usize) as u8), ((0u8 + 1u8) % 60), 0);
    show!("f0"); let _ = f0(((2u8 + 2u8) % 60), 7u8, 1);
    show!("f0"); let _ = f0(((0u8 + 6u8) % 60), 7u8, 3);
    show!("f1"); let _ = f1((if false { show!(2u8); let mut v6: u8 = 6u8; v6 } else { let v7: usize = 4usize; 2u8 }));
    show!("f1"); let _ = f1(4u8);
    show!("f1"); let _ = f1(({ 4u8 }));
    show!("f1"); let _ = f1(risk(7u8));
    show!("f2"); let _ = f2((2 as u8), pick(false, Some(4usize), Some(8usize)), 2u8);
    show!("f2"); let _ = f2(({ 4u8 }), None::<usize>, 1u8);
    show!("f2"); let _ = f2(((6usize) as u8), Some(5usize), 5u8);
    show!("f2"); let _ = f2(once(|| 1u8), ({ let mut v8: u8 = 3u8; None::<usize> }), 0u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((Some(4u8)).map(|v9| true), 6u8, (8u8, "yy"));
    show!("f4"); let _ = f4(Some(true), once(|| 3u8), (5u8, ""));
    show!("f4"); let _ = f4((Some(2u8)).map(|v10| true), 1u8, (2u8, ""));
    show!("f4"); let _ = f4(Some(true), risk(4u8), (7u8, ""));
    show!("f5"); let _ = f5(risk(2u8));
    show!("f5"); let _ = f5(((1u8 + 2u8) % 60));
    show!("f5"); let _ = f5((0 as u8));
    show!("f5"); let _ = f5(((6u8) * 4u8 % 20));
}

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
fn f0() -> (bool, bool) {
    ((match None::<u8> { Some(v1) => true, None => true }), true)
}
fn f1() -> &'static str {
    p("")
}
fn f2() -> u8 {
    show!(((match (if true { let v2: (i32, usize) = (p(((5u8) as i32)), once(|| 3usize)); let mut v5: i32 = ({ let mut v3: u8 = 4u8; let v4: bool = false; 4 }); Some(Some(6u8)) } else { None::<Option<u8>> }) { Some(v6) => false, None => true }) && true));
    8u8
}
fn f3(a0: (u8, usize), a1: usize) -> i32 {
    if (a1 == a1) { let v7: (i32, (&'static str, i32)) = (((p(6usize)) as i32), pick(true, ("", 1), ("yy", 6))); } else { let v9 = |v8: u8| { "yy" }; let _ = v9(1u8); let _ = v9(7); }
    0
}
fn f4(a0: i32, a1: (&'static str, u8)) -> (bool, u8) {
    let mut v10: &'static str = p("yy");
    let _ = ({ for v11 in 0..2u8 { if (1 == (f3((1u8, 7usize), 3usize))) { let v13: Option<(bool, i32)> = Some(((match None::<u8> { Some(v12) => false, None => false }), a0));
    let mut v14: bool = false; }
if false { continue }     let v16 = |v15: u8| { v15 }; let _ = v16(2u8); let _ = v16(3); } (1, 7) });
    (true, 2u8)
}
fn f5(a0: &'static str) -> usize {
    (p("")).len()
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
    show!("f3"); let _ = f3(({ let _ = (0, 8u8); (6u8, 2usize) }), 3usize);
    show!("f3"); let _ = f3((if true { show!(1u8); (2u8, 4usize) } else { (6u8, 6usize) }), 0usize);
    show!("f3"); let _ = f3((4u8, 7usize), 1usize);
    show!("f3"); let _ = f3((6u8, 3usize), pick(false, 1usize, 6usize));
    show!("f4"); let _ = f4(pick(false, 3, 1), ("", 5u8));
    show!("f4"); let _ = f4(f3((8u8, 4usize), 7usize), ("", 6u8));
    show!("f4"); let _ = f4(((6usize) as i32), app(|_| ("yy", 2u8), 3u8));
    show!("f4"); let _ = f4(app(|_| 8, 3u8), ("yy", 7u8));
    show!("f5"); let _ = f5(pick(true, "", ""));
    show!("f5"); let _ = f5((if true { for v17 in 0..4u8 { show!("x");
    let _ = (1usize, 0u8); } "yy" } else { let v19 = |v18: u8| { let mut v20: i32 = 8; true }; let _ = v19(8u8); let _ = v19(5); show!(0u8); "" }));
    show!("f5"); let _ = f5(({ "" }));
    show!("f5"); let _ = f5(p(""));
}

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
fn f0() -> i32 {
    let _ = (1usize, 4);
    let v2 = |v1: u8| { 6usize }; let _ = v2(5u8); let _ = v2(5);
    let v4 = |v3: u8| { let _ = (match (if !true { Some("x") } else { let mut v5: u8 = v3; let mut v6: usize = 0usize; None::<&'static str> }) { Some(v7) => Some(true), None => None::<bool> }); true }; let _ = v4(3u8); let _ = v4(6);
    7
}
fn f1(a0: i32) -> &'static str {
    p("yy")
}
fn f2(a0: i32, a1: usize) -> u8 {
    (if (if true { false } else { false }) { let v9 = |v8: u8| { show!(1u8); let _ = (4, 2usize); "yy" }; let _ = v9(3u8); let _ = v9(6); 1u8 } else { for v10 in 0..3u8 { show!(v10);
if true { continue } } 3u8 })
}
fn f3() -> &'static str {
    p("")
}
fn f4(a0: (u8, u8), a1: bool) -> (u8, &'static str) {
    let mut v14: (&'static str, u8) = (once(|| p("")), ((("").len()) as u8));
    let mut v21: &'static str = pick(app(|_| true, 3u8), pick((if false { let v15: u8 = 4u8; a1 } else { for v16 in 0..4u8 { v14 = (if a1 { ("x", v16) } else { let _ = ({ let mut v19: (u8, Option<u8>) = (v16, once(|| (if true { None::<u8> } else { let mut v18: i32 = (if (a1 && (3 == 7)) { 0 } else { if false { show!(false);
    show!(0u8); } else { let v17: (u8, u8) = (1u8, 4u8); } 0 }); None::<u8> }))); (false, 6usize) }); let v20: usize = 7usize; v14 }); } a1 }), "x", "yy"), "yy");
    (4u8, "")
}
fn f5(a0: &'static str) -> Option<&'static str> {
    let mut v22: usize = a0.len();
    let v23: bool = (({ (8 < 0) }) && ((8usize) < v22));
    Some(a0)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(((1 + 2) % 60));
    show!("f1"); let _ = f1(((8usize) as i32));
    show!("f1"); let _ = f1(7);
    show!("f1"); let _ = f1(((4usize) as i32));
    show!("f2"); let _ = f2(pick(true, 1, 2), 6usize);
    show!("f2"); let _ = f2(4, ((3usize + 2usize) % 60));
    show!("f2"); let _ = f2(({ for v11 in 0..2u8 { if true { break }     let v13 = |v12: u8| { show!("yy"); 1u8 }; let _ = v13(0u8); let _ = v13(4); } 3 }), 3usize);
    show!("f2"); let _ = f2(((7u8) as i32), ((7usize + 7usize) % 60));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((5u8, 6u8), false);
    show!("f4"); let _ = f4(once(|| (1u8, 3u8)), ((7u8) == (0u8)));
    show!("f4"); let _ = f4((8u8, 1u8), false);
    show!("f4"); let _ = f4((2u8, 5u8), (false || false));
    show!("f5"); let _ = f5(app(|_| "x", 7u8));
    show!("f5"); let _ = f5(p("x"));
    show!("f5"); let _ = f5(p("x"));
    show!("f5"); let _ = f5(p("x"));
}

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
fn f0() -> u8 {
    show!(((app(|_| 7, 2u8) + 6) % 60));
    4u8
}
fn f1(a0: &'static str) -> usize {
    if let Some(v1) = Some((true, 8u8)) { if (match (match None::<&'static str> { Some(v2) => Some(Some(false)), None => Some(Some(false)) }) { Some(v3) => !false, None => (true && false) }) { let mut v4: u8 = 0u8;
    let v6 = |v5: u8| { show!(0u8); v1 }; let _ = v6(4u8); let _ = v6(8); } else { let mut v7: i32 = 5; } }
    2usize
}
fn f2() -> u8 {
    show!((match Some(((3u8) == (4u8))) { Some(v9) => ({ ((2u8 + 5u8) % 60) }), None => ({ (7 as u8) }) }));
    let mut v12: i32 = once(|| (match (if false { show!(false); Some((6u8, 3u8)) } else { let v10: (usize, (i32, u8)) = (0usize, (7, 4u8)); show!(2u8); Some((2u8, 4u8)) }) { Some(v11) => 8, None => 6 }));
    0u8
}
fn f3(a0: (usize, &'static str)) -> &'static str {
    pick(false, "x", "x")
}
fn f4(a0: &'static str) -> bool {
    let v16: Option<u8> = ((Some(1u8)).map(|v15| risk(v15))).map(|v14| v14);
    let v29: u8 = ({ if (false || true) { if false { if true { for v17 in 0..2u8 { let v18: usize = 0usize; } } else {  }
    if false { let v19: i32 = 2;
    if true { return true; } } else { if let Some(v20) = Some((false, 8u8)) { if false { let v22 = |v21: u8| { v16 }; let _ = v22(1u8); let _ = v22(1);
    if false { if let Some(v23) = Some(0) { for v24 in 0..2u8 { let mut v25: i32 = 6; }
    let mut v26: bool = true; }
    let _ = ("yy", true); } } else { let _ = Some("x"); }
    if true { return false; } } } } else { let mut v27: ((u8, &'static str), &'static str) = ((3u8, ""), "yy"); }
    let mut v28: usize = 8usize; } 8u8 });
    true
}
fn f5(a0: (u8, u8), a1: &'static str) -> u8 {
    ((2u8 + 4u8) % 60)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let mut v8: (usize, (u8, usize)) = (2usize, (4u8, 2usize)); "x" }));
    show!("f1"); let _ = f1(p("yy"));
    show!("f1"); let _ = f1(p(""));
    show!("f1"); let _ = f1(p(""));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((8usize, "x"));
    show!("f3"); let _ = f3((match Some(2usize) { Some(v13) => (2usize, "yy"), None => (7usize, "x") }));
    show!("f3"); let _ = f3((0usize, ""));
    show!("f3"); let _ = f3((3usize, "yy"));
    show!("f4"); let _ = f4(p("x"));
    show!("f4"); let _ = f4((match None::<(u8, u8)> { Some(v30) => "x", None => "yy" }));
    show!("f4"); let _ = f4(f3((2usize, "x")));
    show!("f4"); let _ = f4(p("yy"));
    show!("f5"); let _ = f5((if false { if true { let v32 = |v31: u8| { let mut v33: u8 = v31; false }; let _ = v32(0u8); let _ = v32(3);
    let v34: i32 = 7; } else {  } let v35: &'static str = "x"; (5u8, 8u8) } else { (6u8, 3u8) }), "yy");
    show!("f5"); let _ = f5((0u8, 7u8), "");
    show!("f5"); let _ = f5((4u8, 3u8), "yy");
    show!("f5"); let _ = f5((1u8, 8u8), "");
}

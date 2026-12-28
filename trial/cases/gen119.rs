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
fn f0(a0: usize) -> Option<u8> {
    (if (true && false) { if true { let v1: (usize, bool) = (7usize, false);
    if true { return Some(0u8); } } show!("x"); None::<u8> } else { let v3 = |v2: u8| { let _ = ("x", 7usize); 6u8 }; let _ = v3(3u8); let _ = v3(1); let _ = ("yy", 6u8); Some(5u8) })
}
fn f1(a0: usize, a1: usize, a2: usize) -> (usize, u8) {
    (match pick(true, Some((true, "")), None::<(bool, &'static str)>) { Some(v4) => (2usize, 7u8), None => (4usize, 5u8) })
}
fn f2() -> (bool, u8) {
    let mut v7: u8 = 4u8;
    for v8 in 0..3u8 { if let Some(v9) = Some(5usize) { let mut v10: (u8, &'static str) = once(|| (0u8, ""));
    show!("yy"); }
if true { continue }     v7 = (v7 + v8) % 50; }
    (false, 7u8)
}
fn f3(a0: Option<bool>, a1: u8, a2: &'static str) -> u8 {
    show!(({ a1 }));
    let v12 = |v11: u8| { show!(p("x")); let v13: u8 = risk(v11); pick(true, 6, 3) }; let _ = v12(8u8); let _ = v12(3);
    a1
}
fn f4(a0: u8, a1: (u8, &'static str)) -> u8 {
    a0
}
fn f5(a0: bool, a1: usize) -> Option<usize> {
    show!(once(|| 6u8));
    let v24: &'static str = p("");
    let mut v25: (usize, i32) = (5usize, ((app(|_| 6, 3u8) + 4) % 60));
    None::<usize>
}
fn main() {
    show!("f0"); let _ = f0(once(|| 2usize));
    show!("f0"); let _ = f0(pick(false, 7usize, 0usize));
    show!("f0"); let _ = f0(("yy").len());
    show!("f0"); let _ = f0(3usize);
    show!("f1"); let _ = f1(app(|_| 4usize, 3u8), (if true { let v6 = |v5: u8| { let _ = None::<usize>; show!(5u8); 5 }; let _ = v6(3u8); let _ = v6(4); 3usize } else { 5usize }), 5usize);
    show!("f1"); let _ = f1(pick(true, 6usize, 7usize), 8usize, 8usize);
    show!("f1"); let _ = f1(((5usize + 4usize) % 60), 7usize, 0usize);
    show!("f1"); let _ = f1(((0usize + 4usize) % 60), 4usize, 5usize);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(Some(true), (if true { let _ = (5u8, 0usize); 5u8 } else { 0u8 }), "");
    show!("f3"); let _ = f3((Some(3u8)).map(|v14| false), 7u8, "x");
    show!("f3"); let _ = f3(Some(true), (if false { if false { let v15: u8 = 1u8;
    if true { let mut v16: i32 = 5;
    show!(7usize); } else { let v18 = |v17: u8| { if true { if false {  } } else { show!(6u8); } true }; let _ = v18(6u8); let _ = v18(2); } } else { let mut v19: &'static str = ""; } let v20: bool = false; 0u8 } else { let v21: (usize, &'static str) = (6usize, ""); 4u8 }), "");
    show!("f3"); let _ = f3((Some(3u8)).map(|v22| true), 6u8, "x");
    show!("f4"); let _ = f4(risk(2u8), (7u8, "yy"));
    show!("f4"); let _ = f4((3 as u8), (match Some(4) { Some(v23) => (0u8, ""), None => (5u8, "yy") }));
    show!("f4"); let _ = f4(((5u8) * 0u8 % 20), (8u8, "x"));
    show!("f4"); let _ = f4(app(|_| 5u8, 5u8), (0u8, ""));
    show!("f5"); let _ = f5(pick(true, true, true), 4usize);
    show!("f5"); let _ = f5(true, ("yy").len());
    show!("f5"); let _ = f5((if false { let v26: u8 = 0u8; show!(""); false } else { show!(1usize); let mut v27: u8 = 1u8; false }), 8usize);
    show!("f5"); let _ = f5((false || true), 1usize);
}

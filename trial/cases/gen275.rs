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
fn f0() -> &'static str {
    let v2 = |v1: u8| { ((if false { let mut v3: &'static str = p("yy"); let v4: (u8, bool) = (5u8, false); "" } else { "yy" }), v1) }; let _ = v2(2u8); let _ = v2(4);
    ""
}
fn f1(a0: usize, a1: i32) -> usize {
    (a1 as usize)
}
fn f2(a0: &'static str, a1: &'static str) -> u8 {
    if !(if false { let _ = pick(false, (5, 0u8), (6, 5u8)); let _ = Some(8usize); true } else { let mut v9: &'static str = a0; if false { show!(1usize);
    let v11 = |v10: u8| { (8usize, 5usize) }; let _ = v11(1u8); let _ = v11(6); } true }) { let _ = (4, "x"); }
    4u8
}
fn f3(a0: Option<i32>, a1: u8, a2: (usize, bool)) -> u8 {
    a1
}
fn f4(a0: u8, a1: &'static str, a2: i32) -> usize {
    let v19: u8 = (if ((pick(true, true, false)) && (a2 < a2)) { if let Some(v17) = Some(a1) { let mut v18: bool = ((p(((6usize + 0usize) % 60))) < (1usize));
    if true { return 8usize; } } 5u8 } else { 1u8 });
    8usize
}
fn f5() -> usize {
    (match Some(5u8) { Some(v21) => 3usize, None => 3usize })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(((6u8) as usize), (match Some(5usize) { Some(v5) => 1, None => 5 }));
    show!("f1"); let _ = f1(8usize, ((8 + 6) % 60));
    show!("f1"); let _ = f1((if false { 4usize } else { show!(""); for v6 in 0..2u8 { let v7: i32 = 6; } 3usize }), 2);
    show!("f1"); let _ = f1((6 as usize), (if true { let v8: u8 = 7u8; 6 } else { 6 }));
    show!("f2"); let _ = f2(p("x"), p(""));
    show!("f2"); let _ = f2(p(""), (if false { let v12: bool = false; "yy" } else { show!(6u8); show!(6u8); "x" }));
    show!("f2"); let _ = f2(p("yy"), (if true { "yy" } else { let mut v13: u8 = 2u8; "yy" }));
    show!("f2"); let _ = f2(p("yy"), (match Some(5usize) { Some(v14) => "yy", None => "" }));
    show!("f3"); let _ = f3((Some(8u8)).map(|v15| 7), 7u8, (4usize, true));
    show!("f3"); let _ = f3(pick(false, Some(7), Some(2)), 6u8, (0usize, false));
    show!("f3"); let _ = f3(pick(false, None::<i32>, Some(3)), 2u8, (5usize, true));
    show!("f3"); let _ = f3((Some(3u8)).map(|v16| 2), 2u8, (5usize, false));
    show!("f4"); let _ = f4((0 as u8), pick(false, "", "yy"), 6);
    show!("f4"); let _ = f4((match None::<Option<usize>> { Some(v20) => 5u8, None => 0u8 }), "yy", 0);
    show!("f4"); let _ = f4((5 as u8), p("yy"), 7);
    show!("f4"); let _ = f4(f3(Some(7), 5u8, (6usize, false)), "x", 8);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

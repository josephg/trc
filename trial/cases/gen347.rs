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
fn f0() -> bool {
    ((p(0usize)) < (3usize))
}
fn f1(a0: (&'static str, u8)) -> i32 {
    let mut v2: (u8, Option<usize>) = (6u8, (Some(6u8)).map(|v1| 2usize));
    let _ = ((Some(0u8)).map(|v4| risk(v4))).map(|v3| ({ let v6: usize = (((match None::<u8> { Some(v5) => 8u8, None => v3 }) as i32) as usize); let _ = (7u8, false); "" }));
    8
}
fn f2() -> (bool, usize) {
    let mut v8: i32 = p((match Some((5, 2)) { Some(v7) => 4, None => 7 }));
    (true, 7usize)
}
fn f3(a0: &'static str, a1: &'static str, a2: &'static str) -> bool {
    ((3 as u8) < ({ show!(5u8); 6u8 }))
}
fn f4(a0: (&'static str, &'static str), a1: u8, a2: (usize, u8)) -> i32 {
    ((0 + 6) % 60)
}
fn f5(a0: i32) -> usize {
    show!(pick((((0usize) as u8) == (6u8)), false, true));
    7usize
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ ("", 5u8) }));
    show!("f1"); let _ = f1(("", 6u8));
    show!("f1"); let _ = f1(("yy", 1u8));
    show!("f1"); let _ = f1(("", 1u8));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(p(""), pick(false, "yy", "x"), "");
    show!("f3"); let _ = f3(p("yy"), p("x"), p(""));
    show!("f3"); let _ = f3((if true { "x" } else { if false { show!(7u8);
    if false { let mut v9: u8 = 7u8;
    if true { let mut v10: u8 = 0u8;
    let _ = (false, 5u8); } } else { let v11: Option<Option<usize>> = None::<Option<usize>>; } } else { show!(0usize); } "yy" }), "", "yy");
    show!("f3"); let _ = f3(app(|_| "x", 2u8), p("x"), "");
    show!("f4"); let _ = f4(("yy", "yy"), 0u8, (2usize, 8u8));
    show!("f4"); let _ = f4((if true { let mut v12: Option<u8> = Some(6u8); ("x", "yy") } else { let mut v13: u8 = 7u8; ("", "yy") }), 3u8, (5usize, 3u8));
    show!("f4"); let _ = f4(pick(true, ("", "x"), ("", "x")), 1u8, (0usize, 3u8));
    show!("f4"); let _ = f4(("x", "x"), 0u8, (6usize, 1u8));
    show!("f5"); let _ = f5(((2 + 1) % 60));
    show!("f5"); let _ = f5((if true { let _ = None::<u8>; let _ = None::<u8>; 4 } else { show!("yy"); let _ = Some("yy"); 3 }));
    show!("f5"); let _ = f5(once(|| 8));
    show!("f5"); let _ = f5(f1(("", 6u8)));
}

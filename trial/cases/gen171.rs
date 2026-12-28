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
fn f0(a0: (i32, u8)) -> usize {
    let v1: (bool, (u8, &'static str)) = (!(pick(true, true, true)), (5u8, "yy"));
    5usize
}
fn f1(a0: (&'static str, u8), a1: usize, a2: u8) -> &'static str {
    show!(a1);
    p("x")
}
fn f2(a0: &'static str, a1: &'static str) -> &'static str {
    let mut v3: bool = ({ let mut v2: (i32, bool) = (((8u8) as i32), false); false });
    a0
}
fn f3() -> u8 {
    if let Some(v7) = (if !true { (match Some(2u8) { Some(v5) => None::<bool>, None => Some(false) }) } else { let mut v6: i32 = 4; Some(true) }) { let v8: bool = ({ v7 });
    let v10 = |v9: u8| { (v9, (match Some("yy") { Some(v11) => 7usize, None => 4usize })) }; let _ = v10(2u8); let _ = v10(1); }
    for v12 in 0..3u8 { show!(p(((v12 + v12) % 60)));
    let v13: usize = 8usize; }
    5u8
}
fn f4(a0: i32, a1: (bool, i32)) -> (u8, u8) {
    ((match Some(6u8) { Some(v14) => v14, None => 3u8 }), 1u8)
}
fn f5(a0: u8, a1: (&'static str, bool), a2: Option<&'static str>) -> i32 {
    let v17 = |v16: u8| { show!((({ ((6u8) as usize) }) < (pick(!true, ("yy").len(), ((7usize + 2usize) % 60))))); "" }; let _ = v17(6u8); let _ = v17(7);
    4
}
fn main() {
    show!("f0"); let _ = f0((4, 7u8));
    show!("f0"); let _ = f0((0, 7u8));
    show!("f0"); let _ = f0((8, 3u8));
    show!("f0"); let _ = f0(pick(true, (3, 5u8), (7, 1u8)));
    show!("f1"); let _ = f1(("x", 4u8), ("yy").len(), 2u8);
    show!("f1"); let _ = f1(("", 5u8), 0usize, 6u8);
    show!("f1"); let _ = f1(pick(true, ("x", 4u8), ("x", 7u8)), 0usize, 1u8);
    show!("f1"); let _ = f1(({ ("yy", 4u8) }), ((3u8) as usize), 6u8);
    show!("f2"); let _ = f2(p("x"), (match Some(3usize) { Some(v4) => "", None => "yy" }));
    show!("f2"); let _ = f2(p(""), pick(false, "x", "yy"));
    show!("f2"); let _ = f2(p("x"), p(""));
    show!("f2"); let _ = f2(pick(true, "", ""), "x");
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((6 + 2) % 60), (false, 1));
    show!("f4"); let _ = f4((2 * 5 % 20), (false, 7));
    show!("f4"); let _ = f4(p(4), pick(false, (false, 7), (true, 4)));
    show!("f4"); let _ = f4(({ let v15: &'static str = ""; show!(1usize); 6 }), (true, 6));
    show!("f5"); let _ = f5(((0u8 + 5u8) % 60), ("yy", true), None::<&'static str>);
    show!("f5"); let _ = f5((match None::<usize> { Some(v18) => 7u8, None => 6u8 }), ("x", true), Some(""));
    show!("f5"); let _ = f5(risk(6u8), ("yy", true), Some(""));
    show!("f5"); let _ = f5(8u8, ("x", true), Some("yy"));
}

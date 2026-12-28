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
fn f0(a0: (u8, bool), a1: (u8, bool)) -> u8 {
    let _ = Some((1 < ((2usize) as i32)));
    let mut v1: usize = ((6usize) * 5usize % 20);
    show!(7);
    v1 = (v1 * 2usize % 20);
    for v2 in 0..2u8 { show!((match (if app(|_| true, 2u8) { Some(Some(false)) } else { Some(None::<bool>) }) { Some(v3) => once(|| (v2 < (7u8))), None => pick((match Some(None::<u8>) { Some(v4) => false, None => false }), ({ false }), (true || true)) }));
if (if false { false } else { let mut v5: &'static str = p("yy"); true }) { break }     let v6: u8 = risk(v2); }
    let v8: bool = (((if true { 6 } else { let mut v7: usize = 7usize; 1 }) * 8 % 20) < 8);
    2u8
}
fn f1(a0: u8, a1: bool) -> Option<u8> {
    (match (Some(2u8)).map(|v9| "") { Some(v10) => None::<u8>, None => None::<u8> })
}
fn f2(a0: usize, a1: bool, a2: u8) -> u8 {
    let v11: Option<bool> = Some(a1);
    show!(a0);
    let v12: u8 = ((a2 + pick((a2 < a2), (a2 * 3u8 % 20), 3u8)) % 60);
    v12
}
fn f3(a0: &'static str) -> bool {
    let v14: Option<i32> = Some(app(|_| (match Some((0usize, "yy")) { Some(v13) => 5, None => 1 }), 0u8));
    true
}
fn f4(a0: &'static str, a1: (&'static str, usize), a2: &'static str) -> i32 {
    p((6 * 8 % 20))
}
fn f5() -> u8 {
    p(p(6u8))
}
fn main() {
    show!("f0"); let _ = f0((8u8, false), (4u8, true));
    show!("f0"); let _ = f0((7u8, true), (2u8, true));
    show!("f0"); let _ = f0((5u8, true), (8u8, true));
    show!("f0"); let _ = f0((7u8, true), (1u8, true));
    show!("f1"); let _ = f1(((1usize) as u8), !true);
    show!("f1"); let _ = f1(pick(true, 4u8, 1u8), false);
    show!("f1"); let _ = f1(({ 8u8 }), (7 == 4));
    show!("f1"); let _ = f1(risk(1u8), (false && false));
    show!("f2"); let _ = f2(("yy").len(), ((8usize) == (7usize)), 4u8);
    show!("f2"); let _ = f2(6usize, !true, 2u8);
    show!("f2"); let _ = f2(pick(true, 8usize, 3usize), false, 6u8);
    show!("f2"); let _ = f2(1usize, ((5usize) < (4usize)), 2u8);
    show!("f3"); let _ = f3((if true { "x" } else { let mut v15: i32 = 5; let mut v16: ((u8, u8), &'static str) = ((7u8, 7u8), "yy"); "yy" }));
    show!("f3"); let _ = f3(({ let mut v17: &'static str = "x"; show!(6u8); "" }));
    show!("f3"); let _ = f3("yy");
    show!("f3"); let _ = f3(once(|| "yy"));
    show!("f4"); let _ = f4("yy", ("", 6usize), "");
    show!("f4"); let _ = f4(app(|_| "", 7u8), ("yy", 0usize), "");
    show!("f4"); let _ = f4(({ show!(8u8); show!(0u8); "yy" }), ("x", 4usize), "yy");
    show!("f4"); let _ = f4((if false { let _ = (2u8, 8usize); for v18 in 0..2u8 { show!(4u8);
if false { break }     let v20 = |v19: u8| { show!(0u8); let v21: i32 = 4; (1u8, 0u8) }; let _ = v20(0u8); let _ = v20(5); } "x" } else { let v23 = |v22: u8| { ("yy", 7usize) }; let _ = v23(2u8); let _ = v23(0); let mut v24: &'static str = "yy"; "" }), ("yy", 5usize), "");
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

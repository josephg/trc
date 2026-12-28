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
fn f0(a0: (bool, u8), a1: Option<bool>) -> usize {
    let v1: bool = ((pick((4 < 5), pick(true, 6usize, 3usize), ("x").len())) == (p(((5usize + 5usize) % 60))));
    if v1 { return 1usize; }
    show!(p(""));
    if let Some(v3) = once(|| (Some(0u8)).map(|v2| (false, true))) { show!((if ((!true) && (5 < 6)) { let v4: (u8, (usize, usize)) = (3u8, (3usize, 2usize)); v1 } else { v1 })); }
    8usize
}
fn f1(a0: Option<u8>, a1: (&'static str, i32)) -> &'static str {
    (match (Some(1u8)).map(|v5| false) { Some(v6) => "x", None => "yy" })
}
fn f2(a0: bool) -> u8 {
    ((({ let mut v9: usize = 0usize; 5u8 }) + 8u8) % 60)
}
fn f3() -> i32 {
    let v13 = |v12: u8| { show!(pick(((match Some((6usize, 0u8)) { Some(v14) => false, None => false }) && (!true)), ((f0((false, 0u8), None::<bool>)) * 8usize % 20), 1usize)); let mut v15: bool = false; 1 }; let _ = v13(4u8); let _ = v13(6);
    1
}
fn f4() -> bool {
    (((7 + 8) % 60) < 5)
}
fn f5(a0: (&'static str, &'static str), a1: Option<u8>) -> bool {
    show!((if (((5u8 + 7u8) % 60) < (4u8)) { false } else { false }));
    true
}
fn main() {
    show!("f0"); let _ = f0((false, 8u8), Some(false));
    show!("f0"); let _ = f0(app(|_| (false, 8u8), 8u8), Some(false));
    show!("f0"); let _ = f0((true, 1u8), Some(true));
    show!("f0"); let _ = f0((true, 8u8), None::<bool>);
    show!("f1"); let _ = f1(Some(1u8), ("", 6));
    show!("f1"); let _ = f1((Some(2u8)).map(|v7| v7), ("x", 7));
    show!("f1"); let _ = f1((Some(3u8)).map(|v8| 6u8), ("x", 3));
    show!("f1"); let _ = f1(app(|_| None::<u8>, 7u8), ("x", 4));
    show!("f2"); let _ = f2(!true);
    show!("f2"); let _ = f2((if true { if false { show!(true);
    show!(0u8); } true } else { let mut v10: (usize, u8) = (7usize, 7u8); false }));
    show!("f2"); let _ = f2((match Some(false) { Some(v11) => v11, None => false }));
    show!("f2"); let _ = f2((1 == 8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(("x", "x"), Some(2u8));
    show!("f5"); let _ = f5(("x", "yy"), Some(3u8));
    show!("f5"); let _ = f5(pick(true, ("yy", "x"), ("", "yy")), Some(0u8));
    show!("f5"); let _ = f5((match None::<Option<usize>> { Some(v16) => ("", "yy"), None => ("", "yy") }), None::<u8>);
}

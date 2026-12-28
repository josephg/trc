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
fn f0(a0: (i32, u8), a1: Option<u8>, a2: bool) -> i32 {
    let mut v15: i32 = (((if false { 1usize } else { for v1 in 0..3u8 { let mut v2: bool = ((a2 || (!false)) || a2);
if v2 { break }     for v3 in 0..3u8 { let mut v11: (usize, &'static str) = (match (if ((4u8) == (4u8)) { let mut v4: u8 = v3; Some(8usize) } else { let mut v6: u8 = pick(a2, pick((match Some(Some(2usize)) { Some(v5) => true, None => true }), v3, v3), v1); let mut v9: (i32, usize) = ((match Some(3) { Some(v7) => (if true { v7 } else { v7 }), None => (match Some(("x", 6)) { Some(v8) => 7, None => 6 }) }), 5usize); Some(7usize) }) { Some(v10) => (8usize, "yy"), None => (6usize, "yy") });
    let mut v12: u8 = 0u8; } } let v14 = |v13: u8| { show!(v13); true }; let _ = v14(7u8); let _ = v14(3); 3usize }) * 4usize % 20) as i32);
    7
}
fn f1() -> usize {
    let mut v20: Option<(i32, bool)> = pick(({ let v18: u8 = p(((1u8 + 2u8) % 60)); (false || false) }), Some(pick(false, (4, true), (4, true))), (match Some(Some(4)) { Some(v19) => Some((8, true)), None => Some((3, false)) }));
    show!((p("x")).len());
    for v21 in 0..3u8 { let mut v22: u8 = v21;
if !false { break }     let mut v23: usize = ((({ "yy" }).len()) * 1usize % 20); }
    1usize
}
fn f2(a0: (i32, &'static str)) -> u8 {
    app(|_| ((4usize) as u8), 6u8)
}
fn f3(a0: u8) -> bool {
    (((4u8) as i32) < 5)
}
fn f4(a0: u8) -> i32 {
    if ((a0 as i32) < ({ 4 })) { let v31: ((&'static str, i32), u8) = ({ show!((if !(if false { let v28: &'static str = once(|| p("x")); true } else { false }) { true } else { let v29: usize = 3usize; if true { if true { let v30: (u8, Option<usize>) = (6u8, None::<usize>); }
    show!(3usize); } true })); (("", 2), 6u8) });
    if true { return 6; } } else { let mut v32: usize = 1usize; }
    5
}
fn f5(a0: u8, a1: &'static str, a2: usize) -> u8 {
    let mut v35: (bool, usize) = pick(!(if true { let mut v34: usize = a2; true } else { false }), (true, 0usize), (true, 2usize));
    5u8
}
fn main() {
    show!("f0"); let _ = f0((match Some(5u8) { Some(v16) => (4, 2u8), None => (7, 6u8) }), Some(4u8), true);
    show!("f0"); let _ = f0((if true { show!(6usize); (1, 3u8) } else { (8, 2u8) }), None::<u8>, false);
    show!("f0"); let _ = f0((6, 7u8), Some(7u8), false);
    show!("f0"); let _ = f0(({ let mut v17: (u8, u8) = (1u8, 3u8); (6, 3u8) }), None::<u8>, true);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((0, "x"));
    show!("f2"); let _ = f2((6, ""));
    show!("f2"); let _ = f2((5, "yy"));
    show!("f2"); let _ = f2((match None::<(usize, u8)> { Some(v24) => (1, ""), None => (1, "x") }));
    show!("f3"); let _ = f3(((2u8 + 2u8) % 60));
    show!("f3"); let _ = f3(risk(7u8));
    show!("f3"); let _ = f3(({ let mut v25: Option<u8> = Some(1u8); let v27 = |v26: u8| { 6usize }; let _ = v27(5u8); let _ = v27(3); 5u8 }));
    show!("f3"); let _ = f3((8 as u8));
    show!("f4"); let _ = f4(risk(5u8));
    show!("f4"); let _ = f4(({ let mut v33: usize = 4usize; 5u8 }));
    show!("f4"); let _ = f4(((5u8 + 1u8) % 60));
    show!("f4"); let _ = f4(risk(2u8));
    show!("f5"); let _ = f5(risk(0u8), p("yy"), 5usize);
    show!("f5"); let _ = f5(once(|| 7u8), p("x"), 2usize);
    show!("f5"); let _ = f5(once(|| 6u8), app(|_| "yy", 1u8), 0usize);
    show!("f5"); let _ = f5(once(|| 8u8), p("x"), 1usize);
}

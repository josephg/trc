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
fn f0() -> usize {
    (if (false && true) { 0usize } else { 1usize })
}
fn f1() -> u8 {
    show!(3);
    ((risk(5u8)) * 1u8 % 20)
}
fn f2(a0: Option<usize>, a1: usize, a2: &'static str) -> i32 {
    let mut v1: u8 = ((f1()) * 4u8 % 20);
    let v6: (u8, u8) = (((if true { if let Some(v2) = Some(8) { v1 = app(|_| (match Some("x") { Some(v3) => 6u8, None => 3u8 }), 2u8);
    let mut v4: &'static str = "yy"; } 5 } else { let mut v5: (i32, usize) = (7, 3usize); 6 }) as u8), v1);
    6
}
fn f3(a0: i32, a1: (usize, bool)) -> (u8, usize) {
    let mut v10: i32 = a0;
    let _ = ((false || true), ({ let v12 = |v11: u8| { v11 }; let _ = v12(5u8); let _ = v12(4); if let Some(v13) = Some((8, 3u8)) { if let Some(v14) = Some((7u8, 1u8)) { let mut v15: bool = false;
    let v16: u8 = 1u8; }
    let mut v17: (&'static str, (usize, bool)) = ("yy", (1usize, true)); } 7 }));
    (0u8, 3usize)
}
fn f4(a0: (u8, u8)) -> u8 {
    let mut v18: usize = (p("yy")).len();
    if ((app(|_| 2, 0u8)) == (if true { if ({ if false { return 3u8; } let mut v19: i32 = 3; false }) { return 0u8; } 1 } else { show!(true); v18 = (v18 + 8usize) % 50; 1 })) { if let Some(v20) = Some(false) { let mut v21: ((u8, &'static str), u8) = ((7u8, ""), 7u8); }
    let v23 = |v22: u8| { let v24: (&'static str, u8) = ("", 0u8); if false { let _ = None::<usize>; } v22 }; let _ = v23(4u8); let _ = v23(2); }
    7u8
}
fn f5(a0: Option<usize>) -> (i32, usize) {
    (match Some(("x", 3)) { Some(v25) => (4, 3usize), None => (4, 7usize) })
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
    show!("f2"); let _ = f2((match Some(4usize) { Some(v7) => None::<usize>, None => Some(6usize) }), 7usize, "yy");
    show!("f2"); let _ = f2((Some(2u8)).map(|v8| 7usize), 5usize, "yy");
    show!("f2"); let _ = f2((if true { None::<usize> } else { let v9: usize = 8usize; None::<usize> }), 2usize, "");
    show!("f2"); let _ = f2(pick(false, None::<usize>, Some(7usize)), 7usize, "x");
    show!("f3"); let _ = f3(2, ({ (6usize, false) }));
    show!("f3"); let _ = f3(((1usize) as i32), once(|| (7usize, true)));
    show!("f3"); let _ = f3(once(|| 0), (4usize, false));
    show!("f3"); let _ = f3(pick(true, 3, 2), (7usize, true));
    show!("f4"); let _ = f4(app(|_| (5u8, 0u8), 4u8));
    show!("f4"); let _ = f4((8u8, 4u8));
    show!("f4"); let _ = f4((3u8, 4u8));
    show!("f4"); let _ = f4((7u8, 2u8));
    show!("f5"); let _ = f5(Some(3usize));
    show!("f5"); let _ = f5((None::<u8>).map(|v26| 1usize));
    show!("f5"); let _ = f5((Some(4u8)).map(|v27| 6usize));
    show!("f5"); let _ = f5((Some(2u8)).map(|v28| 2usize));
}

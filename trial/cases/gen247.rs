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
fn f0(a0: (u8, i32), a1: (u8, usize)) -> bool {
    let v2 = |v1: u8| { show!(pick(once(|| ((3usize) < (0usize))), ((pick(true, 8, 1)) * 3 % 20), (if false { 7 } else { show!(6usize); 5 }))); show!(4); 1usize }; let _ = v2(2u8); let _ = v2(7);
    false
}
fn f1() -> bool {
    once(|| !true)
}
fn f2() -> usize {
    if let Some(v5) = (pick(false, Some(5u8), None::<u8>)).map(|v4| v4) {  }
    show!((if pick(f0((5u8, 1), (2u8, 1usize)), (true && false), (if true { let mut v6: &'static str = p(""); false } else { let mut v18: bool = (if pick(once(|| false), (false || false), !true) { if let Some(v12) = (if ((1u8) == (3u8)) { if f0((8u8, 7), (4u8, 8usize)) { return 0usize; } once(|| None::<usize>) } else { for v7 in 0..4u8 { let mut v10: u8 = (match (match Some("x") { Some(v8) => Some(("yy", 7u8)), None => Some(("yy", 5u8)) }) { Some(v9) => risk(v7), None => v7 });
    let v11: usize = 8usize; } Some(6usize) }) { for v13 in 0..2u8 { let v15 = |v14: u8| { v14 }; let _ = v15(2u8); let _ = v15(6);
    let v16: &'static str = ""; } } let mut v17: (u8, &'static str) = (3u8, "yy"); true } else { show!("yy"); show!(false); false }); v18 })) { 8usize } else { 2usize }));
    4usize
}
fn f3(a0: i32, a1: usize, a2: (i32, i32)) -> bool {
    !(once(|| false))
}
fn f4(a0: bool, a1: u8, a2: bool) -> bool {
    if let Some(v20) = Some(("x", true)) { show!(3u8);
    let v21: i32 = 7; }
    a2
}
fn f5(a0: u8, a1: Option<u8>, a2: &'static str) -> i32 {
    (if ((7usize) < (5usize)) { 0 } else { let mut v22: usize = 5usize; 1 })
}
fn main() {
    show!("f0"); let _ = f0(({ (4u8, 8) }), (6u8, 3usize));
    show!("f0"); let _ = f0(({ for v3 in 0..3u8 { show!(4u8);
if true { break }     show!(3); } (3u8, 2) }), (6u8, 0usize));
    show!("f0"); let _ = f0(({ show!("yy"); (1u8, 0) }), (6u8, 5usize));
    show!("f0"); let _ = f0((6u8, 5), (1u8, 0usize));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(((6 + 8) % 60), 3usize, (1, 6));
    show!("f3"); let _ = f3((match Some(8) { Some(v19) => v19, None => 2 }), 2usize, (1, 8));
    show!("f3"); let _ = f3(pick(true, 0, 5), 3usize, (6, 2));
    show!("f3"); let _ = f3(once(|| 2), ("x").len(), (3, 6));
    show!("f4"); let _ = f4((4 < 5), 3u8, false);
    show!("f4"); let _ = f4((true && false), 4u8, true);
    show!("f4"); let _ = f4(((8u8) == (4u8)), 7u8, true);
    show!("f4"); let _ = f4(pick(false, true, false), 2u8, false);
    show!("f5"); let _ = f5(((3u8) * 7u8 % 20), Some(4u8), "x");
    show!("f5"); let _ = f5(risk(1u8), pick(false, Some(2u8), None::<u8>), "");
    show!("f5"); let _ = f5(3u8, (match None::<&'static str> { Some(v23) => Some(1u8), None => Some(4u8) }), "");
    show!("f5"); let _ = f5(((0u8 + 8u8) % 60), None::<u8>, "yy");
}

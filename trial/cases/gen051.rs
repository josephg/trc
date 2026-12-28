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
    let _ = (p(""), 1usize);
    let mut v1: u8 = (((p("")).len()) as u8);
    let v2: u8 = p(p(((8usize) as u8)));
    v1 = (v1 + v2) % 50;
    let _ = (((pick(true, v2, v1)) as usize), (0 < (if false { 4 } else { 0 })));
    let v3: &'static str = p("");
    v1 = (v1 + v2) % 50;
    let mut v5: i32 = ((match Some(true) { Some(v4) => v2, None => pick(false, 7u8, 1u8) }) as i32);
    show!(v2);
    let v6: usize = ({ show!(once(|| p(v2))); 7usize });
    v5 = (v5 + ((3u8) as i32)) % 50;
    if let Some(v7) = Some((false, 8)) { if let Some(v8) = Some((2usize, 5u8)) { let v9: Option<(&'static str, &'static str)> = Some(("x", ""));
    if true { return v6; } }
    let v10: (bool, bool) = (true, true); }
    4usize
}
fn f1() -> i32 {
    app(|_| p(4), 6u8)
}
fn f2(a0: u8, a1: u8) -> usize {
    (match Some(false) { Some(v11) => 8usize, None => 8usize })
}
fn f3(a0: (u8, u8), a1: Option<bool>, a2: u8) -> (usize, u8) {
    let mut v17: Option<i32> = (match pick(!true, Some(4), Some(1)) { Some(v14) => Some(v14), None => (match Some(true) { Some(v15) => Some(3), None => (Some(8u8)).map(|v16| 4) }) });
    v17 = v17;
    v17 = v17;
    let _ = (((5 + p(2)) % 60), a2);
    let mut v19: (bool, (u8, i32)) = (((!true) || (1 < 2)), (if !false { (4u8, 4) } else { show!((match a1 { Some(v18) => pick(v18, p(""), "x"), None => "" })); (2u8, 1) }));
    (4usize, 2u8)
}
fn f4(a0: (&'static str, bool), a1: i32, a2: usize) -> i32 {
    a1
}
fn f5(a0: &'static str, a1: (i32, i32)) -> u8 {
    if !false { return risk(8u8); }
    5u8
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
    show!("f2"); let _ = f2(p(2u8), once(|| 8u8));
    show!("f2"); let _ = f2(((8u8 + 3u8) % 60), 2u8);
    show!("f2"); let _ = f2(((7u8 + 7u8) % 60), 6u8);
    show!("f2"); let _ = f2((if true { 0u8 } else { let v13 = |v12: u8| { v12 }; let _ = v13(3u8); let _ = v13(0); 3u8 }), 0u8);
    show!("f3"); let _ = f3((6u8, 5u8), Some(true), 0u8);
    show!("f3"); let _ = f3((6u8, 8u8), Some(false), 1u8);
    show!("f3"); let _ = f3(app(|_| (6u8, 5u8), 6u8), (None::<u8>).map(|v20| true), 4u8);
    show!("f3"); let _ = f3(({ show!(false); (0u8, 2u8) }), Some(true), 6u8);
    show!("f4"); let _ = f4(("yy", true), 1, 6usize);
    show!("f4"); let _ = f4(("yy", false), 1, 2usize);
    show!("f4"); let _ = f4(({ let mut v21: i32 = 5; for v22 in 0..4u8 { if false { if true { let v24 = |v23: u8| { 6 }; let _ = v24(3u8); let _ = v24(2); }
    for v25 in 0..4u8 { let mut v26: u8 = v22;
    show!(3); } }
    if false { let v28 = |v27: u8| { show!("yy"); Some(3usize) }; let _ = v28(6u8); let _ = v28(3);
    let mut v29: usize = 6usize; } else { let _ = ("x", false); } } ("", true) }), 4, 7usize);
    show!("f4"); let _ = f4(pick(true, ("yy", true), ("", false)), 8, 5usize);
    show!("f5"); let _ = f5((if false { let mut v30: ((i32, usize), i32) = ((7, 8usize), 6); "x" } else { "yy" }), (3, 3));
    show!("f5"); let _ = f5(p("x"), (2, 0));
    show!("f5"); let _ = f5(p("yy"), (8, 6));
    show!("f5"); let _ = f5((match Some(3) { Some(v31) => "yy", None => "yy" }), (7, 6));
}

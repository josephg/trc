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
    (((7usize) == (8usize)) || false)
}
fn f1(a0: &'static str, a1: usize, a2: i32) -> i32 {
    (({ 6usize }) as i32)
}
fn f2() -> u8 {
    if (5 == (p(5))) { let v6: usize = pick(({ let mut v5: u8 = app(|_| p(6u8), 1u8); show!(1usize); false }), 5usize, 1usize);
    if let Some(v7) = Some("x") { if let Some(v8) = Some(None::<i32>) { show!(4u8);
    let mut v9: bool = false; }
    show!(4); } }
    7u8
}
fn f3(a0: u8, a1: (usize, &'static str)) -> (u8, u8) {
    (2u8, a0)
}
fn f4(a0: usize, a1: bool) -> u8 {
    let v13 = |v12: u8| { (({ a1 }) && (app(|_| true, 1u8))) }; let _ = v13(5u8); let _ = v13(1);
    for v14 in 0..4u8 { let _ = ({ let mut v15: u8 = risk(app(|_| v14, 1u8)); show!((if ({ (match Some(0u8) { Some(v16) => false, None => a1 }) }) { let v17: &'static str = ""; a1 } else { a1 })); (true, false) });
if false { continue }     for v18 in 0..4u8 { let v20 = |v19: u8| { let v22 = |v21: u8| { show!(a1); let mut v23: u8 = 3u8; 5 }; let _ = v22(7u8); let _ = v22(5); show!(3usize); (3usize, 1u8) }; let _ = v20(3u8); let _ = v20(5);
if true { break }     let mut v24: usize = a0; } }
    8u8
}
fn f5() -> Option<u8> {
    for v26 in 0..4u8 { let mut v29: u8 = (if ((5 < 7) && (pick(true, false, true))) { show!(({ let mut v27: i32 = 3; let v28: bool = true; 7usize })); 1u8 } else { 0u8 });
    if let Some(v30) = None::<bool> { for v31 in 0..4u8 { let v32: u8 = v29;
if true { break }     show!(v30); }
    if false { let v34 = |v33: u8| { 1usize }; let _ = v34(2u8); let _ = v34(0);
    if false { let v35: (usize, (u8, i32)) = (4usize, (8u8, 6));
    let mut v36: (bool, usize) = (true, 1usize); } } } }
    Some(4u8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(p(""), p(4usize), 8);
    show!("f1"); let _ = f1((if true { for v1 in 0..2u8 { let _ = (3usize, 7u8);
    let mut v2: u8 = v1; } "" } else { let mut v3: &'static str = "yy"; v3 }), 0usize, 6);
    show!("f1"); let _ = f1((match Some(0u8) { Some(v4) => "x", None => "" }), 1usize, 6);
    show!("f1"); let _ = f1(p(""), app(|_| 3usize, 2u8), 3);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match Some(5u8) { Some(v10) => v10, None => 3u8 }), (6usize, "yy"));
    show!("f3"); let _ = f3(((7u8 + 6u8) % 60), (2usize, "yy"));
    show!("f3"); let _ = f3((if false { 1u8 } else { if false { let mut v11: &'static str = "yy"; } 5u8 }), (2usize, ""));
    show!("f3"); let _ = f3(f2(), (1usize, ""));
    show!("f4"); let _ = f4(((1u8) as usize), !false);
    show!("f4"); let _ = f4((if true { show!(false); let v25: bool = true; 0usize } else { 8usize }), false);
    show!("f4"); let _ = f4(((3usize) * 5usize % 20), pick(false, true, true));
    show!("f4"); let _ = f4(((4usize) * 3usize % 20), (true && false));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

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
fn f0() -> u8 {
    let v1: (i32, u8) = ((({ 4u8 }) as i32), 4u8);
    (if ((3u8) == (7u8)) { let _ = (2, 7u8); if let Some(v2) = Some(("yy", "yy")) { let v3: u8 = 2u8;
    let _ = (3, 7u8); } 1u8 } else { if let Some(v4) = None::<&'static str> { let v6 = |v5: u8| { let v7: usize = 2usize; 2u8 }; let _ = v6(8u8); let _ = v6(7); } 3u8 })
}
fn f1(a0: &'static str) -> (bool, bool) {
    let mut v8: &'static str = p("x");
    let mut v15: usize = (((match (if true { let _ = once(|| (7u8, "")); let v10 = |v9: u8| { let v11: u8 = v9; for v12 in 0..2u8 { if false { show!(0usize);
    let mut v13: (i32, usize) = (0, 2usize); }
    if true { let _ = (7, false);
    show!(true); } } None::<&'static str> }; let _ = v10(1u8); let _ = v10(7); Some((1, 5u8)) } else { if false { return (true, false); } show!("x"); Some((3, 2u8)) }) { Some(v14) => 7usize, None => 2usize }) + 3usize) % 60);
    (true, false)
}
fn f2(a0: usize, a1: u8) -> usize {
    let mut v16: u8 = a1;
    show!((if !(true && false) { show!("yy"); "yy" } else { "yy" }));
    a0
}
fn f3() -> usize {
    (if ((1u8) < (6u8)) { if let Some(v18) = Some(8) { let v19: u8 = 2u8;
    let mut v20: u8 = 6u8; } 0usize } else { let v22 = |v21: u8| { if true { show!(5u8);
    let _ = (5u8, "x"); } 1usize }; let _ = v22(4u8); let _ = v22(0); 1usize })
}
fn f4(a0: usize, a1: Option<usize>) -> u8 {
    (match (if true { if false { return 5u8; } None::<bool> } else { None::<bool> }) { Some(v23) => 3u8, None => 6u8 })
}
fn f5(a0: u8, a1: u8, a2: usize) -> (&'static str, u8) {
    if (false || false) { return ("yy", a0); }
    let _ = pick((match Some(false) { Some(v26) => pick(false, true, false), None => (if true { for v27 in 0..4u8 { let mut v30: i32 = ({ let _ = (match pick((if false { let _ = (pick((true && true), ((3usize) as i32), ((0 + 5) % 60)), 8usize); let mut v28: i32 = 5; false } else { true }), Some(0usize), Some(5usize)) { Some(v29) => Some(7u8), None => Some(3u8) }); 2 });
    let _ = (7u8, 6u8); } true } else { false }) }), (true, false), (true, true));
    ("x", 3u8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(p("yy"));
    show!("f1"); let _ = f1(p(""));
    show!("f1"); let _ = f1(p("x"));
    show!("f1"); let _ = f1(pick(true, "yy", "yy"));
    show!("f2"); let _ = f2(((8usize) * 4usize % 20), pick(true, 8u8, 7u8));
    show!("f2"); let _ = f2(app(|_| 1usize, 2u8), ((7u8) * 1u8 % 20));
    show!("f2"); let _ = f2(5usize, risk(8u8));
    show!("f2"); let _ = f2(("x").len(), (match Some((true, 0u8)) { Some(v17) => 6u8, None => 3u8 }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(true, 2usize, 0usize), Some(3usize));
    show!("f4"); let _ = f4(({ let mut v24: bool = true; show!(""); 0usize }), Some(0usize));
    show!("f4"); let _ = f4((match Some(1) { Some(v25) => 8usize, None => 3usize }), Some(1usize));
    show!("f4"); let _ = f4(("").len(), Some(8usize));
    show!("f5"); let _ = f5((1 as u8), risk(5u8), 8usize);
    show!("f5"); let _ = f5(risk(6u8), (match Some("x") { Some(v31) => 4u8, None => 1u8 }), 1usize);
    show!("f5"); let _ = f5(f0(), pick(true, 5u8, 2u8), 5usize);
    show!("f5"); let _ = f5((6 as u8), pick(false, 0u8, 7u8), 5usize);
}

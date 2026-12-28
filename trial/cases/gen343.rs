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
fn f0(a0: i32, a1: (&'static str, bool)) -> (u8, &'static str) {
    let v2 = |v1: u8| { ((risk(3u8)) as usize) }; let _ = v2(3u8); let _ = v2(8);
    let _ = (a0, (match (if false { let mut v3: i32 = a0; v3 = v3; None::<(i32, u8)> } else { let v4: i32 = a0; Some((8, 6u8)) }) { Some(v5) => 1, None => 0 }));
    (3u8, "yy")
}
fn f1(a0: u8, a1: (usize, usize)) -> u8 {
    for v8 in 0..2u8 { for v9 in 0..4u8 { let mut v10: i32 = p(7);
    for v11 in 0..2u8 { show!(false);
    let mut v12: u8 = 4u8; } }
    let v13: (usize, bool) = (0usize, false); }
    0u8
}
fn f2(a0: usize) -> Option<u8> {
    (if (if false { if true { if true { for v14 in 0..2u8 { if let Some(v15) = None::<(u8, u8)> { if true { let mut v16: i32 = 3;
    v16 = v16; } else { if let Some(v17) = None::<(usize, &'static str)> { let mut v18: Option<i32> = Some(8); } } } }
    let mut v19: u8 = 4u8; } } let mut v20: &'static str = "yy"; false } else { if true { let mut v21: Option<usize> = Some(4usize);
    v21 = v21; } true }) { let v23 = |v22: u8| { show!(false); let mut v24: u8 = 0u8; (0, 2) }; let _ = v23(7u8); let _ = v23(4); None::<u8> } else { Some(4u8) })
}
fn f3(a0: u8) -> &'static str {
    let mut v25: (i32, u8) = ((((a0 as i32) + ((7u8) as i32)) % 60), 8u8);
    show!(((app(|_| (false && true), 2u8)) && (once(|| ((5usize) == (5usize))))));
    p("yy")
}
fn f4(a0: bool) -> bool {
    let v27: &'static str = ({ if a0 { return true; } let mut v26: i32 = 3; "yy" });
    a0
}
fn f5() -> usize {
    show!((if f4((match None::<u8> { Some(v28) => false, None => true })) { let v29: u8 = 2u8; let _ = ((if (match Some(7) { Some(v30) => false, None => false }) { f4(true) } else { let mut v31: usize = 7usize; let v32: ((u8, u8), (u8, u8)) = ((0u8, 1u8), (5u8, 4u8)); true }), true); v29 } else { 1u8 }));
    0usize
}
fn main() {
    show!("f0"); let _ = f0((if true { let mut v6: bool = true; 6 } else { let mut v7: u8 = 7u8; let _ = None::<&'static str>; 7 }), ("x", true));
    show!("f0"); let _ = f0(((5u8) as i32), ("", false));
    show!("f0"); let _ = f0(((0 + 4) % 60), ("x", true));
    show!("f0"); let _ = f0((4 * 4 % 20), pick(true, ("yy", false), ("", false)));
    show!("f1"); let _ = f1(((0u8 + 3u8) % 60), (4usize, 3usize));
    show!("f1"); let _ = f1(risk(0u8), (3usize, 0usize));
    show!("f1"); let _ = f1(p(7u8), (6usize, 2usize));
    show!("f1"); let _ = f1(pick(false, 2u8, 4u8), (8usize, 2usize));
    show!("f2"); let _ = f2(("yy").len());
    show!("f2"); let _ = f2(p(1usize));
    show!("f2"); let _ = f2(((3usize + 5usize) % 60));
    show!("f2"); let _ = f2(7usize);
    show!("f3"); let _ = f3(once(|| 3u8));
    show!("f3"); let _ = f3(pick(true, 4u8, 1u8));
    show!("f3"); let _ = f3(pick(true, 1u8, 2u8));
    show!("f3"); let _ = f3(({ let _ = (8u8, 1); 3u8 }));
    show!("f4"); let _ = f4(app(|_| true, 8u8));
    show!("f4"); let _ = f4(((6usize) < (0usize)));
    show!("f4"); let _ = f4(((1usize) < (8usize)));
    show!("f4"); let _ = f4((false || false));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

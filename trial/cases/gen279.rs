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
fn f0(a0: (&'static str, bool)) -> usize {
    let v1: (bool, u8) = ((((2usize) * 0usize % 20) < ({ 6usize })), ({ 6u8 }));
    show!(((once(|| risk(3u8)) + (({ if let Some(v2) = Some(5u8) { let v3: (&'static str, &'static str) = ("", "yy");
    show!(1u8); } 0u8 }) * 7u8 % 20)) % 60));
    0usize
}
fn f1(a0: bool, a1: (i32, bool)) -> (i32, &'static str) {
    ({ if let Some(v4) = Some(7u8) { let mut v5: Option<u8> = None::<u8>;
    if a0 { let _ = (0u8, "yy");
    v5 = Some(4u8); } else { if let Some(v6) = Some(5usize) { v5 = Some(6u8);
    let mut v7: usize = v6; } } } (8, "yy") })
}
fn f2(a0: Option<u8>, a1: u8, a2: bool) -> (&'static str, u8) {
    show!(5u8);
    let v11: i32 = pick(a2, (((match Some((true, 4u8)) { Some(v9) => 6, None => 7 }) + (match a0 { Some(v10) => 7, None => 4 })) % 60), (a1 as i32));
    ("", 2u8)
}
fn f3(a0: (bool, &'static str), a1: u8, a2: u8) -> (&'static str, &'static str) {
    if (false && false) { return ("", ""); }
    show!(a1);
    (p("yy"), "")
}
fn f4(a0: Option<bool>, a1: &'static str, a2: u8) -> usize {
    ((({ let mut v14: bool = true; 0usize }) + 4usize) % 60)
}
fn f5(a0: usize, a1: u8, a2: &'static str) -> Option<i32> {
    if true { return Some(2); }
    show!(a1);
    for v16 in 0..3u8 { let v18 = |v17: u8| { let v19: usize = a0; show!(6); a2 }; let _ = v18(7u8); let _ = v18(1); }
    Some(5)
}
fn main() {
    show!("f0"); let _ = f0(("yy", true));
    show!("f0"); let _ = f0(pick(true, ("yy", false), ("yy", true)));
    show!("f0"); let _ = f0(pick(false, ("yy", true), ("yy", true)));
    show!("f0"); let _ = f0(("x", true));
    show!("f1"); let _ = f1(pick(true, true, true), (7, true));
    show!("f1"); let _ = f1(!false, (5, true));
    show!("f1"); let _ = f1(pick(false, false, true), (0, true));
    show!("f1"); let _ = f1(({ show!(0); let mut v8: (u8, (bool, u8)) = (7u8, (false, 5u8)); true }), (2, false));
    show!("f2"); let _ = f2(Some(1u8), ({ let mut v12: usize = 6usize; show!(4); 1u8 }), true);
    show!("f2"); let _ = f2(Some(1u8), ({ 1u8 }), true);
    show!("f2"); let _ = f2(({ Some(5u8) }), 3u8, true);
    show!("f2"); let _ = f2((Some(3u8)).map(|v13| 0u8), 3u8, false);
    show!("f3"); let _ = f3((false, "x"), 5u8, 6u8);
    show!("f3"); let _ = f3((true, "x"), 2u8, 2u8);
    show!("f3"); let _ = f3((true, "x"), 0u8, 2u8);
    show!("f3"); let _ = f3(pick(false, (true, "yy"), (false, "x")), 8u8, 2u8);
    show!("f4"); let _ = f4(Some(true), ({ "yy" }), 8u8);
    show!("f4"); let _ = f4((match None::<&'static str> { Some(v15) => None::<bool>, None => Some(true) }), "", 7u8);
    show!("f4"); let _ = f4(Some(false), pick(true, "", "x"), 7u8);
    show!("f4"); let _ = f4(once(|| Some(true)), "", 8u8);
    show!("f5"); let _ = f5(("yy").len(), ((2u8) * 4u8 % 20), "");
    show!("f5"); let _ = f5(((4usize + 7usize) % 60), 5u8, "x");
    show!("f5"); let _ = f5(pick(true, 1usize, 6usize), 1u8, "x");
    show!("f5"); let _ = f5((match Some(true) { Some(v20) => 6usize, None => 3usize }), 0u8, "x");
}

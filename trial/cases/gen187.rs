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
fn f0() -> i32 {
    let mut v1: usize = pick(((1usize) < (once(|| 8usize))), p(pick(false, 1usize, 1usize)), 0usize);
    5
}
fn f1() -> bool {
    show!((if app(|_| ({ let _ = pick(pick(({ let _ = Some(p("yy")); false }), (false && true), app(|_| false, 2u8)), (p(3usize), 1u8), (1usize, 4u8)); show!("yy"); false }), 7u8) { if true { return true; } let v2: u8 = 5u8; true } else { false }));
    false
}
fn f2(a0: u8, a1: &'static str) -> Option<i32> {
    let mut v3: usize = once(|| ((pick(true, 2usize, 3usize) + once(|| 4usize)) % 60));
    (match (match Some(("", 2usize)) { Some(v4) => Some(Some("")), None => Some(Some("x")) }) { Some(v5) => None::<i32>, None => Some(3) })
}
fn f3(a0: (&'static str, u8), a1: (u8, u8)) -> u8 {
    let v7: &'static str = p("yy");
    let mut v8: bool = once(|| app(|_| (8 < 2), 3u8));
    if let Some(v9) = Some(((1 + 7) % 60)) { let v10: (&'static str, u8) = pick(v8, (v7, p(5u8)), a0);
    let mut v11: bool = (((f0()) < (f0())) || v8); }
    let _ = (((match None::<(usize, i32)> { Some(v12) => 0usize, None => 0usize }) as i32), ({ if (v8 && false) { return (if true { if let Some(v14) = (if (2 < 7) { let mut v13: u8 = 0u8; None::<usize> } else { show!(0u8); show!(5); Some(3usize) }) { let mut v15: Option<bool> = None::<bool>;
    let v17 = |v16: u8| { show!(v16); (3, 6u8) }; let _ = v17(8u8); let _ = v17(4); } 6u8 } else { let _ = Some(7); 2u8 }); } 7u8 }));
    2u8
}
fn f4(a0: u8, a1: usize, a2: bool) -> u8 {
    show!(4u8);
    if let Some(v21) = (if ({ let _ = (a2, app(|_| ((7u8) as usize), 1u8)); true }) { pick(true, Some((1u8, 3usize)), None::<(u8, usize)>) } else { (match Some(4) { Some(v20) => None::<(u8, usize)>, None => None::<(u8, usize)> }) }) { let mut v22: u8 = a0; }
    show!(p(p(((2 + 2) % 60))));
    for v23 in 0..4u8 { let v25 = |v24: u8| { 4 }; let _ = v25(8u8); let _ = v25(8);
if (false || true) { break }     let v27 = |v26: u8| { a0 }; let _ = v27(3u8); let _ = v27(6); }
    if let Some(v29) = Some((if true { let mut v28: i32 = 3; None::<i32> } else { Some(3) })) { show!(a0);
    let _ = (p("x"), p("x")); }
    let v30: (u8, bool) = (a0, !(pick(true, true, a2)));
    let v31: i32 = ((7u8) as i32);
    ({ p(3u8) })
}
fn f5(a0: i32, a1: (&'static str, usize)) -> u8 {
    app(|_| app(|_| 6u8, 8u8), 4u8)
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
    show!("f2"); let _ = f2((4 as u8), p(""));
    show!("f2"); let _ = f2(risk(5u8), ({ "yy" }));
    show!("f2"); let _ = f2((match Some(7u8) { Some(v6) => 6u8, None => 8u8 }), "yy");
    show!("f2"); let _ = f2(((4u8 + 5u8) % 60), "yy");
    show!("f3"); let _ = f3(({ let mut v18: i32 = 6; let v19: u8 = 0u8; ("", 5u8) }), (5u8, 0u8));
    show!("f3"); let _ = f3(("", 4u8), (5u8, 6u8));
    show!("f3"); let _ = f3(("yy", 5u8), (3u8, 8u8));
    show!("f3"); let _ = f3(("yy", 1u8), (6u8, 5u8));
    show!("f4"); let _ = f4(((1usize) as u8), (match Some(6u8) { Some(v32) => 1usize, None => 5usize }), true);
    show!("f4"); let _ = f4(((6u8 + 2u8) % 60), 2usize, false);
    show!("f4"); let _ = f4(once(|| 1u8), p(3usize), true);
    show!("f4"); let _ = f4(risk(4u8), ((7u8) as usize), false);
    show!("f5"); let _ = f5(p(7), ("x", 0usize));
    show!("f5"); let _ = f5(p(0), ("yy", 2usize));
    show!("f5"); let _ = f5(pick(true, 0, 6), ("x", 1usize));
    show!("f5"); let _ = f5((match Some(1u8) { Some(v33) => 6, None => 8 }), ("x", 7usize));
}

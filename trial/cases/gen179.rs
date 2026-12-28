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
fn f0(a0: i32, a1: i32, a2: i32) -> bool {
    if let Some(v1) = ({ if ((6u8) == (8u8)) { return true; } None::<bool> }) { let mut v2: Option<bool> = None::<bool>; }
    false
}
fn f1(a0: &'static str, a1: Option<u8>, a2: bool) -> u8 {
    pick((false || a2), 2u8, 5u8)
}
fn f2() -> bool {
    ((("x").len()) < ({ 4usize }))
}
fn f3(a0: i32, a1: u8, a2: u8) -> u8 {
    if let Some(v9) = (if pick(true, false, true) { once(|| Some(("x", "yy"))) } else { Some(("", "")) }) { let mut v10: Option<bool> = Some(false);
    show!(true); }
    5u8
}
fn f4(a0: (u8, u8), a1: u8, a2: i32) -> u8 {
    let v13 = |v12: u8| { f3(a2, risk(v12), v12) }; let _ = v13(5u8); let _ = v13(1);
    if f2() { return a1; }
    let mut v17: &'static str = (if (match (Some(1u8)).map(|v14| 4usize) { Some(v15) => (a1 == (3u8)), None => true }) { "x" } else { let v16: &'static str = "yy"; v16 });
    a1
}
fn f5(a0: i32) -> u8 {
    if ((f2()) && (a0 == 3)) { show!((match (if app(|_| true, 1u8) { show!(!((3 < a0) && (!true))); Some(6u8) } else { let v19: Option<Option<u8>> = Some(Some(7u8)); Some(2u8) }) { Some(v20) => true, None => false }));
    let _ = (0usize, 8u8); } else { let v21: u8 = 2u8; }
    6u8
}
fn main() {
    show!("f0"); let _ = f0(({ let v4 = |v3: u8| { show!(8); for v5 in 0..3u8 { let mut v6: &'static str = "";
if false { break } } 0u8 }; let _ = v4(2u8); let _ = v4(1); 7 }), 7, 5);
    show!("f0"); let _ = f0(((0u8) as i32), 1, 5);
    show!("f0"); let _ = f0(once(|| 4), ({ 1 }), 1);
    show!("f0"); let _ = f0(0, once(|| 7), 2);
    show!("f1"); let _ = f1(p(""), (None::<u8>).map(|v7| 5u8), false);
    show!("f1"); let _ = f1("", once(|| Some(1u8)), true);
    show!("f1"); let _ = f1(p(""), Some(3u8), false);
    show!("f1"); let _ = f1(p(""), (Some(3u8)).map(|v8| 5u8), false);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(8, (5 as u8), 7u8);
    show!("f3"); let _ = f3(({ show!(3u8); 7 }), 7u8, 5u8);
    show!("f3"); let _ = f3(p(2), ((8u8 + 8u8) % 60), 4u8);
    show!("f3"); let _ = f3(((6u8) as i32), ({ let v11: (u8, (u8, u8)) = (1u8, (6u8, 1u8)); 6u8 }), 5u8);
    show!("f4"); let _ = f4(once(|| (4u8, 6u8)), once(|| 8u8), 6);
    show!("f4"); let _ = f4(app(|_| (5u8, 0u8), 4u8), (match None::<Option<u8>> { Some(v18) => 0u8, None => 4u8 }), 1);
    show!("f4"); let _ = f4((7u8, 5u8), 7u8, 6);
    show!("f4"); let _ = f4((1u8, 4u8), 7u8, 7);
    show!("f5"); let _ = f5(({ let v23 = |v22: u8| { 8u8 }; let _ = v23(8u8); let _ = v23(8); 2 }));
    show!("f5"); let _ = f5(pick(true, 0, 5));
    show!("f5"); let _ = f5((match Some(5u8) { Some(v24) => 8, None => 4 }));
    show!("f5"); let _ = f5(((5u8) as i32));
}

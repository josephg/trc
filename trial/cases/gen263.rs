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
    if (true || false) { return (5 < 8); }
    show!(p("x"));
    let _ = Some(p(""));
    if let Some(v1) = Some(((2usize) as i32)) { let mut v2: i32 = 8; }
    false
}
fn f1(a0: Option<i32>, a1: usize) -> (bool, u8) {
    let v4 = |v3: u8| { for v5 in 0..2u8 { show!(pick(((true || false) && ((1u8) < (5u8))), true, false));
    show!(0); } show!(2usize); v3 }; let _ = v4(7u8); let _ = v4(0);
    (false, 0u8)
}
fn f2(a0: usize, a1: u8, a2: bool) -> u8 {
    let mut v8: ((usize, i32), u8) = ((a0, (match Some("x") { Some(v7) => 1, None => 6 })), a1);
    a1
}
fn f3(a0: Option<&'static str>, a1: (usize, u8), a2: u8) -> i32 {
    if let Some(v12) = (app(|_| None::<u8>, 5u8)).map(|v11| p("yy")) { show!(a2);
    let mut v13: ((u8, i32), bool) = ((((5u8 + a2) % 60), 4), false); }
    3
}
fn f4(a0: u8, a1: (bool, i32), a2: u8) -> u8 {
    show!(((once(|| (5 * 6 % 20))) == ((0usize) as i32)));
    2u8
}
fn f5(a0: usize, a1: u8, a2: Option<bool>) -> u8 {
    let mut v17: (&'static str, i32) = (p("yy"), 8);
    for v18 in 0..2u8 { show!(((match Some("") { Some(v19) => (if false { for v20 in 0..3u8 { v17 = v17;
if (true || false) { break }     v17 = (p("yy"), ((7 + 0) % 60)); } false } else { true }), None => ((1usize) < a0) }) || (pick((0 < 0), !false, app(|_| true, 3u8)))));
    for v21 in 0..4u8 { v17 = v17;
if (a1 < a1) { continue }     let v23 = |v22: u8| { (a0 as u8) }; let _ = v23(0u8); let _ = v23(7); } }
    let mut v24: bool = ({ app(|_| pick(false, true, false), 4u8) });
    a1
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(Some(8), (4 as usize));
    show!("f1"); let _ = f1(Some(0), ({ show!(3); let v6: i32 = 0; 4usize }));
    show!("f1"); let _ = f1(once(|| Some(5)), p(2usize));
    show!("f1"); let _ = f1(({ show!(2u8); Some(3) }), 2usize);
    show!("f2"); let _ = f2((if true { 1usize } else { let mut v9: i32 = 7; 8usize }), 2u8, false);
    show!("f2"); let _ = f2(("yy").len(), (match Some((true, 3u8)) { Some(v10) => 4u8, None => 5u8 }), true);
    show!("f2"); let _ = f2(3usize, ((2u8 + 1u8) % 60), false);
    show!("f2"); let _ = f2(8usize, ((4u8) * 6u8 % 20), false);
    show!("f3"); let _ = f3(Some("x"), (0usize, 8u8), 8u8);
    show!("f3"); let _ = f3((match Some(6u8) { Some(v14) => Some("yy"), None => Some("") }), (0usize, 4u8), 3u8);
    show!("f3"); let _ = f3((Some(4u8)).map(|v15| "x"), (2usize, 6u8), 2u8);
    show!("f3"); let _ = f3(Some("x"), (match None::<u8> { Some(v16) => (4usize, 1u8), None => (1usize, 1u8) }), 8u8);
    show!("f4"); let _ = f4(((8u8 + 1u8) % 60), (false, 5), 3u8);
    show!("f4"); let _ = f4(once(|| 6u8), (true, 2), 0u8);
    show!("f4"); let _ = f4(risk(0u8), app(|_| (true, 2), 2u8), 6u8);
    show!("f4"); let _ = f4(risk(0u8), (true, 6), 8u8);
    show!("f5"); let _ = f5(6usize, ((8u8 + 6u8) % 60), None::<bool>);
    show!("f5"); let _ = f5((0 as usize), (match Some((3usize, 7u8)) { Some(v25) => 2u8, None => 8u8 }), Some(true));
    show!("f5"); let _ = f5(({ let v27 = |v26: u8| { show!(""); let mut v28: i32 = 2; 7u8 }; let _ = v27(0u8); let _ = v27(0); 7usize }), 0u8, Some(true));
    show!("f5"); let _ = f5(((2usize + 0usize) % 60), 8u8, Some(true));
}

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
fn f0(a0: (u8, u8)) -> u8 {
    p(({ 8u8 }))
}
fn f1(a0: &'static str) -> i32 {
    let v2: &'static str = p("x");
    let mut v3: u8 = ((risk(({ 2u8 })) + 7u8) % 60);
    let mut v4: u8 = v3;
    for v5 in 0..4u8 { if true { break }     let _ = (false, 7usize); }
    2
}
fn f2(a0: bool, a1: (usize, u8)) -> (usize, i32) {
    let mut v10: (u8, (bool, u8)) = pick(a0, (7u8, (false, 1u8)), (1u8, (true, 8u8)));
    (if a0 { v10 = (6u8, (false, 4u8)); (8usize, 0) } else { let mut v11: &'static str = "x"; show!(5u8); (4usize, 5) })
}
fn f3(a0: i32, a1: usize) -> bool {
    for v16 in 0..3u8 { show!(p(f0((4u8, v16))));
if ((7u8) < v16) { continue }     show!(((8 < 1) || false)); }
    false
}
fn f4(a0: bool, a1: bool, a2: bool) -> (bool, bool) {
    ((match Some("yy") { Some(v18) => a0, None => a0 }), a1)
}
fn f5(a0: Option<u8>) -> u8 {
    if let Some(v20) = a0.map(|v19| ((7usize) * 1usize % 20)) { let mut v24: i32 = ((once(|| ({ let v21: (Option<u8>, &'static str) = (a0, p("x")); let v23 = |v22: u8| { 6u8 }; let _ = v23(3u8); let _ = v23(0); 2 }))) * 6 % 20); }
    2u8
}
fn main() {
    show!("f0"); let _ = f0((1u8, 2u8));
    show!("f0"); let _ = f0((1u8, 2u8));
    show!("f0"); let _ = f0((6u8, 8u8));
    show!("f0"); let _ = f0((match Some(5) { Some(v1) => (1u8, 7u8), None => (8u8, 3u8) }));
    show!("f1"); let _ = f1((if true { let mut v6: i32 = 8; let mut v7: (&'static str, Option<&'static str>) = ("", Some("x")); "yy" } else { for v8 in 0..2u8 { show!(3u8);
if false { continue }     let v9: bool = false; } "x" }));
    show!("f1"); let _ = f1("x");
    show!("f1"); let _ = f1(p(""));
    show!("f1"); let _ = f1(once(|| "x"));
    show!("f2"); let _ = f2(((7usize) < (1usize)), (6usize, 4u8));
    show!("f2"); let _ = f2((true && true), (7usize, 8u8));
    show!("f2"); let _ = f2((if false { true } else { let mut v12: i32 = 4; true }), (1usize, 1u8));
    show!("f2"); let _ = f2((if true { let _ = ("x", ""); true } else { let mut v13: u8 = 0u8; if true { if false { show!(v13);
    show!(v13); }
    let mut v14: u8 = v13; } else { let mut v15: u8 = 0u8; } true }), (3usize, 3u8));
    show!("f3"); let _ = f3(((5u8) as i32), 0usize);
    show!("f3"); let _ = f3(((1 + 1) % 60), 0usize);
    show!("f3"); let _ = f3((match Some(false) { Some(v17) => 3, None => 1 }), 1usize);
    show!("f3"); let _ = f3(((0u8) as i32), ((7u8) as usize));
    show!("f4"); let _ = f4((1 < 7), false, false);
    show!("f4"); let _ = f4(((0u8) == (8u8)), false, false);
    show!("f4"); let _ = f4((true && true), true, true);
    show!("f4"); let _ = f4(((2u8) < (4u8)), true, true);
    show!("f5"); let _ = f5(({ let v26 = |v25: u8| { show!(2); 8 }; let _ = v26(6u8); let _ = v26(5); Some(2u8) }));
    show!("f5"); let _ = f5(Some(7u8));
    show!("f5"); let _ = f5((Some(0u8)).map(|v27| v27));
    show!("f5"); let _ = f5((Some(0u8)).map(|v28| 3u8));
}

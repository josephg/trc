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
fn f0(a0: (bool, bool), a1: (bool, bool), a2: (i32, i32)) -> i32 {
    once(|| ((6usize) as i32))
}
fn f1(a0: u8, a1: u8, a2: usize) -> (u8, u8) {
    if let Some(v6) = (match Some("") { Some(v5) => (if true { Some((5u8, 0u8)) } else { Some((1u8, 8u8)) }), None => Some((1u8, 2u8)) }) { if false { return v6; }
    let mut v7: (u8, u8) = v6; }
    (7u8, 0u8)
}
fn f2(a0: i32) -> usize {
    let v11: bool = (match ({ pick(true, Some(None::<bool>), None::<Option<bool>>) }) { Some(v9) => !false, None => pick((match None::<bool> { Some(v10) => true, None => true }), false, true) });
    7usize
}
fn f3(a0: u8, a1: &'static str, a2: usize) -> (&'static str, i32) {
    show!(once(|| ((a0 + app(|_| 0u8, 5u8)) % 60)));
    let v23: usize = 7usize;
    if !(!false) { let v24: u8 = a0;
    let v26 = |v25: u8| { for v27 in 0..3u8 { let mut v28: bool = true;
if v28 { continue } } "x" }; let _ = v26(2u8); let _ = v26(1); } else { let mut v29: Option<u8> = None::<u8>; }
    ("x", 1)
}
fn f4(a0: usize, a1: u8, a2: bool) -> u8 {
    risk(a1)
}
fn f5(a0: u8) -> usize {
    let mut v33: (u8, u8) = (3u8, risk(0u8));
    2usize
}
fn main() {
    show!("f0"); let _ = f0((if false { show!(0u8); (true, false) } else { for v1 in 0..4u8 { show!(false);
    let v3 = |v2: u8| { let _ = Some(5u8); 7 }; let _ = v3(6u8); let _ = v3(7); } let mut v4: usize = 5usize; (true, true) }), (false, false), (8, 1));
    show!("f0"); let _ = f0(pick(true, (false, false), (true, true)), (true, false), (8, 8));
    show!("f0"); let _ = f0((false, false), (false, true), (8, 7));
    show!("f0"); let _ = f0((false, true), (false, true), (2, 4));
    show!("f1"); let _ = f1(((7u8 + 7u8) % 60), 4u8, 6usize);
    show!("f1"); let _ = f1((match Some(8u8) { Some(v8) => 3u8, None => 3u8 }), 7u8, 5usize);
    show!("f1"); let _ = f1(((0u8 + 4u8) % 60), 7u8, 3usize);
    show!("f1"); let _ = f1(pick(false, 5u8, 2u8), 5u8, 4usize);
    show!("f2"); let _ = f2(pick(false, 4, 8));
    show!("f2"); let _ = f2(((2 + 2) % 60));
    show!("f2"); let _ = f2((if true { show!("yy"); let v13 = |v12: u8| { show!(false); let v15 = |v14: u8| { let v16: bool = false; "x" }; let _ = v15(6u8); let _ = v15(6); 7 }; let _ = v13(8u8); let _ = v13(3); 3 } else { if false { let mut v17: u8 = 2u8;
    show!(v17); } else { let _ = (1u8, true); } for v18 in 0..3u8 { if true { let v20 = |v19: u8| { 0 }; let _ = v20(2u8); let _ = v20(7);
    let v22 = |v21: u8| { 1 }; let _ = v22(0u8); let _ = v22(6); } } 4 }));
    show!("f2"); let _ = f2(((2 + 5) % 60));
    show!("f3"); let _ = f3(((4u8) * 2u8 % 20), pick(true, "x", "yy"), 6usize);
    show!("f3"); let _ = f3(p(5u8), p(""), 3usize);
    show!("f3"); let _ = f3(risk(1u8), p("yy"), 2usize);
    show!("f3"); let _ = f3(app(|_| 8u8, 4u8), p("x"), 2usize);
    show!("f4"); let _ = f4(f2(7), 4u8, false);
    show!("f4"); let _ = f4((match Some("x") { Some(v30) => 2usize, None => 8usize }), 8u8, false);
    show!("f4"); let _ = f4(((4u8) as usize), (if true { 4u8 } else { if true { let mut v31: i32 = 2;
    let v32: u8 = 6u8; } else {  } 2u8 }), true);
    show!("f4"); let _ = f4(pick(true, 5usize, 7usize), 6u8, false);
    show!("f5"); let _ = f5(f4(3usize, 8u8, true));
    show!("f5"); let _ = f5((match None::<(u8, u8)> { Some(v34) => 6u8, None => 1u8 }));
    show!("f5"); let _ = f5(((2u8 + 2u8) % 60));
    show!("f5"); let _ = f5(((2u8 + 8u8) % 60));
}

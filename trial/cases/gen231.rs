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
fn f0(a0: (usize, &'static str)) -> i32 {
    let _ = (1, ((({ 3 }) + once(|| 5)) % 60));
    let _ = (({ let v1: ((usize, bool), (bool, &'static str)) = ((7usize, false), (false, "yy")); for v2 in 0..3u8 { let mut v3: bool = true;
if false { break }     let mut v4: u8 = 5u8; } 6usize }), 8u8);
    8
}
fn f1(a0: usize) -> bool {
    let v7: u8 = risk(((app(|_| 6u8, 8u8) + once(|| 1u8)) % 60));
    let v10: bool = ((match (Some(0u8)).map(|v8| 3) { Some(v9) => v7, None => 2u8 }) < v7);
    v10
}
fn f2(a0: (u8, bool)) -> usize {
    let v12 = |v11: u8| { v11 }; let _ = v12(6u8); let _ = v12(6);
    for v13 in 0..4u8 {  }
    let mut v14: &'static str = p("x");
    ((((4usize) * 7usize % 20) + ((7usize) * 3usize % 20)) % 60)
}
fn f3(a0: u8) -> u8 {
    if let Some(v16) = pick((false && true), app(|_| Some(None::<u8>), 1u8), Some(Some(2u8))) { let mut v17: bool = (((risk(5u8)) < (5u8)) && true);
    if false { show!(6usize);
    let v19 = |v18: u8| { show!(7u8); if true { show!("x"); } v17 }; let _ = v19(8u8); let _ = v19(4); } }
    a0
}
fn f4() -> i32 {
    show!(pick(((f2((6u8, false))) < ((0usize) * 7usize % 20)), "yy", "yy"));
    5
}
fn f5(a0: bool, a1: u8) -> (bool, &'static str) {
    if a0 { return (a0, "x"); }
    let mut v37: i32 = pick((a0 && a0), ((((7 + 7) % 60) + 4) % 60), ((({ let _ = (app(|_| ((0 + 8) % 60), 8u8), 2); if let Some(v20) = Some(8usize) { if a0 { let _ = ("yy", 4u8);
    let v22 = |v21: u8| { let v24 = |v23: u8| { let mut v25: u8 = a1; 3 }; let _ = v24(1u8); let _ = v24(0); ("", "x") }; let _ = v22(1u8); let _ = v22(1); } else { for v26 in 0..2u8 { for v27 in 0..3u8 { for v28 in 0..3u8 { let mut v29: i32 = 8;
    let v30: usize = v20; }
    if true { let v31: &'static str = "x";
    show!(a0); } else { for v32 in 0..4u8 { let mut v33: i32 = 1;
if false { continue }     v33 = v33; } } }
    let v35 = |v34: u8| { let v36: &'static str = "x"; 5usize }; let _ = v35(2u8); let _ = v35(5); } } } 7 }) + 4) % 60));
    (false, "")
}
fn main() {
    show!("f0"); let _ = f0((3usize, "yy"));
    show!("f0"); let _ = f0(({ let v5: &'static str = "yy"; for v6 in 0..3u8 { let _ = ("x", 2);
if false { continue }     let _ = ("yy", 4u8); } (7usize, "yy") }));
    show!("f0"); let _ = f0((5usize, "x"));
    show!("f0"); let _ = f0((6usize, ""));
    show!("f1"); let _ = f1(((5usize + 0usize) % 60));
    show!("f1"); let _ = f1((if true { 3usize } else { show!("x"); 8usize }));
    show!("f1"); let _ = f1(("").len());
    show!("f1"); let _ = f1(0usize);
    show!("f2"); let _ = f2(({ if true { show!(0usize); } else {  } let v15: bool = false; (7u8, false) }));
    show!("f2"); let _ = f2(({ (8u8, true) }));
    show!("f2"); let _ = f2((5u8, true));
    show!("f2"); let _ = f2((0u8, false));
    show!("f3"); let _ = f3(pick(true, 1u8, 0u8));
    show!("f3"); let _ = f3(once(|| 8u8));
    show!("f3"); let _ = f3(((6u8) * 3u8 % 20));
    show!("f3"); let _ = f3(((6u8 + 3u8) % 60));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(((6usize) < (1usize)), 5u8);
    show!("f5"); let _ = f5(once(|| false), (match Some(2u8) { Some(v38) => v38, None => 1u8 }));
    show!("f5"); let _ = f5(({ let v40 = |v39: u8| { show!(4u8); (false, 4) }; let _ = v40(2u8); let _ = v40(1); true }), 1u8);
    show!("f5"); let _ = f5(pick(true, true, true), 3u8);
}

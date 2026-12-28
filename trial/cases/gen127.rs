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
fn f0() -> &'static str {
    show!(risk(app(|_| p(0u8), 3u8)));
    show!(p("x"));
    if ((0usize) < (6usize)) { return p("x"); }
    let mut v2: usize = (if ({ !false }) { ((app(|_| 7usize, 7u8) + ((5usize + 4usize) % 60)) % 60) } else { (match Some(Some(6u8)) { Some(v1) => 4usize, None => 5usize }) });
    "x"
}
fn f1(a0: (&'static str, u8), a1: bool, a2: bool) -> bool {
    !((4usize) < (1usize))
}
fn f2() -> &'static str {
    p("")
}
fn f3(a0: i32, a1: i32, a2: bool) -> (u8, bool) {
    (if ((0usize) == (2usize)) { if a2 { let mut v6: i32 = a1;
    for v7 in 0..4u8 { let mut v8: u8 = 4u8;
    show!("x"); } } (8u8, true) } else { let v9: u8 = 1u8; if true { let mut v10: (u8, Option<i32>) = (7u8, Some(7));
    let v11: &'static str = ""; } (5u8, true) })
}
fn f4(a0: Option<i32>, a1: &'static str) -> bool {
    let v24: bool = once(|| ({ (if true { let _ = (((p(7u8) + (if true { let mut v20: u8 = risk(risk(4u8)); v20 } else { show!(a1); 2u8 })) % 60), once(|| p(3u8))); let v22 = |v21: u8| { ({ let mut v23: bool = ((pick((true || false), (0 < 3), ((5usize) < (7usize)))) || (f1(("yy", 4u8), f1(("yy", 2u8), true, false), (false || true)))); v21 }) }; let _ = v22(2u8); let _ = v22(4); true } else { false }) }));
    if ((if v24 { 2usize } else { let mut v25: (Option<u8>, Option<i32>) = pick(v24, (Some(6u8), None::<i32>), (None::<u8>, a0)); let mut v28: bool = pick(v24, v24, (match (None::<u8>).map(|v26| 3usize) { Some(v27) => v24, None => v24 })); 8usize }) == (4usize)) { show!(a1);
    let v29: (bool, u8) = (true, 6u8); } else { let v31 = |v30: u8| { let _ = (8usize, false); 7 }; let _ = v31(0u8); let _ = v31(2); }
    false
}
fn f5(a0: (u8, bool), a1: u8) -> bool {
    ((if true { a1 } else { 2u8 }) < (2u8))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let v4 = |v3: u8| { v3 }; let _ = v4(3u8); let _ = v4(4); ("x", 6u8) }), false, false);
    show!("f1"); let _ = f1(("", 7u8), !false, true);
    show!("f1"); let _ = f1(("x", 1u8), false, true);
    show!("f1"); let _ = f1((match None::<u8> { Some(v5) => ("", 6u8), None => ("", 2u8) }), false, true);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(8, ((0usize) as i32), false);
    show!("f3"); let _ = f3((if false { let _ = (5, "yy"); let v13 = |v12: u8| { show!(3u8); let mut v14: u8 = v12; "yy" }; let _ = v13(2u8); let _ = v13(5); 3 } else { if true { let v16 = |v15: u8| { if false { let mut v17: bool = false;
    let mut v18: ((bool, bool), usize) = ((true, false), 2usize); } if false { let v19: i32 = 0; } else { show!(v15); } Some(8u8) }; let _ = v16(0u8); let _ = v16(4); } show!(8); 3 }), 8, true);
    show!("f3"); let _ = f3(1, ((0usize) as i32), true);
    show!("f3"); let _ = f3(((3 + 4) % 60), 7, true);
    show!("f4"); let _ = f4(app(|_| Some(8), 7u8), p(""));
    show!("f4"); let _ = f4(Some(6), ({ "yy" }));
    show!("f4"); let _ = f4(pick(false, Some(8), None::<i32>), "yy");
    show!("f4"); let _ = f4(Some(2), p("yy"));
    show!("f5"); let _ = f5((4u8, true), 3u8);
    show!("f5"); let _ = f5(f3(0, 1, false), 2u8);
    show!("f5"); let _ = f5((7u8, true), 5u8);
    show!("f5"); let _ = f5((0u8, true), 4u8);
}

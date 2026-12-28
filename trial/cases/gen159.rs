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
fn f0(a0: &'static str, a1: &'static str) -> u8 {
    let mut v1: bool = once(|| ((pick(true, 6usize, 4usize)) < ((7u8) as usize)));
    v1 = pick((true || v1), (v1 && true), (if v1 { false } else { let mut v2: usize = ({ if v1 { return ({ 8u8 }); } ((once(|| 2u8)) as usize) }); v1 }));
    show!(({ let mut v12: (bool, u8) = (match ({ if v1 { return pick(v1, 8u8, 6u8); } let _ = (v1, (match (if v1 { let v6: bool = ({ if v1 { for v3 in 0..3u8 { show!(pick(v1, "yy", "x"));
    show!(v3); }
    let v4: usize = 8usize; } let mut v5: usize = 2usize; false }); Some(7u8) } else { let v7: (i32, i32) = (3, 2); let v9 = |v8: u8| { 7u8 }; let _ = v9(4u8); let _ = v9(5); Some(8u8) }) { Some(v10) => 2u8, None => 4u8 })); Some((0, "x")) }) { Some(v11) => (false, 3u8), None => (true, 6u8) }); let _ = ("", "yy"); 0 }));
    6u8
}
fn f1(a0: u8, a1: Option<&'static str>, a2: (i32, &'static str)) -> u8 {
    a0
}
fn f2(a0: bool) -> Option<u8> {
    let v19 = |v18: u8| { ({ ("").len() }) }; let _ = v19(6u8); let _ = v19(3);
    show!(((once(|| (if a0 { 0u8 } else { show!(4u8); 4u8 })) + 6u8) % 60));
    Some(4u8)
}
fn f3(a0: (bool, &'static str), a1: bool, a2: bool) -> bool {
    let v21 = |v20: u8| { let v22: u8 = v20; 3 }; let _ = v21(1u8); let _ = v21(7);
    if a1 { if a1 { return a1; } }
    (match Some(3usize) { Some(v23) => false, None => true })
}
fn f4() -> &'static str {
    if (true && false) { return p("yy"); }
    show!((match Some(app(|_| false, 4u8)) { Some(v25) => ((1 * 1 % 20) * 2 % 20), None => (match (Some(8u8)).map(|v26| 6usize) { Some(v27) => p(0), None => (match Some("x") { Some(v28) => 2, None => 0 }) }) }));
    ""
}
fn f5() -> u8 {
    let _ = pick(!((8usize) < (0usize)), (({ "yy" }), "x"), ("yy", "x"));
    0u8
}
fn main() {
    show!("f0"); let _ = f0(p(""), p(""));
    show!("f0"); let _ = f0(pick(true, "yy", ""), "yy");
    show!("f0"); let _ = f0(p(""), ({ let mut v13: i32 = 0; "yy" }));
    show!("f0"); let _ = f0((if true { let v15 = |v14: u8| { let _ = (2u8, 2u8); 5usize }; let _ = v15(1u8); let _ = v15(1); "x" } else { let mut v16: u8 = 6u8; let v17: i32 = 7; "" }), "");
    show!("f1"); let _ = f1(pick(true, 3u8, 0u8), None::<&'static str>, (0, "x"));
    show!("f1"); let _ = f1(risk(8u8), Some("x"), (6, "yy"));
    show!("f1"); let _ = f1(risk(4u8), Some("yy"), (4, ""));
    show!("f1"); let _ = f1(risk(7u8), Some(""), (3, ""));
    show!("f2"); let _ = f2((false || true));
    show!("f2"); let _ = f2((true || true));
    show!("f2"); let _ = f2((false && false));
    show!("f2"); let _ = f2((false && true));
    show!("f3"); let _ = f3((true, ""), true, true);
    show!("f3"); let _ = f3((true, ""), true, true);
    show!("f3"); let _ = f3((match None::<u8> { Some(v24) => (false, "x"), None => (false, "") }), false, false);
    show!("f3"); let _ = f3((true, ""), true, true);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

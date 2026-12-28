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
    show!(p(""));
    show!(((match Some(7usize) { Some(v1) => ("").len(), None => 7usize }) as i32));
    if ((3u8) < (2u8)) { return once(|| ""); }
    for v2 in 0..2u8 { show!(v2);
    let v3: Option<&'static str> = Some(p("yy")); }
    let v8: Option<(u8, &'static str)> = (match Some((1, "yy")) { Some(v4) => app(|_| Some((2u8, "yy")), 0u8), None => ({ for v5 in 0..3u8 { let mut v6: u8 = ((0u8 + v5) % 60); } (Some(5u8)).map(|v7| (2u8, "yy")) }) });
    "x"
}
fn f1(a0: Option<u8>) -> u8 {
    ((((1u8 + 8u8) % 60) + 4u8) % 60)
}
fn f2(a0: usize) -> Option<u8> {
    let mut v15: Option<(&'static str, i32)> = (if ((8usize) == a0) { if (6 == 3) { return pick(true, None::<u8>, Some(5u8)); } once(|| Some(4u8)) } else { None::<u8> }).map(|v14| ("yy", 1));
    Some(6u8)
}
fn f3(a0: u8, a1: (&'static str, u8)) -> (i32, &'static str) {
    (7, p("yy"))
}
fn f4(a0: u8, a1: &'static str, a2: u8) -> Option<&'static str> {
    let v19: usize = app(|_| ((2usize + 5usize) % 60), 8u8);
    Some("")
}
fn f5(a0: Option<&'static str>) -> i32 {
    (((1u8 + 5u8) % 60) as i32)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((if true { None::<u8> } else { let v9: u8 = 6u8; let mut v10: (u8, usize) = (4u8, 2usize); Some(2u8) }));
    show!("f1"); let _ = f1((match Some(0u8) { Some(v11) => Some(8u8), None => Some(4u8) }));
    show!("f1"); let _ = f1(pick(false, Some(4u8), Some(0u8)));
    show!("f1"); let _ = f1((if false { for v12 in 0..4u8 { let _ = Some(2u8);
    let v13: bool = false; } Some(6u8) } else { None::<u8> }));
    show!("f2"); let _ = f2(({ 3usize }));
    show!("f2"); let _ = f2(pick(true, 1usize, 6usize));
    show!("f2"); let _ = f2((match None::<Option<u8>> { Some(v16) => 7usize, None => 2usize }));
    show!("f2"); let _ = f2(("x").len());
    show!("f3"); let _ = f3(risk(5u8), (if true { ("", 5u8) } else { if true { let mut v17: &'static str = "yy"; } else {  } ("x", 2u8) }));
    show!("f3"); let _ = f3(p(0u8), ("x", 1u8));
    show!("f3"); let _ = f3(risk(1u8), ("", 0u8));
    show!("f3"); let _ = f3((match None::<u8> { Some(v18) => 7u8, None => 3u8 }), ("x", 2u8));
    show!("f4"); let _ = f4((match Some(true) { Some(v20) => 7u8, None => 4u8 }), "x", 8u8);
    show!("f4"); let _ = f4(((1u8) * 6u8 % 20), p(""), 7u8);
    show!("f4"); let _ = f4(((5u8) * 2u8 % 20), p(""), 1u8);
    show!("f4"); let _ = f4(((1u8) * 2u8 % 20), ({ show!(4u8); let _ = (false, 2); "" }), 5u8);
    show!("f5"); let _ = f5((None::<u8>).map(|v21| ""));
    show!("f5"); let _ = f5(({ let v22: usize = 3usize; let v24 = |v23: u8| { 4u8 }; let _ = v24(3u8); let _ = v24(3); None::<&'static str> }));
    show!("f5"); let _ = f5(pick(false, Some("yy"), Some("yy")));
    show!("f5"); let _ = f5((if true { let mut v25: Option<i32> = None::<i32>; Some("") } else { if true { show!(true);
    show!(0u8); } Some("x") }));
}

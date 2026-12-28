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
fn f0(a0: (&'static str, i32), a1: Option<bool>) -> u8 {
    show!(({ let mut v1: u8 = (({ app(|_| 0, 2u8) }) as u8); if ((false && true) || (1 < 2)) { let v3: (i32, &'static str) = (((((0usize) as i32) + (if false { for v2 in 0..4u8 { show!((6 * 2 % 20)); } 3 } else { 0 })) % 60), p("x"));
    let _ = (v1, app(|_| pick(true, 5, 8), 7u8)); } (match a1 { Some(v4) => v4, None => ((0u8) < v1) }) }));
    let mut v34: (i32, (usize, u8)) = (((("").len()) as i32), ((if true { for v5 in 0..4u8 { let v10: (&'static str, &'static str) = (p(""), (match Some((true, 6u8)) { Some(v6) => (if true { let mut v8: Option<u8> = (Some(((6u8 + 0u8) % 60))).map(|v7| 2u8); "" } else { let v9: &'static str = p("x"); "" }), None => p("") }));
    show!(((match Some(5u8) { Some(v11) => ("x").len(), None => ((2usize + 0usize) % 60) }) as u8)); } let v16: (Option<i32>, i32) = pick(!(true || true), ((None::<u8>).map(|v12| 3), pick(true, 3, 5)), (({ let mut v15: bool = ((((3u8 + 8u8) % 60) * 5u8 % 20) < (match Some(8usize) { Some(v13) => app(|_| 2u8, 2u8), None => (match Some(6u8) { Some(v14) => v14, None => 3u8 }) })); Some(4) }), p(8))); 2usize } else { let v18 = |v17: u8| { if pick(((2u8) < v17), ({ if !(match Some("x") { Some(v19) => true, None => true }) { let v21 = |v20: u8| { (((2 + 5) % 60) * 4 % 20) }; let _ = v21(2u8); let _ = v21(2);
    let v23 = |v22: u8| { (pick(true, true, false), (8 as usize)) }; let _ = v23(4u8); let _ = v23(7); } let mut v25: bool = (((if false { 7 } else { let v24: usize = p(pick((3 < 5), p(7usize), ((7usize + 5usize) % 60))); 2 }) < (v17 as i32)) || (pick((0 < 5), (6 < 7), (false && false)))); v25 }), (8 < 8)) { for v26 in 0..3u8 { let v32: (u8, u8) = (if (if (4 < 8) { ((6usize) < (7usize)) } else { (true || false) }) { for v27 in 0..4u8 { show!(app(|_| v17, 0u8));
    let v29: &'static str = pick(app(|_| (match a1 { Some(v28) => true, None => true }), 0u8), p("yy"), p("")); } (v17, ((8u8 + v26) % 60)) } else { if !(match Some("") { Some(v30) => true, None => true }) { for v31 in 0..4u8 { show!((((p("")).len()) as i32));
    let _ = Some(p("yy")); } } (6u8, 7u8) });
    let v33: i32 = 8; } } else { let _ = (4, ""); } show!("x"); 3 }; let _ = v18(8u8); let _ = v18(6); 7usize }), 2u8));
    3u8
}
fn f1(a0: bool) -> usize {
    ((5 as u8) as usize)
}
fn f2(a0: usize, a1: u8, a2: Option<i32>) -> u8 {
    let v38: (u8, bool) = (if (a1 < (0 as u8)) { if (5 == 6) { return ((6u8 + 2u8) % 60); } let _ = (!false, p("")); (7u8, true) } else { let mut v37: (u8, i32) = (4u8, 1); show!(5); (0u8, false) });
    a1
}
fn f3(a0: Option<&'static str>) -> u8 {
    ((0u8) * 1u8 % 20)
}
fn f4(a0: (bool, u8), a1: (&'static str, &'static str), a2: bool) -> bool {
    (if a2 { a2 } else { show!(2u8); false })
}
fn f5(a0: Option<i32>, a1: u8) -> u8 {
    if let Some(v43) = ((Some(0u8)).map(|v42| v42)).map(|v41| ((6u8 + 1u8) % 60)) { let mut v45: i32 = p(({ let mut v44: ((&'static str, u8), &'static str) = (("yy", 3u8), ""); 4 }));
    show!(4usize); }
    8u8
}
fn main() {
    show!("f0"); let _ = f0(({ ("yy", 6) }), pick(true, Some(true), Some(true)));
    show!("f0"); let _ = f0((if true { ("x", 1) } else { ("yy", 4) }), Some(false));
    show!("f0"); let _ = f0((match Some(("x", "x")) { Some(v35) => ("x", 1), None => ("x", 7) }), None::<bool>);
    show!("f0"); let _ = f0(("x", 7), Some(true));
    show!("f1"); let _ = f1(pick(false, false, false));
    show!("f1"); let _ = f1((if true { false } else { let v36: i32 = 5; true }));
    show!("f1"); let _ = f1((true || true));
    show!("f1"); let _ = f1(((1u8) < (8u8)));
    show!("f2"); let _ = f2(((2u8) as usize), f0(("x", 7), Some(true)), None::<i32>);
    show!("f2"); let _ = f2(p(1usize), (5 as u8), Some(3));
    show!("f2"); let _ = f2(("x").len(), pick(true, 1u8, 6u8), Some(0));
    show!("f2"); let _ = f2(pick(true, 4usize, 3usize), 2u8, Some(8));
    show!("f3"); let _ = f3(Some(""));
    show!("f3"); let _ = f3((match None::<usize> { Some(v39) => None::<&'static str>, None => Some("yy") }));
    show!("f3"); let _ = f3(once(|| None::<&'static str>));
    show!("f3"); let _ = f3(Some("x"));
    show!("f4"); let _ = f4((false, 8u8), ("x", "x"), true);
    show!("f4"); let _ = f4(pick(true, (true, 7u8), (false, 2u8)), ("", "yy"), true);
    show!("f4"); let _ = f4((match Some(8u8) { Some(v40) => (true, 2u8), None => (false, 0u8) }), ("yy", ""), false);
    show!("f4"); let _ = f4(pick(false, (false, 7u8), (true, 3u8)), ("x", ""), true);
    show!("f5"); let _ = f5(pick(false, Some(0), Some(1)), 2u8);
    show!("f5"); let _ = f5(Some(6), (2 as u8));
    show!("f5"); let _ = f5(Some(0), f0(("yy", 1), Some(true)));
    show!("f5"); let _ = f5((Some(8u8)).map(|v46| 7), 7u8);
}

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
fn f0(a0: u8, a1: &'static str, a2: u8) -> usize {
    let v2 = |v1: u8| { let v3: u8 = v1; for v4 in 0..2u8 { let v5: &'static str = "";
if false { continue }     show!(0u8); } (6u8, 1u8) }; let _ = v2(0u8); let _ = v2(8);
    0usize
}
fn f1(a0: u8, a1: &'static str, a2: u8) -> (i32, usize) {
    show!(pick((a0 == (pick(true, 4u8, a0))), a1, p("yy")));
    show!(p("yy"));
    let mut v8: &'static str = p("");
    if let Some(v10) = (None::<u8>).map(|v9| ((0u8) as i32)) { v8 = p("");
    if let Some(v11) = Some(p("")) { v8 = p("");
    show!(({ if ({ false }) { return (8, 1usize); } 5usize })); } }
    let mut v12: Option<bool> = Some(((!false) || (true || false)));
    let mut v13: &'static str = v8;
    (((2u8) as i32), ((7usize) * 7usize % 20))
}
fn f2() -> (usize, usize) {
    (f0(6u8, "", 8u8), 0usize)
}
fn f3(a0: (i32, u8), a1: bool, a2: (bool, bool)) -> u8 {
    if ((app(|_| 8, 6u8)) < (app(|_| 4, 3u8))) { let _ = None::<&'static str>;
    let _ = Some(true); }
    2u8
}
fn f4(a0: u8) -> &'static str {
    p("")
}
fn f5(a0: &'static str, a1: bool) -> usize {
    let _ = ({ let _ = ((if ((2usize) == (6usize)) { risk(2u8) } else { risk(1u8) }), f3((3, 4u8), a1, (if a1 { let v20 = |v19: u8| { let _ = (false, 5u8); show!(a1); a1 }; let _ = v20(7u8); let _ = v20(0); show!(3usize); (false, true) } else { show!(a1); (false, true) }))); let v21: u8 = 1u8; (4u8, 0u8) });
    0usize
}
fn main() {
    show!("f0"); let _ = f0(((2usize) as u8), p(""), 7u8);
    show!("f0"); let _ = f0(((5u8) * 2u8 % 20), (match Some(2u8) { Some(v6) => "yy", None => "" }), 6u8);
    show!("f0"); let _ = f0(pick(true, 8u8, 8u8), "", 3u8);
    show!("f0"); let _ = f0(((5usize) as u8), (if true { if false { let mut v7: usize = 0usize; } else {  } "yy" } else { "" }), 1u8);
    show!("f1"); let _ = f1(((2u8 + 3u8) % 60), "yy", 1u8);
    show!("f1"); let _ = f1(0u8, app(|_| "", 8u8), 2u8);
    show!("f1"); let _ = f1(8u8, p("yy"), (if true { for v14 in 0..2u8 { let _ = (0usize, 6);
    for v15 in 0..3u8 { show!(3u8);
    if false { let _ = (2usize, 1u8);
    let mut v16: u8 = 8u8; } } } let v17: (usize, Option<u8>) = (1usize, Some(0u8)); 1u8 } else { 5u8 }));
    show!("f1"); let _ = f1((if false { 0u8 } else { let mut v18: usize = 1usize; 0u8 }), "yy", 5u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((6, 1u8), true, (false, false));
    show!("f3"); let _ = f3((4, 7u8), true, (true, false));
    show!("f3"); let _ = f3((7, 1u8), false, (false, true));
    show!("f3"); let _ = f3((7, 2u8), false, (false, false));
    show!("f4"); let _ = f4(p(6u8));
    show!("f4"); let _ = f4((5 as u8));
    show!("f4"); let _ = f4(((6u8) * 7u8 % 20));
    show!("f4"); let _ = f4(p(1u8));
    show!("f5"); let _ = f5(p("yy"), once(|| true));
    show!("f5"); let _ = f5((if true { let _ = Some(1usize); "yy" } else { "" }), true);
    show!("f5"); let _ = f5(p("x"), pick(false, false, false));
    show!("f5"); let _ = f5(once(|| "x"), ((4usize) < (7usize)));
}

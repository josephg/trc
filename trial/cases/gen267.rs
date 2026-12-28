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
fn f0(a0: i32) -> (i32, usize) {
    ((if false { if true { return (3, 0usize); } a0 } else { show!(4); 3 }), 8usize)
}
fn f1() -> &'static str {
    p("yy")
}
fn f2(a0: (u8, usize), a1: u8, a2: usize) -> usize {
    let mut v2: bool = ({ let _ = Some((if (5 == 4) { let mut v1: u8 = pick(true, 2u8, 7u8); "x" } else { show!(2u8); "x" })); if true { return a2; } true });
    a2
}
fn f3(a0: (u8, &'static str), a1: bool) -> i32 {
    show!((if a1 { ({ let v4: bool = (((match Some((0, true)) { Some(v3) => 7, None => 4 }) as u8) == (risk(app(|_| 0u8, 0u8)))); let mut v5: (bool, (u8, i32)) = pick((v4 || (false && v4)), (false, (0u8, 2)), (true, (3u8, 1))); 7u8 }) } else { let v6: ((usize, &'static str), &'static str) = ((4usize, "yy"), "x"); 2u8 }));
    6
}
fn f4(a0: bool, a1: (u8, u8)) -> usize {
    let v10: i32 = app(|_| (if a0 { for v8 in 0..3u8 { show!(risk(p(2u8)));
    let v9: u8 = v8; } 2 } else { show!(7u8); 0 }), 3u8);
    5usize
}
fn f5(a0: u8, a1: u8) -> u8 {
    let mut v24: bool = pick((((0usize) as i32) < ({ 8 })), pick(((1usize) == (5usize)), false, ((3usize) < (2usize))), (match Some("yy") { Some(v11) => (false || false), None => (if false { let _ = (if ((5usize) < (0usize)) { if let Some(v20) = (Some(a1)).map(|v12| ({ for v13 in 0..4u8 { show!(risk(a1));
if (if true { false } else { let mut v16: usize = pick((match once(|| Some(false)) { Some(v14) => ((0usize) < (2usize)), None => false }), p(((1usize + 7usize) % 60)), ((match Some(4u8) { Some(v15) => 8, None => 6 }) as usize)); show!((({ let mut v17: Option<Option<i32>> = Some((if (false && true) { None::<i32> } else { Some(4) })); a1 }) as i32)); true }) { continue }     for v18 in 0..4u8 { show!(true);
if false { break }     show!(3usize); } } let mut v19: ((&'static str, &'static str), usize) = (("x", ""), 1usize); Some(1u8) })) { let mut v21: Option<i32> = None::<i32>; } Some(true) } else { for v22 in 0..2u8 { show!(4u8);
if false { break }     show!(8u8); } let v23: u8 = a0; None::<bool> }); let _ = (false, 2usize); false } else { true }) }));
    8u8
}
fn main() {
    show!("f0"); let _ = f0(p(2));
    show!("f0"); let _ = f0(((3u8) as i32));
    show!("f0"); let _ = f0(((8usize) as i32));
    show!("f0"); let _ = f0(2);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((8u8, 7usize), 8u8, 6usize);
    show!("f2"); let _ = f2((6u8, 7usize), 3u8, 7usize);
    show!("f2"); let _ = f2((8u8, 3usize), 4u8, 2usize);
    show!("f2"); let _ = f2((0u8, 2usize), 1u8, 8usize);
    show!("f3"); let _ = f3(({ (5u8, "x") }), (true || true));
    show!("f3"); let _ = f3((match Some(3u8) { Some(v7) => (7u8, "yy"), None => (2u8, "") }), false);
    show!("f3"); let _ = f3(once(|| (8u8, "")), ((3usize) < (6usize)));
    show!("f3"); let _ = f3(pick(true, (7u8, ""), (6u8, "x")), true);
    show!("f4"); let _ = f4(pick(false, true, true), (8u8, 7u8));
    show!("f4"); let _ = f4((5 < 2), (6u8, 3u8));
    show!("f4"); let _ = f4((false && true), (0u8, 1u8));
    show!("f4"); let _ = f4(false, (8u8, 6u8));
    show!("f5"); let _ = f5(risk(7u8), risk(4u8));
    show!("f5"); let _ = f5(p(5u8), (match None::<(u8, bool)> { Some(v25) => 8u8, None => 5u8 }));
    show!("f5"); let _ = f5(((1u8 + 7u8) % 60), 3u8);
    show!("f5"); let _ = f5(7u8, ((5u8 + 5u8) % 60));
}

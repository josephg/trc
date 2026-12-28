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
fn f0(a0: i32) -> (&'static str, usize) {
    let mut v1: (i32, i32) = ((((8u8 + 1u8) % 60) as i32), a0);
    once(|| ("", 1usize))
}
fn f1(a0: u8, a1: u8, a2: i32) -> u8 {
    ((a0 + a1) % 60)
}
fn f2(a0: (&'static str, u8), a1: i32) -> u8 {
    if let Some(v7) = ({ Some(3usize) }) { let _ = pick(((a1 < 5) && true), (6u8, ""), (3u8, "yy")); }
    5u8
}
fn f3(a0: (usize, bool), a1: u8) -> Option<&'static str> {
    app(|_| (if true { Some("x") } else { Some("x") }), 1u8)
}
fn f4(a0: usize, a1: u8) -> &'static str {
    for v9 in 0..4u8 { let v11 = |v10: u8| { show!(8u8); show!(a1); 8 }; let _ = v11(0u8); let _ = v11(0); }
    "yy"
}
fn f5(a0: usize, a1: (usize, usize), a2: u8) -> bool {
    let v12: usize = app(|_| p(((7usize) * 3usize % 20)), 8u8);
    let v13: (bool, (u8, i32)) = (!(pick(true, true, true)), pick((3 == 2), (a2, 8), ({ (1u8, 8) })));
    (match ({ for v14 in 0..2u8 { if true { let mut v15: bool = true;
    let v17 = |v16: u8| { 1 }; let _ = v17(2u8); let _ = v17(7); } else { if let Some(v18) = Some("yy") { show!(false); } } } let _ = None::<u8>; Some(1u8) }) { Some(v19) => false, None => true })
}
fn main() {
    show!("f0"); let _ = f0((if true { show!(5); let v2: &'static str = "yy"; 6 } else { let v4 = |v3: u8| { let _ = (1usize, 1); for v5 in 0..4u8 { show!(0);
    show!(v5); } v3 }; let _ = v4(4u8); let _ = v4(5); 1 }));
    show!("f0"); let _ = f0(({ 7 }));
    show!("f0"); let _ = f0(((8u8) as i32));
    show!("f0"); let _ = f0((match Some(7usize) { Some(v6) => 8, None => 4 }));
    show!("f1"); let _ = f1(((4u8 + 2u8) % 60), 7u8, 5);
    show!("f1"); let _ = f1(pick(false, 4u8, 1u8), 0u8, 5);
    show!("f1"); let _ = f1(((8u8) * 8u8 % 20), p(5u8), 7);
    show!("f1"); let _ = f1(((2u8 + 2u8) % 60), 6u8, 3);
    show!("f2"); let _ = f2(("x", 3u8), 8);
    show!("f2"); let _ = f2(once(|| ("yy", 4u8)), p(0));
    show!("f2"); let _ = f2(("", 7u8), ((1 + 1) % 60));
    show!("f2"); let _ = f2(("x", 4u8), 7);
    show!("f3"); let _ = f3((6usize, true), 3u8);
    show!("f3"); let _ = f3((6usize, false), 8u8);
    show!("f3"); let _ = f3((8usize, false), 0u8);
    show!("f3"); let _ = f3(once(|| (6usize, false)), (match Some(3u8) { Some(v8) => v8, None => 4u8 }));
    show!("f4"); let _ = f4(p(6usize), ((2u8 + 6u8) % 60));
    show!("f4"); let _ = f4(once(|| 0usize), 7u8);
    show!("f4"); let _ = f4(8usize, ((2u8 + 1u8) % 60));
    show!("f4"); let _ = f4(((7usize + 5usize) % 60), 6u8);
    show!("f5"); let _ = f5(pick(false, 8usize, 4usize), (5usize, 0usize), 7u8);
    show!("f5"); let _ = f5(3usize, (5usize, 1usize), 7u8);
    show!("f5"); let _ = f5(("x").len(), app(|_| (5usize, 8usize), 5u8), 8u8);
    show!("f5"); let _ = f5(({ 8usize }), (5usize, 5usize), 6u8);
}

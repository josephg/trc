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
fn f0() -> i32 {
    ((5 * 5 % 20) * 1 % 20)
}
fn f1(a0: (bool, i32)) -> (bool, i32) {
    pick((5 == 1), (false, 4), a0)
}
fn f2(a0: &'static str, a1: bool) -> u8 {
    if !a1 { return ((1usize) as u8); }
    let mut v2: u8 = ((({ let _ = (((once(|| 2)) as usize), 8); 4u8 }) + 5u8) % 60);
    4u8
}
fn f3(a0: (usize, u8), a1: u8, a2: (&'static str, i32)) -> (i32, i32) {
    if ((4usize) == (7usize)) { return (8, 4); }
    let mut v6: (bool, bool) = (((app(|_| 8usize, 6u8)) < (("").len())), ((6 as u8) < a1));
    v6 = v6;
    for v7 in 0..3u8 { show!(pick((((3u8) < v7) || ((1usize) < (2usize))), p("x"), p("x")));
    let mut v8: u8 = v7; }
    let v9: u8 = a1;
    ({ let v10: u8 = v9; (1, 1) })
}
fn f4(a0: (bool, usize), a1: i32) -> (i32, usize) {
    let mut v12: (i32, usize) = (pick((a1 == a1), a1, a1), 0usize);
    v12
}
fn f5(a0: bool, a1: u8) -> u8 {
    a1
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((false, 8));
    show!("f1"); let _ = f1((match None::<i32> { Some(v1) => (false, 4), None => (false, 3) }));
    show!("f1"); let _ = f1((true, 7));
    show!("f1"); let _ = f1((false, 2));
    show!("f2"); let _ = f2(({ "" }), pick(true, false, true));
    show!("f2"); let _ = f2(p("yy"), ({ show!(7u8); show!(3u8); true }));
    show!("f2"); let _ = f2(({ "x" }), (match None::<bool> { Some(v3) => false, None => false }));
    show!("f2"); let _ = f2((if true { let mut v4: bool = true; "" } else { let _ = Some(false); let v5: (i32, u8) = (4, 2u8); "" }), true);
    show!("f3"); let _ = f3((3usize, 5u8), 7u8, ("", 5));
    show!("f3"); let _ = f3((3usize, 1u8), 3u8, ("x", 0));
    show!("f3"); let _ = f3(({ let v11: &'static str = ""; (6usize, 4u8) }), 4u8, ("yy", 0));
    show!("f3"); let _ = f3((3usize, 5u8), ((2u8 + 7u8) % 60), ("", 1));
    show!("f4"); let _ = f4((true, 0usize), 1);
    show!("f4"); let _ = f4((false, 8usize), 4);
    show!("f4"); let _ = f4((true, 3usize), 6);
    show!("f4"); let _ = f4((match Some("") { Some(v13) => (false, 6usize), None => (true, 8usize) }), 4);
    show!("f5"); let _ = f5(pick(true, true, true), 6u8);
    show!("f5"); let _ = f5((1 == 7), 6u8);
    show!("f5"); let _ = f5((true && true), 0u8);
    show!("f5"); let _ = f5((true || false), 3u8);
}

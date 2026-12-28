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
fn f0(a0: i32, a1: usize, a2: (bool, bool)) -> i32 {
    ({ a0 })
}
fn f1(a0: bool, a1: u8) -> i32 {
    let mut v2: u8 = a1;
    let v3: ((u8, usize), usize) = ((((v2 + 4u8) % 60), ((3u8) as usize)), 5usize);
    7
}
fn f2() -> u8 {
    pick(once(|| false), 6u8, 6u8)
}
fn f3(a0: (usize, usize), a1: (bool, i32)) -> &'static str {
    ({ let v5: u8 = 6u8; "x" })
}
fn f4(a0: &'static str, a1: i32) -> Option<u8> {
    pick((match None::<u8> { Some(v7) => false, None => true }), Some(0u8), None::<u8>)
}
fn f5() -> bool {
    if (match Some(3usize) { Some(v13) => false, None => false }) { return true; }
    false
}
fn main() {
    show!("f0"); let _ = f0(7, ((3usize + 0usize) % 60), (false, false));
    show!("f0"); let _ = f0(((0usize) as i32), 0usize, (true, true));
    show!("f0"); let _ = f0(app(|_| 3, 4u8), (match Some(("x", 3u8)) { Some(v1) => 7usize, None => 7usize }), (true, false));
    show!("f0"); let _ = f0(((1usize) as i32), ("yy").len(), (false, false));
    show!("f1"); let _ = f1(((0usize) < (7usize)), 0u8);
    show!("f1"); let _ = f1(((6usize) < (5usize)), 7u8);
    show!("f1"); let _ = f1((if true { show!(4u8); false } else { let mut v4: u8 = 2u8; show!("yy"); false }), 5u8);
    show!("f1"); let _ = f1(((4usize) < (6usize)), 4u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((3usize, 2usize), (false, 0));
    show!("f3"); let _ = f3((3usize, 5usize), (false, 0));
    show!("f3"); let _ = f3(pick(false, (0usize, 0usize), (8usize, 4usize)), (true, 6));
    show!("f3"); let _ = f3((match Some((5u8, "yy")) { Some(v6) => (6usize, 6usize), None => (5usize, 4usize) }), (false, 5));
    show!("f4"); let _ = f4(p("yy"), (if true { 5 } else { let mut v8: bool = true; 8 }));
    show!("f4"); let _ = f4(p(""), (if false { 7 } else { 8 }));
    show!("f4"); let _ = f4(once(|| "yy"), ({ for v9 in 0..2u8 { for v10 in 0..3u8 { let _ = Some(5usize);
    let mut v11: u8 = v9; }
    for v12 in 0..2u8 {  } } 6 }));
    show!("f4"); let _ = f4(p("x"), ((6u8) as i32));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

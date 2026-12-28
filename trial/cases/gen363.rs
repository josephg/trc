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
fn f0(a0: u8, a1: i32, a2: &'static str) -> (&'static str, bool) {
    pick((true || true), ("x", false), ("yy", false))
}
fn f1() -> Option<u8> {
    show!(p("yy"));
    show!(once(|| p("yy")));
    if let Some(v3) = ({ let mut v2: usize = (((None::<usize>)?) * 1usize % 20); show!(false); None::<(usize, usize)> }) { for v4 in 0..2u8 { let mut v5: bool = true;
if true { continue }     let mut v6: usize = 4usize; }
    let v7: u8 = 7u8; }
    Some(7u8)
}
fn f2(a0: usize, a1: (u8, i32)) -> i32 {
    2
}
fn f3(a0: bool, a1: &'static str, a2: bool) -> bool {
    for v11 in 0..4u8 { let mut v12: usize = app(|_| app(|_| a1.len(), 0u8), 7u8);
    show!((match Some(true) { Some(v13) => 4, None => 3 })); }
    a0
}
fn f4(a0: u8) -> bool {
    if ((5u8) == a0) { show!(true); }
    false
}
fn f5(a0: (u8, u8), a1: u8) -> Option<bool> {
    show!((match (match app(|_| Some(true), 1u8) { Some(v14) => Some(7u8), None => ({ None::<u8> }) }) { Some(v15) => 1, None => 5 }));
    Some(false)
}
fn main() {
    show!("f0"); let _ = f0((if false { let mut v1: u8 = 4u8; 0u8 } else { let _ = (false, "yy"); 5u8 }), 4, "x");
    show!("f0"); let _ = f0(((4u8 + 5u8) % 60), 2, "");
    show!("f0"); let _ = f0(0u8, ((2u8) as i32), "yy");
    show!("f0"); let _ = f0(({ 8u8 }), ((1u8) as i32), "x");
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if true { show!(""); 0usize } else { let v9 = |v8: u8| { show!(v8); show!(8); 6u8 }; let _ = v9(4u8); let _ = v9(4); 8usize }), (3u8, 5));
    show!("f2"); let _ = f2(((3usize + 6usize) % 60), (7u8, 1));
    show!("f2"); let _ = f2((match Some("x") { Some(v10) => 7usize, None => 5usize }), (4u8, 6));
    show!("f2"); let _ = f2(((1usize + 7usize) % 60), (2u8, 3));
    show!("f3"); let _ = f3(((2usize) < (6usize)), "", false);
    show!("f3"); let _ = f3(({ true }), (if false { let _ = Some(3u8); let _ = (8u8, 6u8); "" } else { "yy" }), false);
    show!("f3"); let _ = f3(true, pick(false, "", "x"), false);
    show!("f3"); let _ = f3(!true, pick(true, "yy", "yy"), false);
    show!("f4"); let _ = f4(2u8);
    show!("f4"); let _ = f4((1 as u8));
    show!("f4"); let _ = f4(risk(1u8));
    show!("f4"); let _ = f4(3u8);
    show!("f5"); let _ = f5((4u8, 1u8), 5u8);
    show!("f5"); let _ = f5((6u8, 3u8), 6u8);
    show!("f5"); let _ = f5((match None::<usize> { Some(v16) => (8u8, 1u8), None => (3u8, 4u8) }), 6u8);
    show!("f5"); let _ = f5((match Some("yy") { Some(v17) => (5u8, 2u8), None => (5u8, 1u8) }), 3u8);
}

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
fn f0() -> (u8, &'static str) {
    show!(risk(({ let v3: Option<bool> = pick(((true && false) || (if false { let mut v1: ((u8, u8), &'static str) = ((risk(1u8), 4u8), ""); true } else { let mut v2: Option<u8> = Some(2u8); false })), Some(false), None::<bool>); let v4: i32 = 6; 7u8 })));
    (5u8, "yy")
}
fn f1() -> (bool, usize) {
    let _ = pick((5 < 8), (p("x"), p(3)), (p(""), ((0u8) as i32)));
    (((1usize) < (2usize)), 8usize)
}
fn f2(a0: u8) -> i32 {
    ((1 + 5) % 60)
}
fn f3(a0: u8, a1: u8) -> &'static str {
    app(|_| p("yy"), 8u8)
}
fn f4() -> Option<u8> {
    (match Some(Some(3u8)) { Some(v9) => Some(7u8), None => Some(6u8) })
}
fn f5(a0: Option<u8>, a1: Option<&'static str>, a2: (&'static str, usize)) -> bool {
    ((once(|| 7)) == 1)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if true { 7u8 } else { let mut v5: (usize, &'static str) = (4usize, ""); 5u8 }));
    show!("f2"); let _ = f2(({ let _ = (0usize, 7); let mut v6: i32 = 0; 6u8 }));
    show!("f2"); let _ = f2(3u8);
    show!("f2"); let _ = f2(((1u8 + 2u8) % 60));
    show!("f3"); let _ = f3((match Some(1u8) { Some(v7) => v7, None => 5u8 }), 4u8);
    show!("f3"); let _ = f3((if true { 2u8 } else { let mut v8: i32 = 4; 5u8 }), 0u8);
    show!("f3"); let _ = f3(risk(5u8), ((8usize) as u8));
    show!("f3"); let _ = f3(p(3u8), ((5u8 + 8u8) % 60));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ show!(true); Some(8u8) }), Some("yy"), ("x", 2usize));
    show!("f5"); let _ = f5((None::<u8>).map(|v10| 3u8), None::<&'static str>, ("yy", 6usize));
    show!("f5"); let _ = f5(Some(1u8), Some(""), ("yy", 4usize));
    show!("f5"); let _ = f5((None::<u8>).map(|v11| 1u8), Some(""), ("", 7usize));
}

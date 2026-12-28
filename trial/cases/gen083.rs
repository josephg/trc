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
fn f0(a0: usize) -> i32 {
    6
}
fn f1() -> (i32, bool) {
    let mut v2: u8 = 6u8;
    (({ let mut v3: u8 = v2; 8 }), false)
}
fn f2(a0: usize, a1: (bool, u8)) -> usize {
    let mut v4: usize = a0;
    let v5: &'static str = p("x");
    let mut v6: usize = (a0 * 5usize % 20);
    let v12: Option<(bool, usize)> = pick(((app(|_| 1u8, 1u8)) == (0u8)), (if ({ let v7: u8 = ({ show!(v5); 3u8 }); true }) { None::<(bool, usize)> } else { for v8 in 0..4u8 { let v10 = |v9: u8| { show!(v9); "x" }; let _ = v10(1u8); let _ = v10(2);
if true { continue }     let mut v11: i32 = 2; } None::<(bool, usize)> }), None::<(bool, usize)>);
    8usize
}
fn f3(a0: bool, a1: &'static str) -> (bool, u8) {
    (match Some(0) { Some(v16) => (true, 8u8), None => (true, 5u8) })
}
fn f4() -> (u8, u8) {
    (7u8, 4u8)
}
fn f5(a0: u8) -> Option<u8> {
    ({ let v18: bool = false; None::<u8> })
}
fn main() {
    show!("f0"); let _ = f0(app(|_| 1usize, 7u8));
    show!("f0"); let _ = f0((match Some(true) { Some(v1) => 7usize, None => 4usize }));
    show!("f0"); let _ = f0(p(0usize));
    show!("f0"); let _ = f0(1usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((3u8) as usize), (match Some((8usize, 1u8)) { Some(v13) => (true, 0u8), None => (false, 5u8) }));
    show!("f2"); let _ = f2((if false { 2usize } else { 6usize }), (true, 7u8));
    show!("f2"); let _ = f2(once(|| 4usize), ({ show!(7); let v15 = |v14: u8| { show!(v14); "" }; let _ = v15(5u8); let _ = v15(7); (false, 4u8) }));
    show!("f2"); let _ = f2(app(|_| 3usize, 2u8), pick(true, (true, 6u8), (true, 8u8)));
    show!("f3"); let _ = f3(!true, p("x"));
    show!("f3"); let _ = f3(({ true }), (match Some((5, 0u8)) { Some(v17) => "x", None => "x" }));
    show!("f3"); let _ = f3((false && true), "");
    show!("f3"); let _ = f3(true, p("yy"));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(0u8);
    show!("f5"); let _ = f5(pick(false, 4u8, 2u8));
    show!("f5"); let _ = f5((match None::<&'static str> { Some(v19) => 1u8, None => 2u8 }));
    show!("f5"); let _ = f5(risk(7u8));
}

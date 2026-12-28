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
fn f0(a0: usize, a1: i32) -> usize {
    let mut v1: u8 = ((2u8) * 7u8 % 20);
    let v3 = |v2: u8| { show!(((once(|| (match Some(5u8) { Some(v4) => false, None => true }))) && (match Some(Some(4usize)) { Some(v5) => true, None => false }))); show!(3usize); 8u8 }; let _ = v3(1u8); let _ = v3(7);
    a0
}
fn f1(a0: Option<i32>) -> u8 {
    ((app(|_| 3u8, 2u8) + 5u8) % 60)
}
fn f2(a0: u8, a1: u8, a2: &'static str) -> (u8, &'static str) {
    show!(a0);
    once(|| (a1, "yy"))
}
fn f3(a0: u8, a1: usize, a2: &'static str) -> u8 {
    let v10: ((bool, usize), Option<bool>) = ((if ((6u8) < a0) { (true, 0usize) } else { (match None::<(bool, u8)> { Some(v8) => (true, 6usize), None => (false, 4usize) }) }), (Some(5u8)).map(|v9| pick(false, true, false)));
    0u8
}
fn f4(a0: i32, a1: &'static str) -> u8 {
    let mut v16: (u8, Option<i32>) = ((((if true { if true { return 4u8; } show!(1usize); 3u8 } else { let v14: i32 = a0; let mut v15: bool = true; 4u8 }) + 3u8) % 60), Some(7));
    8u8
}
fn f5(a0: &'static str) -> (&'static str, i32) {
    ({ let mut v20: Option<&'static str> = Some("yy"); ("x", 4) })
}
fn main() {
    show!("f0"); let _ = f0((if true { 0usize } else { 6usize }), 2);
    show!("f0"); let _ = f0(once(|| 5usize), (7 * 0 % 20));
    show!("f0"); let _ = f0(("yy").len(), ((6usize) as i32));
    show!("f0"); let _ = f0(("").len(), (if true { let _ = Some(0usize); 0 } else { show!(3usize); show!(true); 6 }));
    show!("f1"); let _ = f1((None::<u8>).map(|v6| 6));
    show!("f1"); let _ = f1((match None::<u8> { Some(v7) => Some(5), None => None::<i32> }));
    show!("f1"); let _ = f1(app(|_| None::<i32>, 4u8));
    show!("f1"); let _ = f1(once(|| Some(4)));
    show!("f2"); let _ = f2(risk(3u8), ((2u8 + 2u8) % 60), "yy");
    show!("f2"); let _ = f2(once(|| 1u8), 1u8, "yy");
    show!("f2"); let _ = f2(((1u8) * 7u8 % 20), ({ show!(true); 2u8 }), "x");
    show!("f2"); let _ = f2((0 as u8), pick(true, 0u8, 2u8), "");
    show!("f3"); let _ = f3((match Some(None::<bool>) { Some(v11) => 4u8, None => 6u8 }), 7usize, "yy");
    show!("f3"); let _ = f3((if true { let _ = ("yy", 1u8); 2u8 } else { 5u8 }), 2usize, "x");
    show!("f3"); let _ = f3(({ 6u8 }), (match None::<&'static str> { Some(v12) => 2usize, None => 3usize }), "");
    show!("f3"); let _ = f3(({ let mut v13: (Option<usize>, bool) = (Some(7usize), false); 1u8 }), 8usize, "x");
    show!("f4"); let _ = f4(1, ({ "" }));
    show!("f4"); let _ = f4(4, app(|_| "", 2u8));
    show!("f4"); let _ = f4(((4u8) as i32), (if true { show!(0usize); let v17: (u8, (bool, u8)) = (1u8, (true, 2u8)); "x" } else { let mut v18: usize = 4usize; let mut v19: usize = 6usize; "yy" }));
    show!("f4"); let _ = f4(((8u8) as i32), p("x"));
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5(p("x"));
    show!("f5"); let _ = f5(p("yy"));
}

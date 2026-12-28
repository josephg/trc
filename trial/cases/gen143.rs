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
fn f0(a0: Option<&'static str>) -> (usize, i32) {
    (((3usize + 2usize) % 60), 7)
}
fn f1() -> u8 {
    (match pick(false, None::<u8>, None::<u8>) { Some(v3) => v3, None => 1u8 })
}
fn f2(a0: (u8, &'static str)) -> usize {
    show!(risk((if (2 < 7) { ((7u8 + 8u8) % 60) } else { let mut v6: usize = (match (match once(|| Some((true, 8u8))) { Some(v4) => Some(1usize), None => Some(0usize) }) { Some(v5) => v5, None => 5usize }); 0u8 })));
    3usize
}
fn f3(a0: (usize, u8), a1: &'static str, a2: &'static str) -> (i32, usize) {
    (((3u8) as i32), 2usize)
}
fn f4(a0: u8, a1: bool) -> bool {
    let v9: bool = ((("").len()) == (once(|| 7usize)));
    let mut v10: (u8, i32) = (7u8, ((once(|| 6u8)) as i32));
    let mut v11: &'static str = p("yy");
    !a1
}
fn f5(a0: usize, a1: bool, a2: u8) -> Option<i32> {
    pick(a1, Some(7), Some(0))
}
fn main() {
    show!("f0"); let _ = f0((None::<u8>).map(|v1| "x"));
    show!("f0"); let _ = f0(Some("yy"));
    show!("f0"); let _ = f0((match Some(("yy", true)) { Some(v2) => Some("yy"), None => Some("yy") }));
    show!("f0"); let _ = f0(pick(true, None::<&'static str>, Some("")));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if false { (4u8, "") } else { let mut v7: &'static str = ""; show!(2); (5u8, "x") }));
    show!("f2"); let _ = f2((1u8, "yy"));
    show!("f2"); let _ = f2((2u8, "x"));
    show!("f2"); let _ = f2((match None::<Option<i32>> { Some(v8) => (8u8, ""), None => (2u8, "") }));
    show!("f3"); let _ = f3((1usize, 5u8), "", "");
    show!("f3"); let _ = f3((3usize, 2u8), "yy", "");
    show!("f3"); let _ = f3((3usize, 4u8), "yy", "yy");
    show!("f3"); let _ = f3((7usize, 7u8), "yy", "x");
    show!("f4"); let _ = f4(risk(7u8), ((5usize) < (3usize)));
    show!("f4"); let _ = f4(once(|| 2u8), (true && true));
    show!("f4"); let _ = f4(({ 6u8 }), true);
    show!("f4"); let _ = f4(f1(), pick(true, true, true));
    show!("f5"); let _ = f5(pick(false, 6usize, 5usize), false, 6u8);
    show!("f5"); let _ = f5(({ if false { let v12: usize = 3usize; } for v13 in 0..2u8 { show!(true);
if true { continue }     for v14 in 0..2u8 { let v15: u8 = v13;
    show!(v15); } } 2usize }), true, 4u8);
    show!("f5"); let _ = f5((match Some(2u8) { Some(v16) => 7usize, None => 2usize }), true, 2u8);
    show!("f5"); let _ = f5(("").len(), (if true { false } else { true }), 3u8);
}

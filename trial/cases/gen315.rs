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
    ((((7 + 4) % 60) + 5) % 60)
}
fn f1(a0: Option<i32>) -> u8 {
    (((5usize) * 6usize % 20) as u8)
}
fn f2(a0: usize, a1: Option<usize>, a2: i32) -> &'static str {
    let v3 = |v2: u8| { a0 }; let _ = v3(6u8); let _ = v3(2);
    let mut v11: u8 = ({ let v5 = |v4: u8| { let v10: usize = (match (match (if true { Some(Some(8)) } else { if true { let mut v6: bool = true;
    show!(a2); } let mut v7: u8 = v4; None::<Option<i32>> }) { Some(v8) => None::<(&'static str, bool)>, None => Some(("x", true)) }) { Some(v9) => 3usize, None => a0 }); (false, 8usize) }; let _ = v5(0u8); let _ = v5(5); 3u8 });
    "x"
}
fn f3(a0: usize, a1: usize) -> usize {
    (match (Some(2u8)).map(|v15| 2u8) { Some(v16) => a1, None => 0usize })
}
fn f4(a0: (bool, &'static str), a1: bool) -> i32 {
    pick(a1, 0, 0)
}
fn f5(a0: i32, a1: Option<u8>, a2: (u8, u8)) -> bool {
    let mut v18: &'static str = p("");
    let v29: bool = (if ((true && false) || ((0u8) < (8u8))) { (match Some(3) { Some(v19) => (if false { if let Some(v20) = Some((7u8, false)) { v18 = v18;
    let v22 = |v21: u8| { v21 }; let _ = v22(3u8); let _ = v22(3); } true } else { if let Some(v23) = Some(true) { let v24: bool = v23;
    show!(2u8); } show!(true); true }), None => true }) } else { let mut v25: u8 = 3u8; if let Some(v26) = Some(true) { let mut v27: &'static str = v18;
    let mut v28: i32 = 5; } false });
    v29
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(pick(true, Some(6), Some(5)));
    show!("f1"); let _ = f1(pick(true, None::<i32>, Some(0)));
    show!("f1"); let _ = f1(once(|| Some(5)));
    show!("f1"); let _ = f1((match None::<u8> { Some(v1) => Some(4), None => None::<i32> }));
    show!("f2"); let _ = f2(({ 7usize }), pick(true, None::<usize>, Some(5usize)), 2);
    show!("f2"); let _ = f2(("").len(), (Some(6u8)).map(|v12| 4usize), 4);
    show!("f2"); let _ = f2(p(6usize), once(|| Some(0usize)), 0);
    show!("f2"); let _ = f2(({ show!(false); let v14 = |v13: u8| { let _ = ("yy", "yy"); Some(0usize) }; let _ = v14(3u8); let _ = v14(7); 8usize }), Some(5usize), 6);
    show!("f3"); let _ = f3(6usize, p(6usize));
    show!("f3"); let _ = f3(((2usize) * 2usize % 20), ((6u8) as usize));
    show!("f3"); let _ = f3(((4u8) as usize), (4 as usize));
    show!("f3"); let _ = f3(({ 1usize }), 1usize);
    show!("f4"); let _ = f4((true, "x"), true);
    show!("f4"); let _ = f4((true, "yy"), true);
    show!("f4"); let _ = f4(({ for v17 in 0..4u8 { let _ = (1u8, "yy"); } (true, "") }), false);
    show!("f4"); let _ = f4((true, ""), true);
    show!("f5"); let _ = f5(0, app(|_| Some(0u8), 5u8), (3u8, 7u8));
    show!("f5"); let _ = f5(((0usize) as i32), Some(0u8), (7u8, 4u8));
    show!("f5"); let _ = f5(((2usize) as i32), (Some(2u8)).map(|v30| 0u8), (3u8, 8u8));
    show!("f5"); let _ = f5(((8usize) as i32), once(|| None::<u8>), (6u8, 8u8));
}

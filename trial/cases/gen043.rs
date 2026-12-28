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
fn f0(a0: u8) -> bool {
    ((pick(true, 5usize, 3usize)) < (0usize))
}
fn f1(a0: usize, a1: &'static str, a2: (usize, bool)) -> bool {
    let v7: u8 = (if !(false || true) { (((match None::<usize> { Some(v2) => 2u8, None => 6u8 }) + ({ let v6: (Option<usize>, i32) = ((match (Some(1u8)).map(|v3| (0u8, "yy")) { Some(v4) => Some(a0), None => Some(a0) }), ({ if (7 == (p(6))) { let v5: u8 = pick(!false, 6u8, 3u8); } show!(true); 0 })); 7u8 })) % 60) } else { 0u8 });
    true
}
fn f2(a0: u8, a1: u8) -> u8 {
    a1
}
fn f3() -> bool {
    app(|_| !true, 0u8)
}
fn f4(a0: i32, a1: Option<u8>) -> usize {
    pick(f3(), (if false { 5usize } else { if true { return 7usize; } let mut v15: i32 = a0; 1usize }), 1usize)
}
fn f5(a0: Option<i32>, a1: Option<u8>, a2: i32) -> u8 {
    ((((7u8 + 4u8) % 60) + 8u8) % 60)
}
fn main() {
    show!("f0"); let _ = f0(risk(6u8));
    show!("f0"); let _ = f0((match Some(true) { Some(v1) => 4u8, None => 5u8 }));
    show!("f0"); let _ = f0((7 as u8));
    show!("f0"); let _ = f0(((1u8 + 1u8) % 60));
    show!("f1"); let _ = f1(pick(false, 1usize, 2usize), "", (5usize, false));
    show!("f1"); let _ = f1(pick(false, 8usize, 0usize), "yy", (4usize, true));
    show!("f1"); let _ = f1((match Some(6u8) { Some(v8) => 2usize, None => 3usize }), "", (8usize, true));
    show!("f1"); let _ = f1(((7usize + 3usize) % 60), "", (2usize, true));
    show!("f2"); let _ = f2(pick(true, 8u8, 7u8), 7u8);
    show!("f2"); let _ = f2((if false { 1u8 } else { let v10 = |v9: u8| { let mut v11: u8 = 4u8; let v13 = |v12: u8| { "" }; let _ = v13(1u8); let _ = v13(2); 4u8 }; let _ = v10(1u8); let _ = v10(0); let v14: ((bool, u8), u8) = ((false, 7u8), 6u8); 7u8 }), 1u8);
    show!("f2"); let _ = f2(((4usize) as u8), 3u8);
    show!("f2"); let _ = f2(((5u8 + 8u8) % 60), 0u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((5usize) as i32), app(|_| Some(3u8), 8u8));
    show!("f4"); let _ = f4(((3 + 6) % 60), Some(4u8));
    show!("f4"); let _ = f4((8 * 7 % 20), ({ Some(8u8) }));
    show!("f4"); let _ = f4(app(|_| 4, 8u8), (if true { Some(4u8) } else { let v16: u8 = 0u8; Some(5u8) }));
    show!("f5"); let _ = f5(Some(0), Some(4u8), 8);
    show!("f5"); let _ = f5((match None::<u8> { Some(v17) => None::<i32>, None => Some(7) }), Some(3u8), 2);
    show!("f5"); let _ = f5((Some(7u8)).map(|v18| 8), Some(2u8), 1);
    show!("f5"); let _ = f5((Some(3u8)).map(|v19| 0), Some(0u8), 8);
}

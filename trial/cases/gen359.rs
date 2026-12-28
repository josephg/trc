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
fn f0(a0: u8, a1: usize, a2: Option<&'static str>) -> &'static str {
    let mut v12: Option<(bool, usize)> = (match a2 { Some(v1) => Some(pick(true, (false, 4usize), (false, 8usize))), None => (match (Some(2u8)).map(|v2| a1) { Some(v3) => pick(true, Some((true, 7usize)), None::<(bool, usize)>), None => (if true { let v5 = |v4: u8| { show!(((((7u8) as i32) as u8) * 6u8 % 20)); a1 }; let _ = v5(2u8); let _ = v5(0); let v11: i32 = ((({ if let Some(v7) = (Some(4u8)).map(|v6| pick(true, 8u8, v6)) { let v9 = |v8: u8| { (v7 as usize) }; let _ = v9(1u8); let _ = v9(6); } (match None::<u8> { Some(v10) => 3, None => 2 }) }) + (({ show!(6); show!(0u8); 0usize }) as i32)) % 60); None::<(bool, usize)> } else { show!(pick(false, true, false)); show!(a0); Some((true, 5usize)) }) }) });
    "x"
}
fn f1(a0: bool) -> usize {
    ((app(|_| 8usize, 7u8) + ("x").len()) % 60)
}
fn f2(a0: u8, a1: usize, a2: i32) -> bool {
    ((7 < a2) && false)
}
fn f3(a0: (u8, i32), a1: Option<i32>) -> u8 {
    8u8
}
fn f4(a0: u8, a1: i32) -> (u8, usize) {
    (({ for v16 in 0..4u8 { if true { break }     show!("x"); } 7u8 }), 0usize)
}
fn f5(a0: u8) -> (usize, &'static str) {
    pick(false, (5usize, "x"), (8usize, "x"))
}
fn main() {
    show!("f0"); let _ = f0(pick(true, 4u8, 7u8), 3usize, Some("yy"));
    show!("f0"); let _ = f0((match None::<Option<&'static str>> { Some(v13) => 0u8, None => 4u8 }), 8usize, Some(""));
    show!("f0"); let _ = f0(p(6u8), ("x").len(), None::<&'static str>);
    show!("f0"); let _ = f0((match Some((3, 6u8)) { Some(v14) => 8u8, None => 1u8 }), 3usize, Some(""));
    show!("f1"); let _ = f1(!true);
    show!("f1"); let _ = f1((false || true));
    show!("f1"); let _ = f1(((0u8) < (4u8)));
    show!("f1"); let _ = f1(({ show!(7usize); true }));
    show!("f2"); let _ = f2(app(|_| 5u8, 5u8), ((8usize + 2usize) % 60), 6);
    show!("f2"); let _ = f2((6 as u8), (match None::<u8> { Some(v15) => 5usize, None => 8usize }), 6);
    show!("f2"); let _ = f2((5 as u8), 2usize, 4);
    show!("f2"); let _ = f2(risk(5u8), ((5u8) as usize), 4);
    show!("f3"); let _ = f3((if false { show!(4); (2u8, 7) } else { show!(3u8); (4u8, 4) }), Some(1));
    show!("f3"); let _ = f3(pick(true, (8u8, 4), (0u8, 6)), Some(1));
    show!("f3"); let _ = f3((7u8, 4), Some(6));
    show!("f3"); let _ = f3((6u8, 8), Some(1));
    show!("f4"); let _ = f4(app(|_| 4u8, 6u8), 7);
    show!("f4"); let _ = f4(pick(false, 0u8, 4u8), 5);
    show!("f4"); let _ = f4((5 as u8), (match Some(4u8) { Some(v17) => 7, None => 0 }));
    show!("f4"); let _ = f4(((7u8 + 3u8) % 60), 8);
    show!("f5"); let _ = f5(((8u8 + 7u8) % 60));
    show!("f5"); let _ = f5((match Some((4u8, 5usize)) { Some(v18) => 7u8, None => 5u8 }));
    show!("f5"); let _ = f5(p(8u8));
    show!("f5"); let _ = f5((match None::<(u8, u8)> { Some(v19) => 0u8, None => 3u8 }));
}

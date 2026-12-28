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
fn f0() -> usize {
    ((("yy").len()) * 2usize % 20)
}
fn f1(a0: usize, a1: bool, a2: bool) -> i32 {
    ((7u8) as i32)
}
fn f2() -> &'static str {
    app(|_| ({ show!(4usize); let v3 = |v2: u8| { show!(v2); for v4 in 0..3u8 { let v6 = |v5: u8| { 1usize }; let _ = v6(1u8); let _ = v6(8);
if true { continue }     let _ = (true, 1); } "x" }; let _ = v3(4u8); let _ = v3(1); "" }), 4u8)
}
fn f3(a0: bool, a1: u8) -> u8 {
    let mut v10: (usize, (u8, bool)) = ({ if let Some(v8) = (Some(a1)).map(|v7| ((5usize) == (1usize))) { show!("yy");
    let mut v9: i32 = 1; } (1usize, (5u8, false)) });
    4u8
}
fn f4(a0: bool) -> usize {
    show!(p("yy"));
    let v14 = |v13: u8| { (if a0 { show!(once(|| app(|_| ({ a0 }), 4u8))); Some(5u8) } else { let mut v15: u8 = 5u8; let mut v16: u8 = 2u8; None::<u8> }) }; let _ = v14(0u8); let _ = v14(0);
    2usize
}
fn f5() -> (bool, i32) {
    let _ = (({ show!((if (((4usize) * 3usize % 20) < (pick(false, 6usize, 2usize))) { let mut v17: (u8, u8) = (once(|| (if true { 1u8 } else { 3u8 })), 4u8); 8usize } else { 8usize })); 3u8 }), 7u8);
    (true, 6)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((7 as usize), ((8u8) < (4u8)), false);
    show!("f1"); let _ = f1((match Some(None::<&'static str>) { Some(v1) => 6usize, None => 0usize }), false, true);
    show!("f1"); let _ = f1(f0(), !false, true);
    show!("f1"); let _ = f1(((6usize + 3usize) % 60), true, false);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(((5usize) < (2usize)), 4u8);
    show!("f3"); let _ = f3(pick(false, true, true), 6u8);
    show!("f3"); let _ = f3(pick(true, true, true), 7u8);
    show!("f3"); let _ = f3(!true, (if true { let v11: Option<u8> = None::<u8>; 8u8 } else { let mut v12: (i32, bool) = (5, true); 2u8 }));
    show!("f4"); let _ = f4(((6usize) < (2usize)));
    show!("f4"); let _ = f4(!true);
    show!("f4"); let _ = f4(!true);
    show!("f4"); let _ = f4((false && true));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

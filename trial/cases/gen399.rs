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
fn f0(a0: u8, a1: u8) -> bool {
    for v1 in 0..4u8 { let v3 = |v2: u8| { a1 }; let _ = v3(6u8); let _ = v3(6);
    let mut v4: &'static str = p("yy"); }
    let mut v5: u8 = a0;
    (((7u8 + a0) % 60) < (4u8))
}
fn f1() -> u8 {
    show!(((p(({ 4usize }))) < (0usize)));
    let v9: usize = ((once(|| (if false { for v7 in 0..3u8 { show!("x");
    show!(0usize); } let v8: u8 = 3u8; v8 } else { 2u8 }))) as usize);
    5u8
}
fn f2() -> i32 {
    (if !false { ({ show!(true); 6 }) } else { let v11 = |v10: u8| { show!(0usize); 7usize }; let _ = v11(3u8); let _ = v11(0); 3 })
}
fn f3() -> u8 {
    risk((if true { let v12: u8 = 7u8; v12 } else { 3u8 }))
}
fn f4(a0: (bool, &'static str), a1: u8, a2: u8) -> Option<u8> {
    let v15: u8 = ((a2 + ({ if let Some(v13) = Some(5u8) { let mut v14: &'static str = "";
    v14 = v14; } 6u8 })) % 60);
    None::<u8>
}
fn f5(a0: usize) -> u8 {
    (match once(|| Some(0)) { Some(v16) => 5u8, None => 1u8 })
}
fn main() {
    show!("f0"); let _ = f0(pick(false, 0u8, 7u8), 7u8);
    show!("f0"); let _ = f0((match Some(7u8) { Some(v6) => 4u8, None => 7u8 }), 2u8);
    show!("f0"); let _ = f0(((4u8 + 7u8) % 60), 3u8);
    show!("f0"); let _ = f0(((8u8 + 5u8) % 60), 2u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((false, "yy"), 3u8, 4u8);
    show!("f4"); let _ = f4((false, "x"), 1u8, 3u8);
    show!("f4"); let _ = f4(pick(true, (false, "x"), (true, "x")), 3u8, 3u8);
    show!("f4"); let _ = f4((true, "x"), 7u8, 8u8);
    show!("f5"); let _ = f5(({ 6usize }));
    show!("f5"); let _ = f5(p(1usize));
    show!("f5"); let _ = f5(((7u8) as usize));
    show!("f5"); let _ = f5(((3usize) * 6usize % 20));
}

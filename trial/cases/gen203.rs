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
fn f0(a0: (u8, i32)) -> Option<&'static str> {
    ({ show!("yy"); Some("") })
}
fn f1(a0: bool, a1: bool) -> i32 {
    if a0 { return 0; }
    ((4 + 0) % 60)
}
fn f2(a0: usize, a1: (u8, usize)) -> &'static str {
    show!(2);
    p("")
}
fn f3(a0: u8, a1: Option<bool>, a2: u8) -> u8 {
    show!(4);
    show!(((app(|_| (3 * 8 % 20), 3u8) + once(|| once(|| 0))) % 60));
    show!(p(""));
    pick(false, 0u8, a2)
}
fn f4() -> i32 {
    p(((7u8) as i32))
}
fn f5(a0: Option<usize>, a1: &'static str) -> &'static str {
    let mut v12: u8 = ({ let v11: (u8, usize) = (5u8, 0usize); show!(5usize); 1u8 });
    a1
}
fn main() {
    show!("f0"); let _ = f0((7u8, 3));
    show!("f0"); let _ = f0((if true { show!(true); (2u8, 4) } else { let v2 = |v1: u8| { let _ = Some(6u8); for v3 in 0..2u8 { let v4: (u8, bool) = (5u8, false);
    if true { let v5: ((usize, &'static str), u8) = ((6usize, "x"), 6u8);
    show!(false); } else {  } } "yy" }; let _ = v2(4u8); let _ = v2(6); let v7 = |v6: u8| { v6 }; let _ = v7(0u8); let _ = v7(1); (5u8, 4) }));
    show!("f0"); let _ = f0(once(|| (3u8, 4)));
    show!("f0"); let _ = f0((3u8, 0));
    show!("f1"); let _ = f1(pick(true, false, false), true);
    show!("f1"); let _ = f1(({ for v8 in 0..3u8 { let mut v9: u8 = 6u8;
    show!(true); } false }), false);
    show!("f1"); let _ = f1((if false { show!(false); true } else { show!(4u8); true }), true);
    show!("f1"); let _ = f1(((1u8) < (8u8)), false);
    show!("f2"); let _ = f2(((6usize) * 0usize % 20), (7u8, 8usize));
    show!("f2"); let _ = f2((if true { let mut v10: u8 = 0u8; 5usize } else { 4usize }), (5u8, 6usize));
    show!("f2"); let _ = f2(((5u8) as usize), (1u8, 4usize));
    show!("f2"); let _ = f2(5usize, (7u8, 8usize));
    show!("f3"); let _ = f3(risk(0u8), Some(true), 7u8);
    show!("f3"); let _ = f3(risk(1u8), pick(true, None::<bool>, Some(false)), 2u8);
    show!("f3"); let _ = f3(risk(7u8), None::<bool>, 4u8);
    show!("f3"); let _ = f3(pick(false, 5u8, 0u8), Some(false), 0u8);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(Some(5usize), p("x"));
    show!("f5"); let _ = f5((Some(7u8)).map(|v13| 5usize), "yy");
    show!("f5"); let _ = f5((None::<u8>).map(|v14| 0usize), "");
    show!("f5"); let _ = f5(({ let mut v15: Option<&'static str> = Some("yy"); None::<usize> }), "");
}

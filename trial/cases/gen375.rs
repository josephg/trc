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
    let mut v1: Option<u8> = once(|| Some(risk(5u8)));
    ((6 + 8) % 60)
}
fn f1(a0: (u8, bool), a1: bool, a2: (u8, i32)) -> (u8, i32) {
    a2
}
fn f2(a0: u8) -> &'static str {
    p("yy")
}
fn f3() -> &'static str {
    p("yy")
}
fn f4(a0: (u8, u8), a1: usize) -> i32 {
    let v16 = |v15: u8| { let mut v18: Option<bool> = Some((if ({ false }) { (false && true) } else { let mut v17: bool = ((once(|| 8)) == 5); true })); 1 }; let _ = v16(7u8); let _ = v16(1);
    3
}
fn f5(a0: bool) -> usize {
    if let Some(v19) = Some(pick(true, 5u8, 3u8)) { let mut v25: (i32, u8) = ({ show!(v19); for v20 in 0..4u8 { if a0 { continue }     let v24: &'static str = ({ for v21 in 0..4u8 { let mut v22: Option<u8> = Some(1u8);
    let v23: u8 = v20; } "" }); } (7, 4u8) });
    show!("yy"); }
    2usize
}
fn main() {
    show!("f0"); let _ = f0(((4usize) * 5usize % 20));
    show!("f0"); let _ = f0(once(|| 4usize));
    show!("f0"); let _ = f0(8usize);
    show!("f0"); let _ = f0((if false { let mut v2: usize = 6usize; let mut v3: (i32, (i32, bool)) = (6, (8, false)); v2 } else { 1usize }));
    show!("f1"); let _ = f1(({ show!(true); let mut v4: u8 = 3u8; (1u8, false) }), true, (8u8, 3));
    show!("f1"); let _ = f1((5u8, true), false, (0u8, 2));
    show!("f1"); let _ = f1((5u8, true), true, (8u8, 2));
    show!("f1"); let _ = f1((if false { show!(7usize); let mut v5: i32 = 4; (1u8, false) } else { for v6 in 0..4u8 { show!(v6); } (0u8, true) }), false, (0u8, 8));
    show!("f2"); let _ = f2((if true { for v7 in 0..4u8 { for v8 in 0..4u8 { let mut v9: ((u8, bool), u8) = ((2u8, true), 7u8);
    let v11 = |v10: u8| { for v12 in 0..2u8 { let v13: Option<u8> = Some(3u8);
    if true { show!(true);
    let _ = v13; } } 8 }; let _ = v11(3u8); let _ = v11(8); }
if true { break }     let mut v14: usize = 5usize; } 4u8 } else { show!(3); show!(8u8); 4u8 }));
    show!("f2"); let _ = f2(risk(5u8));
    show!("f2"); let _ = f2(risk(5u8));
    show!("f2"); let _ = f2(risk(7u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((6u8, 4u8), 8usize);
    show!("f4"); let _ = f4((6u8, 8u8), 1usize);
    show!("f4"); let _ = f4((7u8, 5u8), 3usize);
    show!("f4"); let _ = f4((5u8, 0u8), 0usize);
    show!("f5"); let _ = f5((true || true));
    show!("f5"); let _ = f5(((4u8) == (4u8)));
    show!("f5"); let _ = f5((match Some(8usize) { Some(v26) => true, None => true }));
    show!("f5"); let _ = f5((false && false));
}

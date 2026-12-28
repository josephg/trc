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
fn f0(a0: u8, a1: Option<bool>) -> bool {
    once(|| (false || true))
}
fn f1(a0: Option<usize>, a1: Option<u8>, a2: (usize, u8)) -> bool {
    (if (3 < 8) { let mut v1: i32 = 3; for v2 in 0..3u8 { let v3: &'static str = "x";
    show!(v3); } true } else { let _ = None::<i32>; true })
}
fn f2(a0: u8, a1: u8, a2: &'static str) -> u8 {
    if ((if false { if (((4 + 7) % 60) < 1) { let v7: (u8, (bool, usize)) = (8u8, (true, 6usize));
    if true { return 8u8; } } 2usize } else { 7usize }) < (8usize)) { for v8 in 0..2u8 { let v9: (u8, Option<usize>) = (5u8, Some(8usize)); }
    show!(true); } else { if true { let v11 = |v10: u8| { let v12: (Option<usize>, i32) = (None::<usize>, 1); 4 }; let _ = v11(7u8); let _ = v11(7);
    if let Some(v13) = Some(1u8) { let v15 = |v14: u8| { show!(a1); (1usize, false) }; let _ = v15(8u8); let _ = v15(3);
    for v16 in 0..2u8 { let v17: Option<usize> = Some(6usize);
    show!(0); } } } }
    5u8
}
fn f3(a0: u8, a1: &'static str) -> i32 {
    let mut v20: (u8, u8) = (once(|| (match None::<u8> { Some(v19) => 1u8, None => a0 })), a0);
    v20 = v20;
    let _ = (a1, pick(false, 3u8, 6u8));
    8
}
fn f4(a0: u8, a1: u8, a2: (u8, u8)) -> bool {
    if let Some(v27) = (match (if true { let v22: u8 = a0; let mut v23: (u8, i32) = (2u8, 0); Some((4u8, 1u8)) } else { let v24: u8 = 8u8; let mut v25: u8 = 3u8; None::<(u8, u8)> }) { Some(v26) => None::<u8>, None => Some(1u8) }) { if false { show!(false);
    let v29 = |v28: u8| { let _ = (true, true); a1 }; let _ = v29(2u8); let _ = v29(3); } else { let v30: usize = 6usize; }
    if false { if false { return true; }
    let _ = ("yy", false); } else { let mut v31: (bool, (bool, bool)) = (true, (true, false)); } }
    false
}
fn f5(a0: (u8, i32), a1: (u8, u8), a2: u8) -> i32 {
    app(|_| f3(7u8, "yy"), 7u8)
}
fn main() {
    show!("f0"); let _ = f0(((1u8) * 6u8 % 20), ({ show!(6usize); Some(true) }));
    show!("f0"); let _ = f0(((0u8 + 5u8) % 60), Some(true));
    show!("f0"); let _ = f0(risk(5u8), Some(true));
    show!("f0"); let _ = f0(({ 6u8 }), Some(false));
    show!("f1"); let _ = f1((Some(7u8)).map(|v4| 1usize), Some(0u8), (0usize, 4u8));
    show!("f1"); let _ = f1(Some(8usize), pick(true, Some(0u8), Some(2u8)), (0usize, 3u8));
    show!("f1"); let _ = f1(Some(8usize), Some(4u8), (6usize, 4u8));
    show!("f1"); let _ = f1((if true { let mut v5: Option<(i32, u8)> = None::<(i32, u8)>; Some(3usize) } else { for v6 in 0..3u8 { let _ = None::<u8>;
if true { continue } } Some(2usize) }), Some(7u8), (5usize, 8u8));
    show!("f2"); let _ = f2(((2u8 + 8u8) % 60), 0u8, "x");
    show!("f2"); let _ = f2(p(2u8), 2u8, "x");
    show!("f2"); let _ = f2(risk(2u8), (match Some((7u8, false)) { Some(v18) => 8u8, None => 0u8 }), "");
    show!("f2"); let _ = f2(risk(1u8), once(|| 4u8), "x");
    show!("f3"); let _ = f3(f2(7u8, 6u8, ""), "");
    show!("f3"); let _ = f3(((5u8 + 3u8) % 60), "");
    show!("f3"); let _ = f3(once(|| 1u8), "");
    show!("f3"); let _ = f3((match Some(2usize) { Some(v21) => 3u8, None => 7u8 }), "");
    show!("f4"); let _ = f4(f2(8u8, 0u8, "x"), 5u8, (3u8, 1u8));
    show!("f4"); let _ = f4(({ let v32: (Option<u8>, (i32, u8)) = (Some(0u8), (7, 1u8)); 0u8 }), 0u8, (6u8, 8u8));
    show!("f4"); let _ = f4(pick(true, 3u8, 0u8), 4u8, (8u8, 2u8));
    show!("f4"); let _ = f4(p(5u8), (1 as u8), (8u8, 2u8));
    show!("f5"); let _ = f5((7u8, 4), (0u8, 6u8), 1u8);
    show!("f5"); let _ = f5((2u8, 4), (8u8, 6u8), 3u8);
    show!("f5"); let _ = f5((8u8, 3), (1u8, 3u8), 1u8);
    show!("f5"); let _ = f5((1u8, 4), (6u8, 8u8), 1u8);
}

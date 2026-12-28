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
fn f0(a0: u8, a1: u8, a2: &'static str) -> (&'static str, i32) {
    let v10: ((i32, &'static str), Option<i32>) = (if !((1usize) < (6usize)) { (pick(true, (4, ""), (5, "x")), ({ if let Some(v1) = Some((if false { Some(false) } else { Some(false) })) { show!(app(|_| ({ let _ = once(|| ((a0 as i32), a2)); let _ = (3, 4u8); 0usize }), 0u8));
    if let Some(v2) = None::<Option<bool>> { let v4 = |v3: u8| { let _ = (7u8, "x"); if false { show!("yy");
    show!(0); } else { show!(a2); } 3u8 }; let _ = v4(1u8); let _ = v4(2);
    let mut v5: u8 = a1; } } show!(3); Some(7) })) } else { for v6 in 0..4u8 { let _ = (7u8, 7usize);
if true { continue }     if let Some(v7) = Some(1u8) { show!(v7);
    let v9 = |v8: u8| { show!(3usize); show!(a2); true }; let _ = v9(2u8); let _ = v9(6); } } ((5, "x"), Some(5)) });
    ("x", 6)
}
fn f1(a0: Option<u8>, a1: u8) -> u8 {
    a1
}
fn f2() -> (u8, usize) {
    (({ if false { show!(5); } 3u8 }), 6usize)
}
fn f3(a0: u8, a1: (u8, u8), a2: (u8, u8)) -> i32 {
    let _ = pick((false && (pick(true, true, true))), (((5usize) * 3usize % 20), true), (0usize, true));
    2
}
fn f4(a0: usize) -> bool {
    !(once(|| false))
}
fn f5(a0: Option<u8>) -> u8 {
    let v18: &'static str = pick(f4(2usize), p("yy"), app(|_| p("yy"), 3u8));
    let mut v19: &'static str = v18;
    let v20: &'static str = v18;
    if ((p(6u8)) == ({ if (((5u8) * 0u8 % 20) == (2u8)) { show!((((once(|| 1)) == (5 * 4 % 20)) || (pick(!false, ((2usize) == (2usize)), (5 == 5)))));
    v19 = (if true { let v21: ((bool, i32), &'static str) = ((true, 2), "yy"); "" } else { "yy" }); } else { show!(4usize); } 5u8 })) { v19 = "";
    let _ = Some(true); }
    2u8
}
fn main() {
    show!("f0"); let _ = f0(pick(true, 3u8, 5u8), 1u8, "x");
    show!("f0"); let _ = f0(((7u8 + 6u8) % 60), 4u8, "yy");
    show!("f0"); let _ = f0((match None::<Option<bool>> { Some(v11) => 6u8, None => 1u8 }), 1u8, "");
    show!("f0"); let _ = f0(({ let v12: i32 = 4; 8u8 }), 4u8, "x");
    show!("f1"); let _ = f1(once(|| Some(5u8)), 3u8);
    show!("f1"); let _ = f1(Some(3u8), ((4u8 + 3u8) % 60));
    show!("f1"); let _ = f1(Some(3u8), (2 as u8));
    show!("f1"); let _ = f1(Some(6u8), (if false { for v13 in 0..4u8 { show!(true);
if false { break }     let mut v14: i32 = 7; } let v15: u8 = 1u8; v15 } else { let mut v16: u8 = 4u8; v16 }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((5 as u8), (3u8, 3u8), (0u8, 7u8));
    show!("f3"); let _ = f3(pick(true, 0u8, 4u8), (2u8, 3u8), (5u8, 0u8));
    show!("f3"); let _ = f3(((2u8 + 3u8) % 60), (5u8, 1u8), (2u8, 4u8));
    show!("f3"); let _ = f3(((1u8 + 6u8) % 60), (5u8, 6u8), (1u8, 7u8));
    show!("f4"); let _ = f4((match Some(6u8) { Some(v17) => 8usize, None => 6usize }));
    show!("f4"); let _ = f4(7usize);
    show!("f4"); let _ = f4(((0u8) as usize));
    show!("f4"); let _ = f4(((3usize + 3usize) % 60));
    show!("f5"); let _ = f5((match None::<usize> { Some(v22) => Some(7u8), None => None::<u8> }));
    show!("f5"); let _ = f5(Some(5u8));
    show!("f5"); let _ = f5(Some(0u8));
    show!("f5"); let _ = f5((if true { for v23 in 0..4u8 { if false { let v24: ((&'static str, u8), (usize, bool)) = (("yy", 0u8), (0usize, false));
    let mut v25: i32 = 3; }
if false { break }     show!(7u8); } Some(5u8) } else { Some(1u8) }));
}

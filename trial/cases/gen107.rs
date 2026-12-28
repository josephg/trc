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
fn f0(a0: u8) -> u8 {
    a0
}
fn f1(a0: u8) -> u8 {
    for v2 in 0..4u8 { let mut v3: usize = ((7usize + 1usize) % 60);
    show!(2); }
    a0
}
fn f2() -> i32 {
    ({ show!(7); show!(3u8); 2 })
}
fn f3() -> &'static str {
    let mut v5: usize = once(|| p(((5usize) * 6usize % 20)));
    let _ = (!((6usize) == v5), f1((match None::<(u8, i32)> { Some(v6) => 2u8, None => 0u8 })));
    let mut v7: (u8, usize) = (risk(((8u8 + 8u8) % 60)), (p("yy")).len());
    let v8: i32 = f2();
    let mut v9: &'static str = p("yy");
    let mut v10: u8 = (v5 as u8);
    for v11 in 0..3u8 { let mut v12: &'static str = p("x");
if once(|| false) { break }     let mut v18: (u8, usize) = (if ((f1(v11)) < ({ v9 = v9; 3u8 })) { let v14 = |v13: u8| { show!(p("")); v12 }; let _ = v14(2u8); let _ = v14(3); v7 } else { let v15: usize = (v8 as usize); for v16 in 0..3u8 { let mut v17: &'static str = p("");
    show!(v5); } (2u8, 4usize) }); }
    v9
}
fn f4(a0: u8, a1: (&'static str, u8), a2: (u8, i32)) -> u8 {
    a0
}
fn f5(a0: (usize, usize), a1: bool, a2: u8) -> i32 {
    let mut v20: u8 = 8u8;
    let v22 = |v21: u8| { a1 }; let _ = v22(7u8); let _ = v22(8);
    if let Some(v26) = ((None::<u8>).map(|v24| 2u8)).map(|v23| (Some(4u8)).map(|v25| a2)) { if true { let mut v27: &'static str = "x";
    let _ = (2u8, "yy"); } else { if let Some(v28) = None::<bool> { let _ = None::<bool>;
    if let Some(v29) = Some(2u8) { show!(v20);
    let mut v30: &'static str = "x"; } } } }
    2
}
fn main() {
    show!("f0"); let _ = f0((match Some("x") { Some(v1) => 6u8, None => 7u8 }));
    show!("f0"); let _ = f0(((2u8 + 4u8) % 60));
    show!("f0"); let _ = f0(((4u8 + 2u8) % 60));
    show!("f0"); let _ = f0(risk(3u8));
    show!("f1"); let _ = f1(({ 3u8 }));
    show!("f1"); let _ = f1(risk(3u8));
    show!("f1"); let _ = f1(((4usize) as u8));
    show!("f1"); let _ = f1((match Some(0u8) { Some(v4) => 5u8, None => 6u8 }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match Some(8) { Some(v19) => 1u8, None => 6u8 }), ("yy", 0u8), (0u8, 3));
    show!("f4"); let _ = f4(risk(8u8), ("", 3u8), (7u8, 5));
    show!("f4"); let _ = f4(pick(true, 6u8, 6u8), ("yy", 6u8), (7u8, 8));
    show!("f4"); let _ = f4(((1u8 + 7u8) % 60), ("", 3u8), (6u8, 1));
    show!("f5"); let _ = f5((0usize, 1usize), ((7u8) < (8u8)), 2u8);
    show!("f5"); let _ = f5((match None::<Option<u8>> { Some(v31) => (0usize, 1usize), None => (2usize, 8usize) }), true, 1u8);
    show!("f5"); let _ = f5((1usize, 0usize), true, 2u8);
    show!("f5"); let _ = f5((7usize, 4usize), true, 0u8);
}

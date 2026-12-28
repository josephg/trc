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
fn f0(a0: Option<u8>, a1: Option<u8>, a2: bool) -> u8 {
    let v4: Option<u8> = Some((if a2 { if true { return 7u8; } let mut v1: &'static str = "yy"; 3u8 } else { let v3 = |v2: u8| { 6 }; let _ = v3(5u8); let _ = v3(2); 4u8 }));
    3u8
}
fn f1() -> u8 {
    if let Some(v13) = (if true { ({ if let Some(v9) = Some((match None::<&'static str> { Some(v8) => 5u8, None => 5u8 })) { show!(v9);
    for v10 in 0..2u8 { let v11: usize = once(|| ((f0(None::<u8>, None::<u8>, false)) as usize));
    let mut v12: usize = v11; } } Some(None::<usize>) }) } else { pick(false, Some(Some(0usize)), Some(Some(2usize))) }) { let v14: u8 = (7 as u8);
    if let Some(v15) = Some(v13) { let v19: (Option<&'static str>, i32) = (((Some(4u8)).map(|v17| 2u8)).map(|v16| (match Some(7usize) { Some(v18) => "x", None => "x" })), (4 * 5 % 20));
    let mut v20: Option<(u8, u8)> = Some((5u8, 0u8)); } }
    5u8
}
fn f2(a0: u8) -> usize {
    (p("yy")).len()
}
fn f3(a0: bool, a1: bool) -> (usize, u8) {
    let mut v25: bool = a1;
    v25 = (1 == (p(8)));
    ({ (5usize, 2u8) })
}
fn f4(a0: &'static str, a1: usize) -> &'static str {
    if (match Some(false) { Some(v26) => v26, None => true }) { return p(""); }
    let _ = ((((if true { show!(true); 7u8 } else { show!(5); 0u8 }) + 2u8) % 60), 5usize);
    ""
}
fn f5(a0: bool, a1: i32) -> (bool, u8) {
    (!false, risk(8u8))
}
fn main() {
    show!("f0"); let _ = f0(Some(1u8), (None::<u8>).map(|v5| v5), false);
    show!("f0"); let _ = f0(Some(4u8), Some(5u8), false);
    show!("f0"); let _ = f0((match None::<bool> { Some(v6) => None::<u8>, None => Some(0u8) }), Some(3u8), true);
    show!("f0"); let _ = f0((None::<u8>).map(|v7| 2u8), Some(2u8), false);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, 7u8, 8u8));
    show!("f2"); let _ = f2(risk(4u8));
    show!("f2"); let _ = f2(3u8);
    show!("f2"); let _ = f2((if true { let v21: u8 = 0u8; let v23 = |v22: u8| { let mut v24: &'static str = "yy"; let _ = ("x", 0u8); v21 }; let _ = v23(3u8); let _ = v23(2); 2u8 } else { let _ = ("x", 7usize); 1u8 }));
    show!("f3"); let _ = f3(!true, true);
    show!("f3"); let _ = f3(pick(true, true, true), false);
    show!("f3"); let _ = f3(({ show!(false); true }), false);
    show!("f3"); let _ = f3((8 < 7), false);
    show!("f4"); let _ = f4(({ show!(true); "yy" }), 5usize);
    show!("f4"); let _ = f4(p("yy"), (match Some(1) { Some(v27) => 5usize, None => 4usize }));
    show!("f4"); let _ = f4(p("yy"), ((3u8) as usize));
    show!("f4"); let _ = f4(once(|| ""), (match None::<usize> { Some(v28) => v28, None => 4usize }));
    show!("f5"); let _ = f5(app(|_| false, 6u8), ((5 + 2) % 60));
    show!("f5"); let _ = f5((6 == 5), 2);
    show!("f5"); let _ = f5(((1u8) == (3u8)), 2);
    show!("f5"); let _ = f5(((4usize) < (2usize)), 3);
}

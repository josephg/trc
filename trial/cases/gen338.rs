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
fn f0(a0: u8, a1: &'static str, a2: D) -> bool {
    (match Some(true) { Some(v1) => true, None => true })
}
fn f1(a0: u8) -> E {
    pick(true, E::A(D(0)), E::A(D(3)))
}
fn f2(a0: i32, a1: Option<i32>) -> i32 {
    let _ = (match Some((D(4), "yy")) { Some(v6) => (match (match None::<u8> { Some(v7) => E::A(D(6)), None => E::A(D(0)) }) { E::A(v8) => (if true { let mut v15: u8 = (if pick(pick(false, true, true), true, true) { if true { let mut v11: bool = true;
    let v13 = |v12: u8| { D(0) }; let _ = v13(7u8); let _ = v13(3); } else {  } 4u8 } else { let mut v14: Option<usize> = Some(2usize); 3u8 }); Vec::<bool>::new() } else { Vec::<bool>::new() }), E::B(v9, v10) if v10 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), None => Vec::<bool>::new() });
    6
}
fn f3(a0: &'static str) -> u8 {
    (if false { if false { return 6u8; } let mut v20: bool = false; P { a: D(6), b: 6, c: D(16) } } else { let _ = Vec::<P>::new(); if let Some(v21) = Some(D(0)) { if true { if true { let v23 = |v22: u8| { for v24 in 0..3u8 { show!(3usize);
    let v25: u8 = 5u8; } let mut v26: P = P { a: D(8), b: 8, c: D(18) }; D(3) }; let _ = v23(7u8); let _ = v23(7);
    let v27: bool = false; } } else { show!(8u8); } } P { a: D(0), b: 0, c: D(10) } }).b
}
fn f4() -> D {
    mk((match Some(6) { Some(v30) => 3u8, None => 6u8 }))
}
fn f5(a0: usize, a1: bool) -> u8 {
    for v31 in 0..3u8 { let _ = D(once(|| pick(true, 1u8, v31)));
    let mut v32: D = mk(((7u8 + ((2u8 + v31) % 60)) % 60)); }
    7u8
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v2) => 1u8, E::B(v3, v4) if v4 => v3, _ => 3u8 }), "x", D(8));
    show!("f0"); let _ = f0((8 as u8), pick(true, "yy", "yy"), D(5));
    show!("f0"); let _ = f0(((1u8) * 3u8 % 20), p(""), D(0));
    show!("f0"); let _ = f0(once(|| 7u8), p("x"), D(4));
    show!("f1"); let _ = f1(({ let v5: (u8, Vec<u8>) = (3u8, Vec::<u8>::new()); 7u8 }));
    show!("f1"); let _ = f1(((0usize) as u8));
    show!("f1"); let _ = f1(((4u8 + 3u8) % 60));
    show!("f1"); let _ = f1(pick(false, 2u8, 3u8));
    show!("f2"); let _ = f2(5, (Some(0u8)).map(|v16| 2));
    show!("f2"); let _ = f2((match E::C { E::A(v17) => 2, E::B(v18, v19) if v19 => 0, _ => 1 }), Some(1));
    show!("f2"); let _ = f2(p(7), Some(8));
    show!("f2"); let _ = f2(6, Some(8));
    show!("f3"); let _ = f3(p(""));
    show!("f3"); let _ = f3(pick(true, "yy", "yy"));
    show!("f3"); let _ = f3((match None::<u8> { Some(v28) => "x", None => "" }));
    show!("f3"); let _ = f3((match None::<P> { Some(v29) => "yy", None => "yy" }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(0usize, !false);
    show!("f5"); let _ = f5(0usize, true);
    show!("f5"); let _ = f5(("").len(), ({ let mut v33: Vec<E> = Vec::<E>::new(); false }));
    show!("f5"); let _ = f5((3 as usize), (match E::B(7, true) { E::A(v34) => true, E::B(v35, v36) if v36 => true, _ => true }));
}

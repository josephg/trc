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
fn f0(a0: usize) -> &'static str {
    let mut v1: usize = a0;
    p("")
}
fn f1(a0: &'static str) -> usize {
    (if (true || true) { let mut v3: Option<Vec<u8>> = Some(Vec::<u8>::new()); let v5 = |v4: u8| { let _ = (D(1), 1usize); Vec::<bool>::new() }; let _ = v5(7u8); let _ = v5(0); 7usize } else { let mut v6: i32 = 8; 2usize })
}
fn f2(a0: u8) -> u8 {
    a0
}
fn f3(a0: bool) -> (D, &'static str) {
    let v14: u8 = ((f2(p(4u8)) + (if once(|| true) { let mut v12: Option<i32> = None::<i32>; let mut v13: i32 = 7; 6u8 } else { 0u8 })) % 60);
    (D(2), "x")
}
fn f4() -> (P, u8) {
    let _ = app(|_| ({ Vec::<E>::new() }), 1u8);
    (pick(true, P { a: D(8), b: 8, c: D(18) }, P { a: D(7), b: 7, c: D(17) }), 6u8)
}
fn f5(a0: usize, a1: D, a2: E) -> i32 {
    if (match Some(D(3)) { Some(v16) => (match a2 { E::A(v17) => true, E::B(v18, v19) if v19 => v19, _ => false }), None => (false || true) }) { let mut v23: (u8, (D, bool)) = pick((match E::A(D(6)) { E::A(v20) => pick(true, true, false), E::B(v21, v22) if v22 => ((2u8) == (0u8)), _ => pick(true, true, true) }), (app(|_| 6u8, 8u8), (a1, true)), app(|_| ({ (2u8, (D(0), true)) }), 2u8));
    v23 = pick((if true { let mut v24: (usize, D) = (f1(p("yy")), D(0)); true } else { let mut v25: u8 = 0u8; if true { return 0; } true }), (5u8, (D(7), true)), (0u8, (D(7), false))); }
    2
}
fn main() {
    show!("f0"); let _ = f0(8usize);
    show!("f0"); let _ = f0((if false { show!(2); if true { let v2: E = E::C;
    show!(0usize); } 5usize } else { 1usize }));
    show!("f0"); let _ = f0((if true { show!(5u8); 2usize } else { 5usize }));
    show!("f0"); let _ = f0(p(1usize));
    show!("f1"); let _ = f1(pick(true, "yy", "yy"));
    show!("f1"); let _ = f1((match Some(E::A(D(0))) { Some(v7) => "yy", None => "" }));
    show!("f1"); let _ = f1(p("yy"));
    show!("f1"); let _ = f1(p("yy"));
    show!("f2"); let _ = f2((match Some(3) { Some(v8) => 5u8, None => 3u8 }));
    show!("f2"); let _ = f2((P { a: D(6), b: 6, c: D(16) }).b);
    show!("f2"); let _ = f2(2u8);
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v9) => 7u8, E::B(v10, v11) if v11 => v10, _ => 6u8 }));
    show!("f3"); let _ = f3(((0usize) == (0usize)));
    show!("f3"); let _ = f3(false);
    show!("f3"); let _ = f3(({ let mut v15: P = P { a: D(3), b: 3, c: D(13) }; true }));
    show!("f3"); let _ = f3(((6usize) < (2usize)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(((8usize + 5usize) % 60), D(3), E::B(7, true));
    show!("f5"); let _ = f5((match None::<(D, usize)> { Some(v26) => 3usize, None => 2usize }), D(5), E::C);
    show!("f5"); let _ = f5(1usize, app(|_| D(0), 3u8), E::B(4, false));
    show!("f5"); let _ = f5(((8u8) as usize), D(2u8), E::B(1, false));
}

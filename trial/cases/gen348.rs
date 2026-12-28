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
fn f0(a0: D, a1: E) -> u8 {
    p(5u8)
}
fn f1(a0: Vec<i32>, a1: Option<P>, a2: (i32, D)) -> bool {
    ((app(|_| true, 1u8)) || (if true { show!(true); let _ = E::A(D(6)); true } else { let mut v1: Vec<usize> = Vec::<usize>::new(); false }))
}
fn f2() -> u8 {
    let mut v7: &'static str = (match (Some(4u8)).map(|v5| v5) { Some(v6) => pick(true, "", ""), None => "yy" });
    5u8
}
fn f3(a0: (D, u8), a1: Option<i32>, a2: Vec<P>) -> u8 {
    let _ = P { c: mk((match E::B(1, false) { E::A(v8) => 2u8, E::B(v9, v10) if v10 => v9, _ => 4u8 })), b: ({ let mut v12: bool = (((if true { show!(p("x")); 6usize } else { let v11: u8 = p(8u8); 3usize }) * 1usize % 20) < (7usize)); D(0) }).eat(), a: D(4) };
    6u8
}
fn f4(a0: i32) -> D {
    app(|_| (match E::C { E::A(v16) => D(7), E::B(v17, v18) if v18 => D(4), _ => D(7) }), 8u8)
}
fn f5(a0: D, a1: u8, a2: u8) -> (u8, E) {
    if let Some(v19) = pick(({ false }), Some(0), app(|_| Some(5), 5u8)) { let _ = Vec::<i32>::new();
    let mut v20: E = E::C; }
    (2u8, E::A(D(6)))
}
fn main() {
    show!("f0"); let _ = f0(D(5u8), E::B(0u8, false));
    show!("f0"); let _ = f0(mk(7u8), pick(false, E::A(D(6)), E::B(4, false)));
    show!("f0"); let _ = f0(mk(4u8), E::B(1u8, true));
    show!("f0"); let _ = f0(D(4u8), E::A(D(8)));
    show!("f1"); let _ = f1(once(|| Vec::<i32>::new()), (if true { Some(P { a: D(5), b: 5, c: D(15) }) } else { Some(P { a: D(5), b: 5, c: D(15) }) }), (6, D(1)));
    show!("f1"); let _ = f1(({ let mut v2: Vec<i32> = Vec::new(); v2.push(5); v2 }), Some(P { a: D(6), b: 6, c: D(16) }), (2, D(5)));
    show!("f1"); let _ = f1(({ let mut v3: Vec<i32> = Vec::new(); v3.push(1); v3 }), pick(false, None::<P>, Some(P { a: D(6), b: 6, c: D(16) })), (3, D(0)));
    show!("f1"); let _ = f1(({ let mut v4: Vec<i32> = Vec::new(); v4.push(3); v4 }), Some(P { a: D(4), b: 4, c: D(14) }), (1, D(8)));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((D(3), 4u8), None::<i32>, Vec::<P>::new());
    show!("f3"); let _ = f3((D(4), 8u8), Some(3), Vec::<P>::new());
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v13) => (D(1), 2u8), E::B(v14, v15) if v15 => (D(3), 4u8), _ => (D(0), 5u8) }), Some(8), Vec::<P>::new());
    show!("f3"); let _ = f3((D(7), 8u8), Some(5), Vec::<P>::new());
    show!("f4"); let _ = f4(7);
    show!("f4"); let _ = f4(5);
    show!("f4"); let _ = f4(((4u8) as i32));
    show!("f4"); let _ = f4(once(|| 3));
    show!("f5"); let _ = f5(f4(1), risk(0u8), 2u8);
    show!("f5"); let _ = f5(mk(5u8), pick(false, 6u8, 8u8), 0u8);
    show!("f5"); let _ = f5(pick(false, D(0), D(8)), 6u8, 2u8);
    show!("f5"); let _ = f5((match Some(6u8) { Some(v21) => D(3), None => D(6) }), 7u8, 2u8);
}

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
fn f0(a0: i32) -> D {
    (match Some(a0) { Some(v1) => D(8), None => D(7) })
}
fn f1(a0: E, a1: D, a2: D) -> &'static str {
    show!((match a0 { E::A(v2) => (match None::<bool> { Some(v5) => "", None => "yy" }), E::B(v3, v4) if v4 => pick(false, "", "yy"), _ => p("") }));
    "x"
}
fn f2(a0: Vec<bool>, a1: D) -> D {
    a1
}
fn f3() -> &'static str {
    once(|| pick(true, "yy", "yy"))
}
fn f4(a0: i32) -> &'static str {
    if true { return p("x"); }
    let _ = (if (a0 < a0) { let v12 = |v11: u8| { if (if true { false } else { true }) { show!(p(pick((v11 < (2u8)), once(|| 5), a0)));
    show!(((pick(true, p(3usize), (if true { 1usize } else { let _ = app(|_| ({ let mut v13: (Vec<D>, u8) = (Vec::<D>::new(), 5u8); Some(1) }), 0u8); let v14: Vec<Option<u8>> = Vec::<Option<u8>>::new(); 8usize }))) as u8)); } else { show!(4); } let v15: u8 = 2u8; "x" }; let _ = v12(2u8); let _ = v12(4); (0usize, 8u8) } else { (3usize, 5u8) });
    "x"
}
fn f5(a0: D) -> (bool, &'static str) {
    show!((if once(|| !false) { 5u8 } else { if false { show!(7u8); } 7u8 }));
    (true, "yy")
}
fn main() {
    show!("f0"); let _ = f0(({ show!(5); let _ = Vec::<bool>::new(); 0 }));
    show!("f0"); let _ = f0(pick(true, 7, 8));
    show!("f0"); let _ = f0((8 * 3 % 20));
    show!("f0"); let _ = f0(5);
    show!("f1"); let _ = f1(E::A(D(3)), pick(true, D(3), D(1)), D(4));
    show!("f1"); let _ = f1(E::B(6u8, true), D(3), D(2));
    show!("f1"); let _ = f1(pick(false, E::B(7, true), E::A(D(3))), D(7), D(2));
    show!("f1"); let _ = f1(E::B(1, false), (P { a: D(8), b: 8, c: D(18) }).c, D(1));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v6) => Vec::<bool>::new(), E::B(v7, v8) if v8 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), D(1));
    show!("f2"); let _ = f2(({ let mut v9: Vec<bool> = Vec::new(); v9.push(false); v9 }), mk(5u8));
    show!("f2"); let _ = f2(({ let mut v10: Vec<bool> = Vec::new(); v10.push(false); v10 }), mk(1u8));
    show!("f2"); let _ = f2(Vec::<bool>::new(), D(5u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((4 + 3) % 60));
    show!("f4"); let _ = f4(pick(false, 6, 1));
    show!("f4"); let _ = f4(((1 + 1) % 60));
    show!("f4"); let _ = f4(p(3));
    show!("f5"); let _ = f5(mk(2u8));
    show!("f5"); let _ = f5(D(0u8));
    show!("f5"); let _ = f5((P { a: D(7), b: 7, c: D(17) }).c);
    show!("f5"); let _ = f5(({ let v16: u8 = 5u8; show!(4); D(3) }));
}

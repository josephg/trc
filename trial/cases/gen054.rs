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
fn f0(a0: E, a1: D) -> D {
    let v2 = |v1: u8| { Some(((1u8) < v1)) }; let _ = v2(1u8); let _ = v2(7);
    let v3: D = a1;
    if (if true { false } else { let mut v4: E = a0; true }) { return v3; }
    v3
}
fn f1(a0: E, a1: Option<bool>) -> u8 {
    ((3u8 + (if true { 4u8 } else { let v10: E = a0; 2u8 })) % 60)
}
fn f2(a0: D) -> u8 {
    pick((match E::B(1, false) { E::A(v11) => true, E::B(v12, v13) if v13 => v13, _ => false }), 8u8, 4u8)
}
fn f3(a0: P, a1: u8) -> Vec<D> {
    let mut v17: P = a0;
    (if ({ let _ = Vec::<D>::new(); if true { return Vec::<D>::new(); } false }) { Vec::<D>::new() } else { let v18: &'static str = "x"; Vec::<D>::new() })
}
fn f4(a0: (i32, &'static str), a1: (u8, u8)) -> D {
    (match ({ let v19: u8 = 1u8; Some(5u8) }) { Some(v20) => D(5), None => D(5) })
}
fn f5() -> (D, usize) {
    (mk(4u8), 7usize)
}
fn main() {
    show!("f0"); let _ = f0((if false { let mut v5: Option<Vec<D>> = Some(Vec::<D>::new()); E::B(4, false) } else { show!(true); let v6: E = E::C; E::B(1, false) }), D(1));
    show!("f0"); let _ = f0(({ show!(6u8); E::C }), D(5));
    show!("f0"); let _ = f0(E::B(8u8, false), D(6));
    show!("f0"); let _ = f0((if true { let mut v7: u8 = 8u8; E::C } else { let v9 = |v8: u8| { let _ = (false, 6u8); let _ = (3, P { a: D(7), b: 7, c: D(17) }); Some(D(2)) }; let _ = v9(0u8); let _ = v9(4); E::C }), D(5));
    show!("f1"); let _ = f1(pick(true, E::A(D(0)), E::A(D(3))), Some(false));
    show!("f1"); let _ = f1(E::A(D(4)), Some(false));
    show!("f1"); let _ = f1(E::B(6u8, false), Some(false));
    show!("f1"); let _ = f1(app(|_| E::B(7, true), 0u8), Some(true));
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v14) => D(1), E::B(v15, v16) if v16 => D(4), _ => D(3) }));
    show!("f2"); let _ = f2(pick(true, D(2), D(5)));
    show!("f2"); let _ = f2(D(0u8));
    show!("f2"); let _ = f2(mk(5u8));
    show!("f3"); let _ = f3((if true { let _ = None::<&'static str>; P { a: D(8), b: 8, c: D(18) } } else { P { a: D(0), b: 0, c: D(10) } }), 3u8);
    show!("f3"); let _ = f3((if false { P { a: D(3), b: 3, c: D(13) } } else { let _ = D(5); P { a: D(0), b: 0, c: D(10) } }), 3u8);
    show!("f3"); let _ = f3(app(|_| P { a: D(0), b: 0, c: D(10) }, 2u8), (if false { show!(true); 5u8 } else { 8u8 }));
    show!("f3"); let _ = f3(P { c: D(5), b: 7u8, a: D(7) }, 7u8);
    show!("f4"); let _ = f4((4, ""), (6u8, 3u8));
    show!("f4"); let _ = f4((1, ""), (3u8, 8u8));
    show!("f4"); let _ = f4((5, ""), (3u8, 4u8));
    show!("f4"); let _ = f4((2, ""), (1u8, 1u8));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

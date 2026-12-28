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
fn f0() -> D {
    pick((false && false), D(5), D(5))
}
fn f1(a0: &'static str) -> bool {
    ((app(|_| 1usize, 8u8)) == (1usize))
}
fn f2(a0: E, a1: &'static str) -> usize {
    let v2: Vec<u8> = ({ let mut v1: Vec<u8> = Vec::new(); v1.push(5u8); v1 });
    show!((if ((once(|| true)) || ((4usize) < (2usize))) { let v10: Option<P> = (if once(|| (if true { true } else { let _ = (Some(((1u8 + 3u8) % 60))).map(|v3| v3); true })) { let v5 = |v4: u8| { (match E::A(D(1)) { E::A(v6) => ({ for v9 in 0..3u8 { let _ = once(|| ({ P { a: D(7), b: 7, c: D(17) } })); } ("", D(2)) }), E::B(v7, v8) if v8 => ("", D(6)), _ => (if true { show!(v4); if true { let _ = Some(D(5));
    show!("x"); } ("x", D(8)) } else { show!(v4); ("x", D(5)) }) }) }; let _ = v5(1u8); let _ = v5(6); None::<P> } else { let _ = ("", E::A(D(6))); Some(P { a: D(2), b: 2, c: D(12) }) }); 1u8 } else { let v12 = |v11: u8| { Vec::<usize>::new() }; let _ = v12(4u8); let _ = v12(1); 1u8 }));
    0usize
}
fn f3() -> (D, bool) {
    let v16: D = app(|_| f0(), 3u8);
    let mut v19: i32 = (if true { let v17: (i32, i32) = ({ once(|| ({ (8, 7) })) }); 8 } else { let mut v18: D = D(0); 5 });
    (D(0), true)
}
fn f4() -> Vec<D> {
    ({ let mut v20: Vec<D> = Vec::new(); v20.push(({ D(0) })); v20 })
}
fn f5(a0: u8, a1: u8) -> Vec<P> {
    (match (Some(7u8)).map(|v21| "x") { Some(v22) => Vec::<P>::new(), None => Vec::<P>::new() })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(once(|| "x"));
    show!("f1"); let _ = f1("yy");
    show!("f1"); let _ = f1("");
    show!("f1"); let _ = f1("");
    show!("f2"); let _ = f2(E::A(D(5)), app(|_| "yy", 3u8));
    show!("f2"); let _ = f2(E::B(4, false), "x");
    show!("f2"); let _ = f2((if true { E::A(D(6)) } else { if false { let _ = D(4);
    show!("x"); } E::B(4, false) }), "yy");
    show!("f2"); let _ = f2((match E::C { E::A(v13) => E::C, E::B(v14, v15) if v15 => E::C, _ => E::A(D(6)) }), "");
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v23) => 8u8, E::B(v24, v25) if v25 => v24, _ => 4u8 }), 2u8);
    show!("f5"); let _ = f5(((0u8) * 5u8 % 20), 1u8);
    show!("f5"); let _ = f5(((6u8) * 3u8 % 20), ((7u8) * 0u8 % 20));
    show!("f5"); let _ = f5((if false { show!(8); let _ = D(3); 6u8 } else { show!(false); 2u8 }), 2u8);
}

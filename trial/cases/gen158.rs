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
fn f0(a0: usize, a1: Option<u8>) -> &'static str {
    pick((a0 < (7usize)), "yy", "")
}
fn f1() -> (i32, u8) {
    (((1 + 0) % 60), 6u8)
}
fn f2() -> Vec<&'static str> {
    ({ let mut v6: Vec<&'static str> = Vec::new(); v6.push(p("")); v6 })
}
fn f3(a0: (P, u8), a1: P, a2: Vec<D>) -> Option<&'static str> {
    Some(p("x"))
}
fn f4(a0: &'static str, a1: E, a2: (i32, i32)) -> (u8, bool) {
    (if (false || false) { if let Some(v16) = Some(E::B(1, false)) { let _ = (P { a: D(4), b: 4, c: D(14) }, P { a: D(6), b: 6, c: D(16) });
    let _ = Some(D(2)); } (3u8, false) } else { show!(0u8); (8u8, false) })
}
fn f5(a0: &'static str, a1: Option<D>, a2: (D, E)) -> i32 {
    pick((true || true), 0, 8)
}
fn main() {
    show!("f0"); let _ = f0(((2usize) * 5usize % 20), (Some(8u8)).map(|v1| 8u8));
    show!("f0"); let _ = f0((if false { let v2: usize = 0usize; v2 } else { let v3: Option<D> = None::<D>; let mut v4: (Vec<&'static str>, u8) = (Vec::<&'static str>::new(), 2u8); 5usize }), None::<u8>);
    show!("f0"); let _ = f0(((1usize + 7usize) % 60), Some(8u8));
    show!("f0"); let _ = f0(1usize, ({ let v5: bool = false; Some(7u8) }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ show!(6usize); if true { show!(7usize);
    let v8 = |v7: u8| { let mut v9: P = P { a: D(1), b: 1, c: D(11) }; let _ = E::C; P { a: D(2), b: 2, c: D(12) } }; let _ = v8(7u8); let _ = v8(2); } (P { a: D(2), b: 2, c: D(12) }, 4u8) }), P { a: D(3), b: 3, c: D(13) }, Vec::<D>::new());
    show!("f3"); let _ = f3(({ let _ = Vec::<usize>::new(); let v11 = |v10: u8| { 6u8 }; let _ = v11(2u8); let _ = v11(2); (P { a: D(7), b: 7, c: D(17) }, 6u8) }), P { a: D(3), b: 3, c: D(13) }, Vec::<D>::new());
    show!("f3"); let _ = f3((match E::C { E::A(v12) => (P { a: D(4), b: 4, c: D(14) }, 8u8), E::B(v13, v14) if v14 => (P { a: D(6), b: 6, c: D(16) }, 8u8), _ => (P { a: D(6), b: 6, c: D(16) }, 2u8) }), P { a: D(2), b: 2, c: D(12) }, Vec::<D>::new());
    show!("f3"); let _ = f3((match Some(E::B(4, false)) { Some(v15) => (P { a: D(2), b: 2, c: D(12) }, 7u8), None => (P { a: D(1), b: 1, c: D(11) }, 3u8) }), P { a: D(4), b: 4, c: D(14) }, Vec::<D>::new());
    show!("f4"); let _ = f4((if false { "x" } else { let mut v17: ((u8, P), Option<bool>) = ((3u8, P { a: D(5), b: 5, c: D(15) }), None::<bool>); "yy" }), E::B(7, true), (3, 2));
    show!("f4"); let _ = f4((match None::<i32> { Some(v18) => "x", None => "yy" }), E::A(D(3)), (3, 0));
    show!("f4"); let _ = f4(pick(true, "yy", "yy"), E::B(1, false), (3, 2));
    show!("f4"); let _ = f4(({ if false { show!(0usize);
    let mut v19: u8 = 6u8; } "x" }), E::B(4, false), (5, 4));
    show!("f5"); let _ = f5(f0(8usize, None::<u8>), Some(D(0)), (D(4), E::C));
    show!("f5"); let _ = f5((if false { "yy" } else { let _ = Vec::<&'static str>::new(); let mut v20: Vec<P> = Vec::<P>::new(); "yy" }), Some(D(5)), (D(5), E::A(D(6))));
    show!("f5"); let _ = f5((if true { for v21 in 0..4u8 { let v22: P = P { a: D(6), b: 6, c: D(16) };
if true { break }     show!("x"); } "yy" } else { show!(1u8); show!("x"); "x" }), Some(D(3)), (D(6), E::C));
    show!("f5"); let _ = f5(once(|| ""), Some(D(1)), (D(6), E::C));
}

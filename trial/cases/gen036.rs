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
fn f0(a0: i32, a1: usize, a2: D) -> usize {
    a1
}
fn f1(a0: P, a1: Option<i32>, a2: u8) -> Vec<D> {
    (if pick(false, true, true) { Vec::<D>::new() } else { Vec::<D>::new() })
}
fn f2(a0: u8, a1: (u8, &'static str), a2: (&'static str, D)) -> u8 {
    (((4usize + 3usize) % 60) as u8)
}
fn f3(a0: bool, a1: Vec<bool>, a2: u8) -> Vec<D> {
    (if !a0 { Vec::<D>::new() } else { Vec::<D>::new() })
}
fn f4(a0: &'static str) -> E {
    E::A(mk(1u8))
}
fn f5() -> &'static str {
    if ((2u8) < (8u8)) { let v27: Vec<D> = ({ let mut v20: Vec<D> = Vec::new(); v20.push((match (match E::C { E::A(v21) => E::A(D(3)), E::B(v22, v23) if v23 => E::A(D(0)), _ => E::A(D(6)) }) { E::A(v24) => D(5), E::B(v25, v26) if v26 => D(1), _ => D(8) })); v20 });
    if let Some(v28) = None::<(D, D)> { if false { return "yy"; }
    if let Some(v29) = None::<&'static str> {  } } } else { if false { return "x"; } }
    "yy"
}
fn main() {
    show!("f0"); let _ = f0(((7u8) as i32), (match E::B(7, true) { E::A(v1) => 2usize, E::B(v2, v3) if v3 => 1usize, _ => 4usize }), D(7));
    show!("f0"); let _ = f0((match E::C { E::A(v4) => 2, E::B(v5, v6) if v6 => 3, _ => 4 }), 2usize, D(6));
    show!("f0"); let _ = f0(((2usize) as i32), ((7usize + 7usize) % 60), D(2));
    show!("f0"); let _ = f0((match E::B(4, false) { E::A(v7) => 6, E::B(v8, v9) if v9 => 7, _ => 3 }), 2usize, D(2));
    show!("f1"); let _ = f1(({ if false { for v10 in 0..3u8 { let _ = Some(D(5));
    let _ = Some(D(7)); } } P { a: D(0), b: 0, c: D(10) } }), Some(6), 2u8);
    show!("f1"); let _ = f1(({ show!(4usize); show!(5); P { a: D(8), b: 8, c: D(18) } }), Some(4), 4u8);
    show!("f1"); let _ = f1(({ let mut v11: usize = 2usize; P { a: D(7), b: 7, c: D(17) } }), Some(0), 1u8);
    show!("f1"); let _ = f1((match E::B(4, false) { E::A(v12) => P { a: D(1), b: 1, c: D(11) }, E::B(v13, v14) if v14 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(3), b: 3, c: D(13) } }), Some(0), 5u8);
    show!("f2"); let _ = f2(((7u8) * 3u8 % 20), (0u8, "x"), ("", D(1)));
    show!("f2"); let _ = f2((match Some("x") { Some(v15) => 3u8, None => 2u8 }), (6u8, "x"), ("x", D(8)));
    show!("f2"); let _ = f2(((1u8 + 2u8) % 60), (5u8, ""), ("", D(4)));
    show!("f2"); let _ = f2((0 as u8), (5u8, "x"), ("x", D(5)));
    show!("f3"); let _ = f3((1 < 6), Vec::<bool>::new(), 4u8);
    show!("f3"); let _ = f3(true, pick(false, Vec::<bool>::new(), Vec::<bool>::new()), 2u8);
    show!("f3"); let _ = f3(((7usize) < (6usize)), Vec::<bool>::new(), 7u8);
    show!("f3"); let _ = f3(true, (match E::A(D(6)) { E::A(v16) => Vec::<bool>::new(), E::B(v17, v18) if v18 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), 5u8);
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4((if true { let _ = (0usize, P { a: D(4), b: 4, c: D(14) }); "yy" } else { let mut v19: bool = true; "" }));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4(p(""));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

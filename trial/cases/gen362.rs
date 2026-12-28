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
fn f0(a0: (&'static str, &'static str), a1: Vec<bool>) -> u8 {
    (if !false { 1u8 } else { let v2 = |v1: u8| { let mut v3: u8 = v1; let _ = None::<&'static str>; Vec::<D>::new() }; let _ = v2(4u8); let _ = v2(5); 7u8 })
}
fn f1(a0: (u8, bool), a1: D, a2: (E, i32)) -> E {
    for v7 in 0..4u8 { let mut v8: P = P { c: mk(v7), b: v7, a: mk(8u8) };
    for v9 in 0..4u8 { let v11: usize = (if (((1u8) < (8u8)) && true) { let mut v10: u8 = 7u8; show!("x"); 2usize } else { v8 = P { a: D(0), b: 0, c: D(10) }; let _ = D(0); 0usize });
    if let Some(v12) = Some(D(1)) { v8 = P { a: D(3), b: 3, c: D(13) };
    v8 = P { a: D(6), b: 6, c: D(16) }; } } }
    E::C
}
fn f2() -> (u8, i32) {
    (f0(("x", "yy"), Vec::<bool>::new()), 3)
}
fn f3() -> bool {
    ((match Some((6usize, P { a: D(0), b: 0, c: D(10) })) { Some(v19) => 2u8, None => 5u8 }) == (0u8))
}
fn f4() -> Option<usize> {
    (if (match E::B(1, false) { E::A(v20) => false, E::B(v21, v22) if v22 => v22, _ => false }) { let _ = E::C; Some(8usize) } else { let mut v23: usize = 2usize; None::<usize> })
}
fn f5(a0: u8, a1: Option<u8>, a2: P) -> usize {
    if let Some(v28) = (if true { let v24: D = D(a0); if ((1 as u8) < (if false { let _ = a2; 7u8 } else { 4u8 })) { if true { show!(true);
    let v25: u8 = 2u8; } else { for v26 in 0..3u8 { let _ = P { a: D(6), b: 6, c: D(16) };
    let mut v27: bool = true; } }
    let _ = D(2); } Some("x") } else { Some("x") }) { if false { return 8usize; } }
    0usize
}
fn main() {
    show!("f0"); let _ = f0(once(|| ("", "x")), (match E::B(7, true) { E::A(v4) => Vec::<bool>::new(), E::B(v5, v6) if v6 => Vec::<bool>::new(), _ => Vec::<bool>::new() }));
    show!("f0"); let _ = f0(("yy", ""), Vec::<bool>::new());
    show!("f0"); let _ = f0(("x", "x"), Vec::<bool>::new());
    show!("f0"); let _ = f0(("yy", "x"), Vec::<bool>::new());
    show!("f1"); let _ = f1(({ let v13: (D, P) = (D(8), P { a: D(0), b: 0, c: D(10) }); (7u8, false) }), D(2), (E::B(7, true), 2));
    show!("f1"); let _ = f1((2u8, true), ({ let v15 = |v14: u8| { let _ = Some(D(1)); show!(5u8); D(8) }; let _ = v15(7u8); let _ = v15(0); D(2) }), (E::C, 8));
    show!("f1"); let _ = f1(({ for v16 in 0..2u8 { let v17: u8 = v16;
    let _ = E::A(D(3)); } (6u8, true) }), D(7), (E::C, 0));
    show!("f1"); let _ = f1((match Some(D(0)) { Some(v18) => (2u8, false), None => (1u8, true) }), D(8), (E::A(D(0)), 3));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((5 as u8), ({ Some(3u8) }), P { a: D(3), b: 3, c: D(13) });
    show!("f5"); let _ = f5(risk(3u8), Some(0u8), P { a: D(5), b: 5, c: D(15) });
    show!("f5"); let _ = f5(((4usize) as u8), (if false { show!(""); Some(4u8) } else { Some(0u8) }), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5(((1u8 + 8u8) % 60), Some(0u8), P { a: D(4), b: 4, c: D(14) });
}

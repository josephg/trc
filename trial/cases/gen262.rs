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
fn f0(a0: i32, a1: i32) -> D {
    if let Some(v1) = pick((4 < 6), Some(D(8)), Some(D(6))) { if let Some(v2) = Some(P { a: D(8), b: 8, c: D(18) }) { let v3: Option<u8> = Some(0u8);
    let mut v4: E = E::C; } }
    D(2)
}
fn f1(a0: bool) -> &'static str {
    let _ = ({ let mut v9: Vec<u8> = Vec::new(); v9.push((match E::C { E::A(v10) => 1u8, E::B(v11, v12) if v12 => 8u8, _ => 8u8 })); v9 });
    "x"
}
fn f2() -> i32 {
    (3 * 0 % 20)
}
fn f3() -> D {
    let _ = ((((if true { 3 } else { 8 }) + 7) % 60), 3);
    D(2)
}
fn f4(a0: (i32, &'static str), a1: i32, a2: P) -> D {
    let mut v14: (usize, usize) = ((if true { 4usize } else { let mut v13: Vec<usize> = Vec::<usize>::new(); 0usize }), 4usize);
    D(4)
}
fn f5(a0: i32, a1: usize) -> (E, usize) {
    let mut v20: E = (match Some((match None::<i32> { Some(v18) => E::C, None => E::A(D(6)) })) { Some(v19) => v19, None => E::A(D(2u8)) });
    let _ = (match None::<E> { Some(v21) => (P { c: D(7), b: 0u8, a: D(8) }).c, None => pick(((6u8) < (6u8)), ({ show!(pick((if once(|| false) { ((3usize) == a1) } else { v20 = v20; (if false { let _ = ({ let v26: Vec<P> = (if (if !false { show!((((p(8u8)) as i32) < (pick(once(|| false), once(|| a0), a0)))); false } else { let mut v22: i32 = 4; (match E::C { E::A(v23) => false, E::B(v24, v25) if v25 => v25, _ => false }) }) { let _ = D(4); Vec::<P>::new() } else { Vec::<P>::new() }); D(1) }); true } else { if let Some(v27) = Some(7u8) {  } for v28 in 0..4u8 { show!(false);
    show!(0); } true }) }), true, true)); D(7) }), D(5)) });
    (E::C, 4usize)
}
fn main() {
    show!("f0"); let _ = f0((1 * 1 % 20), ((8u8) as i32));
    show!("f0"); let _ = f0((if false { let v5: i32 = 3; 3 } else { 5 }), 8);
    show!("f0"); let _ = f0(({ for v6 in 0..2u8 { show!("x");
    if true { for v7 in 0..4u8 { let _ = Vec::<D>::new();
if true { break } }
    let v8: D = D(8); } else { let _ = P { a: D(0), b: 0, c: D(10) }; } } if true { let _ = D(2);
    show!(""); } else { let _ = D(7); } 8 }), 6);
    show!("f0"); let _ = f0(((1 + 8) % 60), 8);
    show!("f1"); let _ = f1((0 == 4));
    show!("f1"); let _ = f1(({ true }));
    show!("f1"); let _ = f1((true && true));
    show!("f1"); let _ = f1(once(|| true));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((0, "yy"), 6, P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4((1, ""), 7, P { a: D(6), b: 6, c: D(16) });
    show!("f4"); let _ = f4((4, "yy"), (match E::B(1, false) { E::A(v15) => 7, E::B(v16, v17) if v17 => 3, _ => 6 }), P { a: D(4), b: 4, c: D(14) });
    show!("f4"); let _ = f4((3, "yy"), 1, P { a: D(5), b: 5, c: D(15) });
    show!("f5"); let _ = f5(pick(false, 7, 1), 2usize);
    show!("f5"); let _ = f5(f2(), app(|_| 0usize, 3u8));
    show!("f5"); let _ = f5(((5 + 2) % 60), 0usize);
    show!("f5"); let _ = f5((if false { for v29 in 0..3u8 { show!(v29);
    let v30: Option<(u8, bool)> = Some((4u8, true)); } 8 } else { let _ = Vec::<D>::new(); let v31: i32 = 5; v31 }), 2usize);
}

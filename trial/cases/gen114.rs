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
fn f0() -> usize {
    for v1 in 0..4u8 { let v2: bool = ((v1 < (5 as u8)) && false);
    let _ = Some("yy"); }
    7usize
}
fn f1(a0: usize, a1: u8) -> u8 {
    a1
}
fn f2(a0: bool) -> bool {
    (match (match Some(Some(6)) { Some(v6) => E::C, None => E::B(1, false) }) { E::A(v7) => true, E::B(v8, v9) if v9 => true, _ => a0 })
}
fn f3() -> u8 {
    for v13 in 0..4u8 { let mut v14: D = mk(v13);
    let mut v24: Vec<(E, D)> = ({ let v15: u8 = (v13 * 8u8 % 20); let v23: usize = (((if false { let _ = v14; show!(p((if pick(false, true, true) { if (match Some(E::C) { Some(v16) => once(|| false), None => f2(true) }) { let v17: E = E::A(D(8u8));
    let mut v18: (i32, D) = (0, D(4)); } let mut v20: D = (match Some(D(6)) { Some(v19) => v19, None => mk(8u8) }); v15 } else { (if true { let v22: bool = (match Some(Vec::<usize>::new()) { Some(v21) => false, None => false }); 8u8 } else { let _ = D(7); 2u8 }) }))); 3usize } else { let _ = Vec::<D>::new(); 8usize }) * 5usize % 20) * 6usize % 20); Vec::<(E, D)>::new() }); }
    2u8
}
fn f4(a0: bool, a1: usize) -> E {
    once(|| (if true { E::B(4, false) } else { E::B(4, false) }))
}
fn f5(a0: D, a1: E) -> D {
    let mut v29: E = E::B(5u8, pick((match Some(D(2)) { Some(v28) => true, None => true }), f2(false), (false && true)));
    a0
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(f0(), app(|_| 0u8, 8u8));
    show!("f1"); let _ = f1(((8usize) * 6usize % 20), 8u8);
    show!("f1"); let _ = f1((match E::C { E::A(v3) => 7usize, E::B(v4, v5) if v5 => 7usize, _ => 8usize }), 7u8);
    show!("f1"); let _ = f1(((4usize + 7usize) % 60), 1u8);
    show!("f2"); let _ = f2((5 == 2));
    show!("f2"); let _ = f2(({ false }));
    show!("f2"); let _ = f2((true && true));
    show!("f2"); let _ = f2((match E::B(1, false) { E::A(v10) => true, E::B(v11, v12) if v12 => true, _ => false }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(once(|| true), pick(false, 1usize, 8usize));
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v25) => true, E::B(v26, v27) if v27 => false, _ => true }), 5usize);
    show!("f4"); let _ = f4((false || true), 8usize);
    show!("f4"); let _ = f4(!true, ((1usize + 3usize) % 60));
    show!("f5"); let _ = f5((if true { let _ = D(6); let mut v30: i32 = 6; D(4) } else { let v32 = |v31: u8| { P { a: D(6), b: 6, c: D(16) } }; let _ = v32(0u8); let _ = v32(4); D(6) }), E::C);
    show!("f5"); let _ = f5(pick(false, D(3), D(5)), E::C);
    show!("f5"); let _ = f5(D(1u8), (if true { let _ = D(2); E::A(D(6)) } else { show!(true); let _ = P { a: D(3), b: 3, c: D(13) }; E::C }));
    show!("f5"); let _ = f5((if true { for v33 in 0..3u8 { let mut v34: (Option<u8>, D) = (Some(8u8), D(7));
if true { continue }     let v35: Vec<bool> = Vec::<bool>::new(); } let mut v36: D = D(8); D(3) } else { D(7) }), E::C);
}

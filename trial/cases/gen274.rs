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
fn f0() -> Vec<usize> {
    let v4: E = E::B((P { c: D(8), b: 6u8, a: D(8) }).b, (((8usize + 6usize) % 60) == (match E::A(D(6)) { E::A(v1) => 1usize, E::B(v2, v3) if v3 => 0usize, _ => 5usize })));
    let _ = ((if ((0usize) == (0usize)) { 8usize } else { if ((match E::B(1, false) { E::A(v5) => 0u8, E::B(v6, v7) if v7 => v6, _ => 3u8 }) == (p(4u8))) { let v12: u8 = (((match pick(false, Some(3u8), None::<u8>) { Some(v8) => ({ if (match E::C { E::A(v9) => true, E::B(v10, v11) if v11 => true, _ => true }) { return Vec::<usize>::new(); } 8u8 }), None => 3u8 }) + 2u8) % 60);
    let mut v13: &'static str = "yy"; } let _ = Vec::<u8>::new(); 3usize }), "");
    Vec::<usize>::new()
}
fn f1(a0: E, a1: i32) -> i32 {
    if !true { return a1; }
    6
}
fn f2(a0: u8, a1: E) -> D {
    (if (if false { if true { return D(0); } false } else { true }) { let v15 = |v14: u8| { show!(true); D(5) }; let _ = v15(3u8); let _ = v15(2); let mut v16: i32 = 7; D(3) } else { if false { let _ = a1;
    let v17: Option<D> = Some(D(5)); } let mut v18: Vec<&'static str> = Vec::<&'static str>::new(); D(8) })
}
fn f3(a0: bool) -> Vec<usize> {
    ({ let mut v23: Vec<usize> = Vec::new(); v23.push(4usize); v23 })
}
fn f4(a0: bool, a1: Vec<D>, a2: Option<&'static str>) -> i32 {
    if a0 { return ((7 + 8) % 60); }
    let _ = f2(({ for v25 in 0..2u8 { show!(v25);
if ({ let mut v26: u8 = risk((v25 * 2u8 % 20)); true }) { continue }     for v27 in 0..2u8 { let v28: u8 = v27;
    show!(v28); } } 6u8 }), E::C);
    2
}
fn f5(a0: usize) -> Vec<bool> {
    ({ let mut v30: Vec<bool> = Vec::new(); v30.push(true); v30 })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(E::A(D(5)), 1);
    show!("f1"); let _ = f1(pick(true, E::C, E::C), 4);
    show!("f1"); let _ = f1(E::A(D(3)), ((7u8) as i32));
    show!("f1"); let _ = f1(E::A(D(0)), ((6usize) as i32));
    show!("f2"); let _ = f2(pick(true, 6u8, 8u8), E::A(D(3)));
    show!("f2"); let _ = f2(risk(4u8), pick(false, E::C, E::A(D(6))));
    show!("f2"); let _ = f2(size(D(0)), (if true { let mut v19: (u8, E) = (1u8, E::A(D(3))); let _ = P { a: D(8), b: 8, c: D(18) }; E::B(4, false) } else { for v20 in 0..3u8 { show!(5u8);
    let v21: (bool, E) = (false, E::B(7, true)); } E::B(1, false) }));
    show!("f2"); let _ = f2(8u8, (match None::<Vec<E>> { Some(v22) => E::B(1, false), None => E::B(1, false) }));
    show!("f3"); let _ = f3(({ false }));
    show!("f3"); let _ = f3(pick(false, false, true));
    show!("f3"); let _ = f3((match Some(Vec::<u8>::new()) { Some(v24) => true, None => false }));
    show!("f3"); let _ = f3((8 == 0));
    show!("f4"); let _ = f4((match None::<usize> { Some(v29) => false, None => false }), Vec::<D>::new(), Some(""));
    show!("f4"); let _ = f4(pick(false, true, true), Vec::<D>::new(), Some("yy"));
    show!("f4"); let _ = f4(true, once(|| Vec::<D>::new()), Some("yy"));
    show!("f4"); let _ = f4(!true, pick(true, Vec::<D>::new(), Vec::<D>::new()), None::<&'static str>);
    show!("f5"); let _ = f5((8 as usize));
    show!("f5"); let _ = f5((0 as usize));
    show!("f5"); let _ = f5(((4u8) as usize));
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v31) => 8usize, E::B(v32, v33) if v33 => 8usize, _ => 8usize }));
}

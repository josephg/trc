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
fn f0(a0: i32, a1: (i32, D)) -> bool {
    (if (a0 < a0) { true } else { true })
}
fn f1(a0: D, a1: i32, a2: E) -> u8 {
    pick(once(|| true), 3u8, 1u8)
}
fn f2(a0: usize, a1: D) -> u8 {
    (match E::A(a1) { E::A(v5) => 6u8, E::B(v6, v7) if v7 => 7u8, _ => 0u8 })
}
fn f3(a0: &'static str, a1: D, a2: Option<i32>) -> E {
    let v10 = |v9: u8| { v9 }; let _ = v10(0u8); let _ = v10(0);
    E::A(a1)
}
fn f4() -> Option<i32> {
    if !(pick(true, true, true)) { for v19 in 0..3u8 { for v20 in 0..4u8 { let v25: u8 = (((match (match E::B(7, true) { E::A(v21) => Some((1usize, 4u8)), E::B(v22, v23) if v23 => Some((2usize, 8u8)), _ => Some((1usize, 6u8)) }) { Some(v24) => v19, None => 2u8 }) + 1u8) % 60); }
if false { break }     if true { if true { for v26 in 0..3u8 { let _ = D(4);
    let _ = (D(2), 3u8); }
    let v27: usize = 1usize; } } }
    let v28: u8 = 6u8; } else { let v29: (u8, i32) = (3u8, 6); }
    Some(2)
}
fn f5() -> P {
    let mut v31: Option<D> = Some(mk(({ let mut v30: Vec<bool> = Vec::<bool>::new(); 8u8 })));
    P { a: D(5), b: 5, c: D(15) }
}
fn main() {
    show!("f0"); let _ = f0(({ 2 }), (if true { let mut v1: u8 = 5u8; show!(5usize); (0, D(7)) } else { let v2: i32 = 7; (7, D(3)) }));
    show!("f0"); let _ = f0((match Some(D(5)) { Some(v3) => 5, None => 0 }), (4, D(3)));
    show!("f0"); let _ = f0(((4 + 2) % 60), (4, D(0)));
    show!("f0"); let _ = f0(4, app(|_| (3, D(7)), 8u8));
    show!("f1"); let _ = f1(mk(3u8), p(6), E::B(7, true));
    show!("f1"); let _ = f1(mk(0u8), ((5usize) as i32), E::A(D(3)));
    show!("f1"); let _ = f1(pick(true, D(4), D(1)), 3, E::A(D(3)));
    show!("f1"); let _ = f1((match None::<Option<bool>> { Some(v4) => D(8), None => D(2) }), 5, E::C);
    show!("f2"); let _ = f2(((6u8) as usize), D(8));
    show!("f2"); let _ = f2(6usize, mk(0u8));
    show!("f2"); let _ = f2(((2u8) as usize), pick(true, D(2), D(4)));
    show!("f2"); let _ = f2((match Some(false) { Some(v8) => 3usize, None => 4usize }), D(6));
    show!("f3"); let _ = f3(p(""), (match E::A(D(3)) { E::A(v11) => D(0), E::B(v12, v13) if v13 => D(6), _ => D(7) }), Some(2));
    show!("f3"); let _ = f3(p(""), ({ show!(2); let mut v14: i32 = 5; D(7) }), Some(6));
    show!("f3"); let _ = f3((if false { "" } else { let mut v15: (u8, (D, D)) = (5u8, (D(5), D(2))); "yy" }), D(4), Some(7));
    show!("f3"); let _ = f3((match E::A(D(6)) { E::A(v16) => "yy", E::B(v17, v18) if v18 => "", _ => "yy" }), D(4), None::<i32>);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

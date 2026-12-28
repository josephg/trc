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
fn f0(a0: usize) -> u8 {
    let v2: (D, Option<E>) = ({ let mut v1: (usize, u8) = (a0, (P { c: D(1), b: 8u8, a: D(3) }).b); (D(1), None::<E>) });
    8u8
}
fn f1(a0: bool, a1: i32, a2: P) -> u8 {
    f0(once(|| 4usize))
}
fn f2(a0: D, a1: &'static str) -> Vec<E> {
    let v6: P = ({ let _ = pick((0 == 6), (match Some(D(7)) { Some(v5) => E::B(4, false), None => E::C }), once(|| E::B(7, true))); let _ = E::C; P { a: D(5), b: 5, c: D(15) } });
    Vec::<E>::new()
}
fn f3(a0: Vec<E>, a1: D, a2: E) -> E {
    (match ({ if true { return E::A(D(3)); } let _ = a1; a2 }) { E::A(v13) => E::B(4, false), E::B(v14, v15) if v15 => E::B(4, false), _ => E::A(D(6)) })
}
fn f4(a0: Vec<i32>) -> P {
    for v18 in 0..3u8 { let _ = ({ let mut v19: Vec<&'static str> = Vec::new(); v19.push("x"); v19 }); }
    P { a: D(0), b: 0, c: D(10) }
}
fn f5(a0: i32, a1: E) -> usize {
    if ({ ({ if ((7u8) < (0u8)) { return ((2usize + 8usize) % 60); } true }) }) { let v22: u8 = 6u8;
    if let Some(v23) = Some(("", P { a: D(3), b: 3, c: D(13) })) { let v24: bool = false;
    let v26 = |v25: u8| { let mut v27: i32 = 8; (P { a: D(7), b: 7, c: D(17) }, D(2)) }; let _ = v26(0u8); let _ = v26(6); } } else { let v28: u8 = 2u8; }
    4usize
}
fn main() {
    show!("f0"); let _ = f0(((5usize + 6usize) % 60));
    show!("f0"); let _ = f0(((4usize) * 7usize % 20));
    show!("f0"); let _ = f0(8usize);
    show!("f0"); let _ = f0(((1u8) as usize));
    show!("f1"); let _ = f1(({ true }), (match Some("") { Some(v3) => 8, None => 8 }), P { a: D(5), b: 5, c: D(15) });
    show!("f1"); let _ = f1(({ true }), 4, P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1((if false { true } else { let mut v4: (D, P) = (D(5), P { a: D(8), b: 8, c: D(18) }); true }), 3, P { a: D(1), b: 1, c: D(11) });
    show!("f1"); let _ = f1((3 == 3), 7, P { a: D(3), b: 3, c: D(13) });
    show!("f2"); let _ = f2(mk(2u8), pick(false, "", "x"));
    show!("f2"); let _ = f2(mk(8u8), (if true { for v7 in 0..2u8 { let v8: bool = false;
    let mut v9: u8 = 1u8; } "" } else { let v11 = |v10: u8| { let _ = Some(D(2)); v10 }; let _ = v11(6u8); let _ = v11(2); "" }));
    show!("f2"); let _ = f2((if true { if true { show!(7u8);
    let v12: u8 = 1u8; } else { let _ = D(8); } D(7) } else { let _ = Vec::<i32>::new(); D(2) }), "x");
    show!("f2"); let _ = f2(mk(7u8), p(""));
    show!("f3"); let _ = f3(({ let mut v16: Vec<E> = Vec::new(); v16.push(E::A(D(0))); v16 }), ({ D(7) }), E::A(D(6)));
    show!("f3"); let _ = f3(f2(D(8), "yy"), D(2), E::C);
    show!("f3"); let _ = f3(({ Vec::<E>::new() }), D(8u8), E::A(D(3)));
    show!("f3"); let _ = f3((match Some(5usize) { Some(v17) => Vec::<E>::new(), None => Vec::<E>::new() }), D(5), E::B(1, false));
    show!("f4"); let _ = f4(({ let mut v20: Vec<i32> = Vec::new(); v20.push(7); v20 }));
    show!("f4"); let _ = f4(pick(true, Vec::<i32>::new(), Vec::<i32>::new()));
    show!("f4"); let _ = f4(Vec::<i32>::new());
    show!("f4"); let _ = f4(({ let mut v21: Vec<i32> = Vec::new(); v21.push(0); v21 }));
    show!("f5"); let _ = f5(((7usize) as i32), E::A(D(2)));
    show!("f5"); let _ = f5((match Some(P { a: D(7), b: 7, c: D(17) }) { Some(v29) => 5, None => 8 }), E::C);
    show!("f5"); let _ = f5(((6 + 3) % 60), E::B(4, false));
    show!("f5"); let _ = f5(({ for v30 in 0..2u8 { let _ = Vec::<usize>::new();
if false { continue } } 8 }), E::A(D(6)));
}

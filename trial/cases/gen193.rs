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
fn f0(a0: Option<D>, a1: E) -> Option<D> {
    let v2 = |v1: u8| { ({ let v3: ((u8, usize), u8) = once(|| ((1u8, 6usize), 7u8)); 5 }) }; let _ = v2(7u8); let _ = v2(1);
    a0
}
fn f1() -> &'static str {
    (match pick(true, None::<D>, None::<D>) { Some(v10) => "yy", None => "" })
}
fn f2(a0: D) -> Vec<D> {
    show!((if ((false && true) || false) { 4u8 } else { 3u8 }));
    Vec::<D>::new()
}
fn f3(a0: u8) -> i32 {
    ((app(|_| 0, 7u8)) * 2 % 20)
}
fn f4(a0: u8, a1: (bool, u8), a2: D) -> &'static str {
    p("")
}
fn f5(a0: D, a1: Option<D>, a2: Vec<usize>) -> u8 {
    ({ let mut v18: u8 = ((5u8 + 8u8) % 60); 5u8 })
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v4) => None::<D>, E::B(v5, v6) if v6 => Some(D(0)), _ => None::<D> }), E::C);
    show!("f0"); let _ = f0(app(|_| Some(D(4)), 0u8), E::A(D(0)));
    show!("f0"); let _ = f0(Some(D(3)), E::B(8u8, true));
    show!("f0"); let _ = f0(app(|_| Some(D(1)), 3u8), ({ if false { let v8 = |v7: u8| { let v9: P = P { a: D(5), b: 5, c: D(15) }; Vec::<u8>::new() }; let _ = v8(8u8); let _ = v8(0);
    let _ = Vec::<E>::new(); } E::A(D(0)) }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(app(|_| D(3), 8u8));
    show!("f2"); let _ = f2(D(4u8));
    show!("f2"); let _ = f2((if false { let v12 = |v11: u8| { for v13 in 0..2u8 { let v15 = |v14: u8| { let _ = None::<i32>; 0 }; let _ = v15(0u8); let _ = v15(2);
    let v16: Option<usize> = None::<usize>; } Vec::<D>::new() }; let _ = v12(1u8); let _ = v12(5); let _ = D(8); D(7) } else { let v17: &'static str = "x"; D(1) }));
    show!("f2"); let _ = f2(D(4u8));
    show!("f3"); let _ = f3(p(8u8));
    show!("f3"); let _ = f3(risk(0u8));
    show!("f3"); let _ = f3(p(4u8));
    show!("f3"); let _ = f3(risk(8u8));
    show!("f4"); let _ = f4((P { a: D(2), b: 2, c: D(12) }).b, pick(false, (false, 5u8), (true, 5u8)), D(7));
    show!("f4"); let _ = f4(((5u8 + 6u8) % 60), (true, 7u8), D(0));
    show!("f4"); let _ = f4(((6u8 + 2u8) % 60), (false, 3u8), D(3));
    show!("f4"); let _ = f4(({ if false { show!(6usize);
    let _ = None::<&'static str>; } else { show!(1usize); } let _ = (7usize, P { a: D(0), b: 0, c: D(10) }); 2u8 }), (true, 4u8), D(5));
    show!("f5"); let _ = f5(({ let mut v19: D = D(5); D(3) }), None::<D>, Vec::<usize>::new());
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v20) => D(5), E::B(v21, v22) if v22 => D(3), _ => D(8) }), None::<D>, Vec::<usize>::new());
    show!("f5"); let _ = f5((P { a: D(5), b: 5, c: D(15) }).c, (match E::B(1, false) { E::A(v23) => Some(D(3)), E::B(v24, v25) if v25 => None::<D>, _ => None::<D> }), Vec::<usize>::new());
    show!("f5"); let _ = f5(app(|_| D(0), 0u8), Some(D(7)), Vec::<usize>::new());
}

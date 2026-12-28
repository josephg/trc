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
fn f0(a0: u8, a1: Option<bool>) -> Vec<u8> {
    ({ let mut v1: Vec<u8> = Vec::new(); v1.push(((6usize) as u8)); v1 })
}
fn f1(a0: Option<usize>, a1: D, a2: (D, i32)) -> i32 {
    let _ = Some(((once(|| 0u8) + (D(6)).eat()) % 60));
    let v4 = |v3: u8| { Some(D(3)) }; let _ = v4(4u8); let _ = v4(7);
    let mut v5: i32 = 8;
    ((v5 + (4 * 2 % 20)) % 60)
}
fn f2(a0: u8) -> Option<usize> {
    let mut v10: u8 = (P { c: (match E::C { E::A(v7) => v7, E::B(v8, v9) if v9 => D(3), _ => D(1) }), b: a0, a: D(3) }).b;
    Some(6usize)
}
fn f3(a0: Vec<E>, a1: E, a2: u8) -> i32 {
    (if true { 4 } else { 7 })
}
fn f4(a0: Option<i32>, a1: E, a2: Vec<D>) -> u8 {
    let v16: i32 = (if ((0u8) < (5u8)) { f3(Vec::<E>::new(), a1, 8u8) } else { let v15: Vec<(usize, u8)> = Vec::<(usize, u8)>::new(); 6 });
    4u8
}
fn f5(a0: u8, a1: Option<i32>) -> Option<bool> {
    Some((if false { if true { let mut v20: Vec<u8> = Vec::<u8>::new();
    let mut v21: u8 = 1u8; } true } else { false }))
}
fn main() {
    show!("f0"); let _ = f0(({ let _ = (D(0), D(3)); for v2 in 0..4u8 { if false { break }     show!(""); } 4u8 }), None::<bool>);
    show!("f0"); let _ = f0(((1usize) as u8), Some(false));
    show!("f0"); let _ = f0((Some(D(4))).more(), Some(false));
    show!("f0"); let _ = f0(once(|| 3u8), pick(false, Some(false), None::<bool>));
    show!("f1"); let _ = f1(pick(false, Some(6usize), None::<usize>), D(0), (D(7), 7));
    show!("f1"); let _ = f1(Some(3usize), pick(false, D(8), D(2)), (D(0), 5));
    show!("f1"); let _ = f1(Some(2usize), (if false { if true { let _ = D(8);
    show!(3u8); } if true { let _ = E::C;
    let mut v6: D = D(7); } D(0) } else { D(8) }), (D(3), 2));
    show!("f1"); let _ = f1(Some(8usize), D(0), (D(8), 7));
    show!("f2"); let _ = f2((7 as u8));
    show!("f2"); let _ = f2(app(|_| 6u8, 6u8));
    show!("f2"); let _ = f2(((8usize) as u8));
    show!("f2"); let _ = f2(risk(3u8));
    show!("f3"); let _ = f3(({ let mut v11: Vec<E> = Vec::new(); v11.push(E::A(D(3))); v11 }), E::B(7, true), 4u8);
    show!("f3"); let _ = f3(({ let mut v12: Vec<E> = Vec::new(); v12.push(E::C); v12 }), E::A(D(5)), 8u8);
    show!("f3"); let _ = f3(({ let mut v13: Vec<E> = Vec::new(); v13.push(E::A(D(3))); v13 }), E::A(D(0)), 2u8);
    show!("f3"); let _ = f3(({ let mut v14: Vec<E> = Vec::new(); v14.push(E::A(D(6))); v14 }), E::A(D(0)), 7u8);
    show!("f4"); let _ = f4((Some(7u8)).map(|v17| 2), E::C, Vec::<D>::new());
    show!("f4"); let _ = f4((Some(1u8)).map(|v18| 0), E::B(1, false), Vec::<D>::new());
    show!("f4"); let _ = f4((None::<u8>).map(|v19| 7), E::A(D(3)), Vec::<D>::new());
    show!("f4"); let _ = f4(pick(false, None::<i32>, Some(7)), E::B(7, true), Vec::<D>::new());
    show!("f5"); let _ = f5(((7usize) as u8), Some(7));
    show!("f5"); let _ = f5(pick(false, 6u8, 4u8), None::<i32>);
    show!("f5"); let _ = f5(({ let v23 = |v22: u8| { let mut v24: Option<Vec<&'static str>> = None::<Vec<&'static str>>; let _ = Some(3u8); Some(4usize) }; let _ = v23(6u8); let _ = v23(5); if true { let mut v25: &'static str = "";
    let _ = (E::A(D(3)), 8); } else { let _ = Vec::<D>::new(); } 5u8 }), None::<i32>);
    show!("f5"); let _ = f5(f4(Some(4), E::A(D(3)), Vec::<D>::new()), None::<i32>);
}

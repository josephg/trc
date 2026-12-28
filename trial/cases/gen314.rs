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
fn f0(a0: (bool, usize), a1: &'static str) -> D {
    if (if !true { let mut v1: Vec<D> = Vec::<D>::new(); false } else { if let Some(v2) = None::<bool> { let v3: Option<D> = Some(D(2));
    if true { let v5 = |v4: u8| { ("x", 5u8) }; let _ = v5(0u8); let _ = v5(8);
    let v7 = |v6: u8| { show!(8); Vec::<&'static str>::new() }; let _ = v7(5u8); let _ = v7(8); } else { let mut v8: bool = v2; } } true }) { let v9: u8 = 1u8; } else { let v10: E = E::C; }
    D(4)
}
fn f1() -> (usize, &'static str) {
    for v13 in 0..2u8 { let mut v14: u8 = (P { c: D(7u8), b: v13, a: f0((false, 5usize), "x") }).b;
    let mut v23: D = ({ show!(({ if let Some(v15) = Some("x") { if (if pick(true, true, false) { if let Some(v16) = once(|| pick(true, Some(D(5)), Some(D(5)))) { let v17: D = v16;
    let _ = P { c: v17, b: v14, a: D(2u8) }; } if true { let mut v18: &'static str = "x";
    let v19: Option<D> = Some(D(6)); } false } else { true }) { let v20: u8 = 2u8;
    show!(6); }
    let v21: Vec<usize> = Vec::<usize>::new(); } v14 = v13; 5u8 })); let v22: Vec<u8> = Vec::<u8>::new(); D(1) }); }
    (5usize, "")
}
fn f2(a0: u8, a1: u8) -> Vec<u8> {
    let v24: u8 = p((a0 * 8u8 % 20));
    Vec::<u8>::new()
}
fn f3() -> P {
    (match Some(Vec::<u8>::new()) { Some(v33) => P { a: D(5), b: 5, c: D(15) }, None => P { a: D(1), b: 1, c: D(11) } })
}
fn f4(a0: Option<bool>, a1: (i32, &'static str), a2: (bool, u8)) -> u8 {
    let _ = (E::B((match Some(D(8)) { Some(v34) => 4u8, None => 1u8 }), ({ true })), ((({ let _ = once(|| pick((2 < 2), ({ show!(true); D(5) }), D(0))); 3usize }) + 4usize) % 60));
    4u8
}
fn f5(a0: i32, a1: Vec<E>) -> Option<i32> {
    let v39: usize = (match E::B(3u8, false) { E::A(v36) => 5usize, E::B(v37, v38) if v38 => 5usize, _ => 3usize });
    Some(7)
}
fn main() {
    show!("f0"); let _ = f0((if true { (false, 7usize) } else { (true, 7usize) }), "");
    show!("f0"); let _ = f0((false, 5usize), "");
    show!("f0"); let _ = f0((if true { let _ = (E::A(D(3)), 3u8); (false, 7usize) } else { let v11: u8 = 3u8; let mut v12: D = D(5); (true, 3usize) }), "yy");
    show!("f0"); let _ = f0((false, 1usize), "yy");
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match E::C { E::A(v25) => 3u8, E::B(v26, v27) if v27 => v26, _ => 7u8 }), 2u8);
    show!("f2"); let _ = f2(p(2u8), ((8u8 + 4u8) % 60));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v28) => 3u8, E::B(v29, v30) if v30 => v29, _ => 7u8 }), 4u8);
    show!("f2"); let _ = f2((P { a: D(2), b: 2, c: D(12) }).b, ({ show!(0u8); for v31 in 0..2u8 { let mut v32: Vec<u8> = Vec::<u8>::new();
    show!(3usize); } 5u8 }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(Some(false), pick(false, (3, ""), (5, "")), (false, 2u8));
    show!("f4"); let _ = f4(pick(true, Some(true), Some(true)), (6, "yy"), (true, 6u8));
    show!("f4"); let _ = f4(Some(false), once(|| (1, "")), (false, 2u8));
    show!("f4"); let _ = f4((if true { Some(true) } else { let v35: P = P { a: D(4), b: 4, c: D(14) }; Some(true) }), (4, ""), (false, 2u8));
    show!("f5"); let _ = f5((7 * 5 % 20), ({ let mut v40: Vec<E> = Vec::new(); v40.push(E::B(7, true)); v40 }));
    show!("f5"); let _ = f5(app(|_| 0, 4u8), ({ let mut v41: Vec<E> = Vec::new(); v41.push(E::A(D(6))); v41 }));
    show!("f5"); let _ = f5((match Some(5usize) { Some(v42) => 3, None => 4 }), Vec::<E>::new());
    show!("f5"); let _ = f5(app(|_| 0, 0u8), (match None::<u8> { Some(v43) => Vec::<E>::new(), None => Vec::<E>::new() }));
}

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
fn f0(a0: Option<E>, a1: Option<usize>) -> (i32, u8) {
    let mut v8: D = (if (((7u8) == (7u8)) || (match E::B(4, false) { E::A(v1) => true, E::B(v2, v3) if v3 => false, _ => false })) { let mut v7: &'static str = (match E::A(D(1)) { E::A(v4) => "", E::B(v5, v6) if v6 => "x", _ => "" }); D(3) } else { D(7) });
    (6, 8u8)
}
fn f1(a0: (bool, P), a1: (usize, bool)) -> (bool, P) {
    (true, P { a: D(7), b: 7, c: D(17) })
}
fn f2(a0: D, a1: bool, a2: bool) -> Option<u8> {
    let _ = P { c: (match E::B(1, false) { E::A(v16) => a0, E::B(v17, v18) if v18 => D(5), _ => D(5) }), b: once(|| 0u8), a: (if true { let v25: Option<u8> = (match (match E::A(D(4)) { E::A(v19) => E::A(D(6)), E::B(v20, v21) if v21 => E::B(1, false), _ => E::C }) { E::A(v22) => None::<u8>, E::B(v23, v24) if v24 => None::<u8>, _ => Some(1u8) }); D(1) } else { let v27 = |v26: u8| { E::B(7, true) }; let _ = v27(2u8); let _ = v27(7); D(0) }) };
    Some(5u8)
}
fn f3(a0: D, a1: E) -> (i32, usize) {
    let mut v33: u8 = (D((match E::C { E::A(v30) => 3u8, E::B(v31, v32) if v32 => 2u8, _ => 0u8 }))).get();
    v33 = (v33 + v33) % 50;
    let _ = a1;
    pick(false, (7, 6usize), (7, 4usize))
}
fn f4(a0: i32) -> Vec<usize> {
    if ((match E::B(4, false) { E::A(v37) => 0u8, E::B(v38, v39) if v39 => 6u8, _ => 4u8 }) < (size(D(7)))) { let mut v40: u8 = 4u8;
    if false { return Vec::<usize>::new(); } }
    Vec::<usize>::new()
}
fn f5(a0: E, a1: u8) -> bool {
    let v46: E = (match (match a0 { E::A(v41) => ({ if true { let mut v44: E = (if (false && true) { show!("x"); show!(a1); E::B(7, true) } else { E::A(D(6)) });
    show!(a1); } Some(Vec::<bool>::new()) }), E::B(v42, v43) if v43 => Some(Vec::<bool>::new()), _ => Some(Vec::<bool>::new()) }) { Some(v45) => E::B(7, true), None => E::A(D(6)) });
    false
}
fn main() {
    show!("f0"); let _ = f0(Some(E::C), None::<usize>);
    show!("f0"); let _ = f0(Some(E::C), Some(5usize));
    show!("f0"); let _ = f0(Some(E::B(7, true)), (match E::A(D(6)) { E::A(v9) => Some(7usize), E::B(v10, v11) if v11 => Some(6usize), _ => None::<usize> }));
    show!("f0"); let _ = f0(Some(E::A(D(0))), (match E::A(D(0)) { E::A(v12) => None::<usize>, E::B(v13, v14) if v14 => Some(5usize), _ => Some(1usize) }));
    show!("f1"); let _ = f1(pick(true, (true, P { a: D(5), b: 5, c: D(15) }), (true, P { a: D(4), b: 4, c: D(14) })), (0usize, true));
    show!("f1"); let _ = f1((match Some(D(4)) { Some(v15) => (true, P { a: D(0), b: 0, c: D(10) }), None => (true, P { a: D(5), b: 5, c: D(15) }) }), (2usize, true));
    show!("f1"); let _ = f1((true, P { a: D(5), b: 5, c: D(15) }), (0usize, true));
    show!("f1"); let _ = f1((if false { (false, P { a: D(4), b: 4, c: D(14) }) } else { show!(6usize); (false, P { a: D(8), b: 8, c: D(18) }) }), (8usize, false));
    show!("f2"); let _ = f2((if false { if false { show!(true);
    let mut v28: usize = 2usize; } else { let mut v29: bool = false; } D(8) } else { show!(true); D(3) }), false, true);
    show!("f2"); let _ = f2(D(1u8), !true, true);
    show!("f2"); let _ = f2((P { a: D(3), b: 3, c: D(13) }).c, !true, true);
    show!("f2"); let _ = f2((if true { D(4) } else { let _ = D(2); D(5) }), false, true);
    show!("f3"); let _ = f3((match E::B(1, false) { E::A(v34) => D(3), E::B(v35, v36) if v36 => D(6), _ => D(4) }), E::C);
    show!("f3"); let _ = f3(mk(8u8), (if false { let _ = E::C; show!(6u8); E::B(7, true) } else { E::B(7, true) }));
    show!("f3"); let _ = f3(pick(true, D(4), D(8)), E::A(D(0)));
    show!("f3"); let _ = f3(D(4), E::B(5u8, true));
    show!("f4"); let _ = f4((if false { let _ = D(0); 3 } else { 1 }));
    show!("f4"); let _ = f4(({ 4 }));
    show!("f4"); let _ = f4(7);
    show!("f4"); let _ = f4(once(|| 2));
    show!("f5"); let _ = f5(E::B(7, true), p(7u8));
    show!("f5"); let _ = f5(E::B(2u8, false), 5u8);
    show!("f5"); let _ = f5(E::A(D(0)), (match E::C { E::A(v47) => 1u8, E::B(v48, v49) if v49 => 8u8, _ => 6u8 }));
    show!("f5"); let _ = f5(E::B(0u8, false), 4u8);
}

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
fn f0(a0: (bool, usize)) -> u8 {
    (if pick(true, false, true) { 4u8 } else { if true { for v1 in 0..3u8 { let _ = D(6); } } 3u8 })
}
fn f1(a0: u8, a1: D, a2: u8) -> D {
    let mut v8: E = (match E::B((if false { if false {  } 5u8 } else { 1u8 }), false) { E::A(v5) => E::B(1, false), E::B(v6, v7) if v7 => E::A(D(6)), _ => E::C });
    a1
}
fn f2(a0: D, a1: i32, a2: u8) -> Option<usize> {
    pick((match E::B(7, true) { E::A(v16) => false, E::B(v17, v18) if v18 => true, _ => false }), Some(5usize), None::<usize>)
}
fn f3(a0: bool) -> (&'static str, bool) {
    pick(a0, ("", false), ("yy", false))
}
fn f4(a0: bool, a1: Option<usize>, a2: Vec<D>) -> u8 {
    pick(false, 0u8, 7u8)
}
fn f5(a0: i32, a1: Vec<D>, a2: usize) -> u8 {
    if ((pick(true, 6u8, 4u8)) == ((D(4)).eat())) { if let Some(v30) = (Some(8u8)).map(|v29| Some(2u8)) { let v32 = |v31: u8| { (if !true { let mut v33: bool = true; "" } else { let mut v34: Vec<D> = Vec::<D>::new(); if true { let mut v35: D = D(3);
    show!(3usize); } "yy" }) }; let _ = v32(2u8); let _ = v32(4);
    let mut v36: usize = a2; } }
    2u8
}
fn main() {
    show!("f0"); let _ = f0(pick(true, (false, 8usize), (true, 2usize)));
    show!("f0"); let _ = f0((match E::C { E::A(v2) => (false, 8usize), E::B(v3, v4) if v4 => (false, 7usize), _ => (false, 3usize) }));
    show!("f0"); let _ = f0((false, 4usize));
    show!("f0"); let _ = f0(pick(true, (true, 4usize), (true, 2usize)));
    show!("f1"); let _ = f1(risk(8u8), (match E::C { E::A(v9) => D(5), E::B(v10, v11) if v11 => D(7), _ => D(3) }), 8u8);
    show!("f1"); let _ = f1((match E::A(D(6)) { E::A(v12) => 3u8, E::B(v13, v14) if v14 => 0u8, _ => 7u8 }), D(3), 8u8);
    show!("f1"); let _ = f1(app(|_| 5u8, 6u8), (match Some("yy") { Some(v15) => D(2), None => D(1) }), 1u8);
    show!("f1"); let _ = f1(risk(0u8), D(2), 2u8);
    show!("f2"); let _ = f2(mk(3u8), ((4u8) as i32), 0u8);
    show!("f2"); let _ = f2(D(1u8), (if true { let v20 = |v19: u8| { let mut v21: D = D(5); let _ = Some(true); 5u8 }; let _ = v20(2u8); let _ = v20(6); let _ = Some(E::B(7, true)); 1 } else { let v22: i32 = 7; 5 }), 6u8);
    show!("f2"); let _ = f2(pick(false, D(4), D(8)), 6, 8u8);
    show!("f2"); let _ = f2(f1(0u8, D(3), 0u8), 5, 1u8);
    show!("f3"); let _ = f3((match E::A(D(0)) { E::A(v23) => true, E::B(v24, v25) if v25 => true, _ => true }));
    show!("f3"); let _ = f3(true);
    show!("f3"); let _ = f3(((4u8) == (3u8)));
    show!("f3"); let _ = f3((match Some(E::B(4, false)) { Some(v26) => true, None => false }));
    show!("f4"); let _ = f4(false, (Some(2u8)).map(|v27| 3usize), Vec::<D>::new());
    show!("f4"); let _ = f4((true && false), Some(2usize), Vec::<D>::new());
    show!("f4"); let _ = f4(!false, (Some(3u8)).map(|v28| 3usize), Vec::<D>::new());
    show!("f4"); let _ = f4(false, app(|_| Some(7usize), 8u8), Vec::<D>::new());
    show!("f5"); let _ = f5(p(4), ({ let mut v37: &'static str = "yy"; Vec::<D>::new() }), 5usize);
    show!("f5"); let _ = f5(((4usize) as i32), (if true { let _ = D(0); let v38: Vec<E> = Vec::<E>::new(); Vec::<D>::new() } else { Vec::<D>::new() }), 5usize);
    show!("f5"); let _ = f5(((0 + 7) % 60), Vec::<D>::new(), 0usize);
    show!("f5"); let _ = f5(app(|_| 2, 0u8), ({ let mut v39: Vec<D> = Vec::new(); v39.push(D(2)); v39 }), 5usize);
}

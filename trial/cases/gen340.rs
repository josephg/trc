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
fn f0(a0: &'static str, a1: i32) -> u8 {
    0u8
}
fn f1() -> D {
    let mut v2: usize = ({ show!(pick((match Some(5) { Some(v1) => false, None => true }), app(|_| 1, 1u8), 1)); 8usize });
    D(5)
}
fn f2() -> i32 {
    if let Some(v6) = Some((match E::B(1, false) { E::A(v3) => 5u8, E::B(v4, v5) if v5 => v4, _ => 8u8 })) { let _ = once(|| (match None::<D> { Some(v7) => (D(6), P { a: D(4), b: 4, c: D(14) }), None => (D(4), P { a: D(4), b: 4, c: D(14) }) })); }
    0
}
fn f3() -> Option<u8> {
    pick(((5u8) < (6u8)), Some(3u8), None::<u8>)
}
fn f4(a0: Vec<usize>, a1: Option<i32>) -> bool {
    let v12: Option<D> = Some((if (match E::A(D(6)) { E::A(v8) => false, E::B(v9, v10) if v10 => v10, _ => true }) { if app(|_| true, 0u8) { let mut v11: u8 = ({ (P { a: D(6), b: 6, c: D(16) }).b });
    show!(6u8); } D(2) } else { D(5) }));
    false
}
fn f5() -> E {
    let v21 = |v20: u8| { show!(once(|| "x")); (8u8, P { a: D(2), b: 2, c: D(12) }) }; let _ = v21(5u8); let _ = v21(7);
    E::C
}
fn main() {
    show!("f0"); let _ = f0(p("yy"), ({ let _ = None::<u8>; 3 }));
    show!("f0"); let _ = f0(pick(true, "", "yy"), 0);
    show!("f0"); let _ = f0(p("x"), ((1usize) as i32));
    show!("f0"); let _ = f0(p("yy"), ((0u8) as i32));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ if true { let mut v13: Option<Vec<i32>> = None::<Vec<i32>>;
    show!(3); } else {  } Vec::<usize>::new() }), Some(6));
    show!("f4"); let _ = f4((match Some(false) { Some(v14) => Vec::<usize>::new(), None => Vec::<usize>::new() }), Some(7));
    show!("f4"); let _ = f4(({ let mut v15: Vec<usize> = Vec::new(); v15.push(4usize); v15 }), (match E::A(D(3)) { E::A(v16) => Some(5), E::B(v17, v18) if v18 => Some(6), _ => Some(3) }));
    show!("f4"); let _ = f4(({ let mut v19: Vec<usize> = Vec::new(); v19.push(0usize); v19 }), Some(4));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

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
fn f0(a0: D) -> u8 {
    let v2 = |v1: u8| { let _ = (match E::B(2u8, true) { E::A(v3) => ({ (D(2), D(7)) }), E::B(v4, v5) if v5 => (if true { let _ = Some(({ 4usize })); let mut v6: Vec<(usize, i32)> = Vec::<(usize, i32)>::new(); (D(4), D(3)) } else { let mut v7: Option<P> = None::<P>; (D(6), D(2)) }), _ => (D(8), D(3)) }); show!("x"); Vec::<i32>::new() }; let _ = v2(7u8); let _ = v2(3);
    4u8
}
fn f1(a0: (D, usize)) -> i32 {
    pick(({ let v10: u8 = 0u8; false }), 8, 8)
}
fn f2(a0: Vec<bool>) -> &'static str {
    p("yy")
}
fn f3(a0: i32, a1: D, a2: E) -> D {
    a1
}
fn f4() -> D {
    D((P { a: D(8), b: 8, c: D(18) }).b)
}
fn f5(a0: i32, a1: i32, a2: E) -> E {
    let mut v22: u8 = (match (if (match E::B(7, true) { E::A(v14) => true, E::B(v15, v16) if v16 => v16, _ => false }) { Some(5) } else { let v17: D = D(1); if let Some(v18) = Some(D(0)) { let v19: usize = 8usize;
    let mut v20: Option<Option<P>> = Some(Some(P { a: D(2), b: 2, c: D(12) })); } Some(8) }) { Some(v21) => 1u8, None => 8u8 });
    E::B(4, false)
}
fn main() {
    show!("f0"); let _ = f0((match None::<bool> { Some(v8) => D(1), None => D(7) }));
    show!("f0"); let _ = f0((match None::<u8> { Some(v9) => D(4), None => D(7) }));
    show!("f0"); let _ = f0(D(8u8));
    show!("f0"); let _ = f0(D(0u8));
    show!("f1"); let _ = f1((D(8), 8usize));
    show!("f1"); let _ = f1(pick(false, (D(4), 0usize), (D(8), 0usize)));
    show!("f1"); let _ = f1((D(2), 7usize));
    show!("f1"); let _ = f1((D(8), 1usize));
    show!("f2"); let _ = f2(({ let mut v11: Vec<bool> = Vec::new(); v11.push(false); v11 }));
    show!("f2"); let _ = f2(({ let mut v12: Vec<bool> = Vec::new(); v12.push(true); v12 }));
    show!("f2"); let _ = f2(Vec::<bool>::new());
    show!("f2"); let _ = f2(({ let mut v13: Vec<bool> = Vec::new(); v13.push(false); v13 }));
    show!("f3"); let _ = f3(pick(true, 3, 3), D(4), E::C);
    show!("f3"); let _ = f3(((8usize) as i32), mk(2u8), E::B(1, false));
    show!("f3"); let _ = f3(8, mk(8u8), E::A(D(3)));
    show!("f3"); let _ = f3(((3u8) as i32), mk(6u8), E::B(1, false));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match None::<P> { Some(v23) => 3, None => 2 }), 8, E::B(7, true));
    show!("f5"); let _ = f5(f1((D(3), 0usize)), 8, E::A(D(6)));
    show!("f5"); let _ = f5(once(|| 3), f1((D(3), 8usize)), E::C);
    show!("f5"); let _ = f5(0, (match E::A(D(6)) { E::A(v24) => 7, E::B(v25, v26) if v26 => 6, _ => 2 }), E::A(D(3)));
}

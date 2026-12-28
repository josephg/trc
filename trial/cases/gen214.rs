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
fn f0(a0: u8, a1: u8) -> Vec<D> {
    ({ let mut v1: Vec<D> = Vec::new(); v1.push(D(5u8)); v1 })
}
fn f1() -> u8 {
    (match E::B(1, false) { E::A(v6) => P { a: D(6), b: 6, c: D(16) }, E::B(v7, v8) if v8 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(5), b: 5, c: D(15) } }).b
}
fn f2() -> u8 {
    let mut v10: D = D(((({ 5u8 }) + (match Some((4u8, D(3))) { Some(v9) => 3u8, None => 0u8 })) % 60));
    v10 = v10;
    let v12 = |v11: u8| { let v13: u8 = f1(); ({ let mut v14: Vec<u8> = Vec::new(); v14.push((v13 * 8u8 % 20)); v14 }) }; let _ = v12(2u8); let _ = v12(0);
    let v18: ((&'static str, D), E) = ((match E::B(1u8, true) { E::A(v15) => ("", D(7)), E::B(v16, v17) if v17 => ("yy", D(5)), _ => ("yy", D(2)) }), pick((true || true), E::B(0u8, false), E::A(D(0))));
    5u8
}
fn f3(a0: u8, a1: i32, a2: i32) -> bool {
    ((3 as usize) == (6usize))
}
fn f4() -> (D, u8) {
    (D(5), 6u8)
}
fn f5(a0: u8, a1: bool) -> &'static str {
    if (match E::A(D(7)) { E::A(v20) => ((7usize) < (7usize)), E::B(v21, v22) if v22 => a1, _ => a1 }) { let _ = (match pick(a1, (if a1 { E::A(D(3)) } else { E::A(D(0)) }), E::A(D(3))) { E::A(v23) => Vec::<i32>::new(), E::B(v24, v25) if v25 => Vec::<i32>::new(), _ => Vec::<i32>::new() });
    for v26 in 0..2u8 { let _ = D(2);
    let v27: u8 = a0; } } else {  }
    "yy"
}
fn main() {
    show!("f0"); let _ = f0((match E::A(D(6)) { E::A(v2) => 8u8, E::B(v3, v4) if v4 => 8u8, _ => 8u8 }), 7u8);
    show!("f0"); let _ = f0(risk(6u8), p(0u8));
    show!("f0"); let _ = f0((1 as u8), (if true { 7u8 } else { let v5: D = D(0); 3u8 }));
    show!("f0"); let _ = f0((1 as u8), (D(2)).get());
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(risk(8u8), ({ 6 }), 8);
    show!("f3"); let _ = f3(once(|| 2u8), ((8u8) as i32), 1);
    show!("f3"); let _ = f3(risk(3u8), (match Some(E::C) { Some(v19) => 6, None => 1 }), 8);
    show!("f3"); let _ = f3((Some(D(7))).more(), 2, 0);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p(3u8), ({ let _ = Some("x"); let _ = (2u8, 6usize); false }));
    show!("f5"); let _ = f5((P { a: D(6), b: 6, c: D(16) }).b, (match None::<&'static str> { Some(v28) => true, None => true }));
    show!("f5"); let _ = f5(f2(), (if false { show!(5usize); true } else { let _ = D(5); true }));
    show!("f5"); let _ = f5((D(3)).eat(), (false || true));
}

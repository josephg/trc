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
fn f0(a0: u8, a1: Option<u8>) -> i32 {
    pick(!false, 4, 1)
}
fn f1() -> D {
    let mut v2: (usize, usize) = once(|| once(|| (0usize, 2usize)));
    show!(app(|_| (if false { let _ = (once(|| (if false { let mut v3: Option<u8> = Some(4u8); 6usize } else { let v4: D = D(3); let mut v5: (u8, Option<u8>) = (3u8, Some(3u8)); 1usize })), 8u8); false } else { true }), 0u8));
    D(5)
}
fn f2() -> &'static str {
    show!(!(once(|| app(|_| true, 0u8))));
    show!(app(|_| p("yy"), 3u8));
    if pick((false && true), true, true) { let mut v6: E = E::B(1, false); } else { let mut v7: Vec<usize> = Vec::<usize>::new(); }
    "x"
}
fn f3(a0: (usize, bool), a1: D, a2: Vec<u8>) -> D {
    let _ = D((3 as u8));
    a1
}
fn f4(a0: bool, a1: P) -> P {
    let mut v14: (P, u8) = ({ (P { a: D(1), b: 1, c: D(11) }, 3u8) });
    a1
}
fn f5(a0: P) -> Vec<u8> {
    ({ let mut v19: Vec<u8> = Vec::new(); v19.push(3u8); v19 })
}
fn main() {
    show!("f0"); let _ = f0(((4u8) * 6u8 % 20), Some(6u8));
    show!("f0"); let _ = f0(((8usize) as u8), Some(6u8));
    show!("f0"); let _ = f0(((0u8 + 7u8) % 60), Some(7u8));
    show!("f0"); let _ = f0((match None::<u8> { Some(v1) => 6u8, None => 8u8 }), Some(2u8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((4usize, true), D(8), Vec::<u8>::new());
    show!("f3"); let _ = f3(({ let v8: Vec<Vec<u8>> = Vec::<Vec<u8>>::new(); let mut v9: usize = 8usize; (6usize, true) }), D(3), Vec::<u8>::new());
    show!("f3"); let _ = f3((if false { (8usize, false) } else { for v10 in 0..3u8 { let v11: E = E::A(D(0));
    let _ = D(7); } let v13 = |v12: u8| { D(2) }; let _ = v13(1u8); let _ = v13(2); (0usize, true) }), D(8), Vec::<u8>::new());
    show!("f3"); let _ = f3(({ (3usize, true) }), mk(1u8), Vec::<u8>::new());
    show!("f4"); let _ = f4(!false, P { c: D(6), b: 1u8, a: D(8) });
    show!("f4"); let _ = f4((match E::B(7, true) { E::A(v15) => true, E::B(v16, v17) if v17 => true, _ => false }), P { a: D(6), b: 6, c: D(16) });
    show!("f4"); let _ = f4((match Some(None::<D>) { Some(v18) => true, None => false }), P { a: D(8), b: 8, c: D(18) });
    show!("f4"); let _ = f4(app(|_| true, 3u8), P { c: D(5), b: 2u8, a: D(8) });
    show!("f5"); let _ = f5(f4(false, P { a: D(8), b: 8, c: D(18) }));
    show!("f5"); let _ = f5(P { a: D(2), b: 2, c: D(12) });
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v20) => P { a: D(8), b: 8, c: D(18) }, E::B(v21, v22) if v22 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(7), b: 7, c: D(17) } }));
    show!("f5"); let _ = f5(P { c: D(5), b: 2u8, a: D(6) });
}

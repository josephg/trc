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
fn f0(a0: Vec<u8>) -> u8 {
    pick((if true { let v1: Vec<usize> = Vec::<usize>::new(); true } else { let v3 = |v2: u8| { show!(2u8); let v5 = |v4: u8| { Some(D(5)) }; let _ = v5(1u8); let _ = v5(5); P { a: D(5), b: 5, c: D(15) } }; let _ = v3(6u8); let _ = v3(2); true }), 8u8, 7u8)
}
fn f1() -> (&'static str, D) {
    ({ ("", D(7)) })
}
fn f2() -> (D, &'static str) {
    (if ((2usize) < (1usize)) { if false { let _ = Some(5u8);
    let mut v10: Option<&'static str> = Some(""); } (D(6), "x") } else { (D(0), "yy") })
}
fn f3(a0: E, a1: u8) -> usize {
    show!(((app(|_| pick(false, true, true), 5u8)) || (once(|| false))));
    let v12 = |v11: u8| { ({ ((8usize + 3usize) % 60) }) }; let _ = v12(3u8); let _ = v12(3);
    (if true { let v14 = |v13: u8| { 3usize }; let _ = v14(8u8); let _ = v14(1); "x" } else { let _ = (8u8, P { a: D(0), b: 0, c: D(10) }); show!(""); "x" }).len()
}
fn f4(a0: P) -> i32 {
    let v20: u8 = ({ let v17 = |v16: u8| { let _ = (6u8, true); for v18 in 0..2u8 { let mut v19: u8 = 3u8;
if false { continue } } 0usize }; let _ = v17(3u8); let _ = v17(2); 8u8 });
    7
}
fn f5() -> D {
    (P { a: D(6), b: 6, c: D(16) }).a
}
fn main() {
    show!("f0"); let _ = f0((if true { let mut v6: Option<u8> = Some(6u8); show!(8usize); Vec::<u8>::new() } else { Vec::<u8>::new() }));
    show!("f0"); let _ = f0(({ let mut v7: Vec<u8> = Vec::new(); v7.push(4u8); v7 }));
    show!("f0"); let _ = f0((if false { show!(6u8); let mut v8: Option<D> = Some(D(6)); Vec::<u8>::new() } else { Vec::<u8>::new() }));
    show!("f0"); let _ = f0(({ let mut v9: Vec<u8> = Vec::new(); v9.push(5u8); v9 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(E::A(D(7)), ((1u8 + 4u8) % 60));
    show!("f3"); let _ = f3((match Some(D(3)) { Some(v15) => E::C, None => E::C }), 1u8);
    show!("f3"); let _ = f3(E::B(6u8, true), 1u8);
    show!("f3"); let _ = f3(E::A(D(5)), (P { a: D(1), b: 1, c: D(11) }).b);
    show!("f4"); let _ = f4(P { c: D(7), b: 4u8, a: D(7) });
    show!("f4"); let _ = f4((match Some(6usize) { Some(v21) => P { a: D(5), b: 5, c: D(15) }, None => P { a: D(8), b: 8, c: D(18) } }));
    show!("f4"); let _ = f4(pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(7), b: 7, c: D(17) }));
    show!("f4"); let _ = f4(P { c: D(6), b: 2u8, a: D(0) });
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

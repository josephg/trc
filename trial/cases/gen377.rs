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
fn f0(a0: u8, a1: D) -> P {
    (if true { let v2 = |v1: u8| { show!(true); v1 }; let _ = v2(1u8); let _ = v2(1); P { a: D(4), b: 4, c: D(14) } } else { let _ = (3u8, D(7)); let mut v3: &'static str = "x"; P { a: D(0), b: 0, c: D(10) } })
}
fn f1(a0: Vec<i32>) -> E {
    app(|_| E::B(5u8, true), 3u8)
}
fn f2(a0: Vec<usize>) -> (D, D) {
    ((P { a: D(0), b: 0, c: D(10) }).c, (match Some((1, D(5))) { Some(v8) => D(3), None => D(8) }))
}
fn f3(a0: D, a1: Vec<E>, a2: i32) -> &'static str {
    show!(pick(app(|_| ((8usize) < (5usize)), 6u8), ((0usize + 6usize) % 60), ((app(|_| 5usize, 7u8)) * 6usize % 20)));
    p("x")
}
fn f4(a0: Option<E>) -> Option<i32> {
    if (false || false) { return once(|| Some(2)); }
    (Some(6u8)).map(|v15| 5)
}
fn f5() -> D {
    let v18 = |v17: u8| { E::C }; let _ = v18(5u8); let _ = v18(6);
    D(2)
}
fn main() {
    show!("f0"); let _ = f0((match None::<usize> { Some(v4) => 2u8, None => 8u8 }), D(6));
    show!("f0"); let _ = f0(pick(true, 5u8, 1u8), D(1));
    show!("f0"); let _ = f0(((2u8 + 0u8) % 60), D(1));
    show!("f0"); let _ = f0(({ show!(0); 7u8 }), D(8));
    show!("f1"); let _ = f1(({ let mut v5: Vec<i32> = Vec::new(); v5.push(5); v5 }));
    show!("f1"); let _ = f1(({ let mut v6: Vec<i32> = Vec::new(); v6.push(1); v6 }));
    show!("f1"); let _ = f1(({ let mut v7: Vec<i32> = Vec::new(); v7.push(3); v7 }));
    show!("f1"); let _ = f1(app(|_| Vec::<i32>::new(), 6u8));
    show!("f2"); let _ = f2((if false { let mut v9: bool = true; if false { let v11 = |v10: u8| { let _ = D(8); E::B(7, true) }; let _ = v11(5u8); let _ = v11(6); } else { let v12: Option<&'static str> = Some(""); } Vec::<usize>::new() } else { Vec::<usize>::new() }));
    show!("f2"); let _ = f2(Vec::<usize>::new());
    show!("f2"); let _ = f2(Vec::<usize>::new());
    show!("f2"); let _ = f2(({ let mut v13: Vec<usize> = Vec::new(); v13.push(2usize); v13 }));
    show!("f3"); let _ = f3(({ D(2) }), ({ let mut v14: Vec<E> = Vec::new(); v14.push(E::B(4, false)); v14 }), 5);
    show!("f3"); let _ = f3(D(1), (if true { let _ = D(4); Vec::<E>::new() } else { Vec::<E>::new() }), 5);
    show!("f3"); let _ = f3(mk(2u8), (if true { Vec::<E>::new() } else { Vec::<E>::new() }), 2);
    show!("f3"); let _ = f3(pick(true, D(2), D(7)), Vec::<E>::new(), 4);
    show!("f4"); let _ = f4(Some(E::A(D(3))));
    show!("f4"); let _ = f4(Some(E::A(D(6))));
    show!("f4"); let _ = f4(Some(E::A(D(0))));
    show!("f4"); let _ = f4((match Some(6usize) { Some(v16) => Some(E::C), None => Some(E::B(7, true)) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

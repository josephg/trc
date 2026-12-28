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
fn f0(a0: (&'static str, P), a1: i32, a2: D) -> D {
    a2
}
fn f1(a0: (bool, &'static str), a1: u8) -> Option<bool> {
    let mut v5: usize = 0usize;
    let v7 = |v6: u8| { let mut v8: u8 = (if ({ let _ = E::B(((a1 + v6) % 60), (false && false)); let _ = D(3); true }) { 1u8 } else { v6 }); D(7) }; let _ = v7(4u8); let _ = v7(1);
    Some(true)
}
fn f2(a0: i32, a1: Vec<P>, a2: Option<u8>) -> usize {
    7usize
}
fn f3(a0: D, a1: E) -> (i32, D) {
    ({ for v12 in 0..4u8 { let mut v13: D = D(1);
    show!(6u8); } (8, D(6)) })
}
fn f4() -> D {
    let _ = ({ once(|| (match E::A(D(0)) { E::A(v18) => Some("x"), E::B(v19, v20) if v20 => None::<&'static str>, _ => Some("yy") })) });
    let v22: D = D((match None::<D> { Some(v21) => ((7u8) * 8u8 % 20), None => once(|| 2u8) }));
    v22
}
fn f5() -> Option<usize> {
    for v23 in 0..4u8 { let _ = (p("yy"), (6 == 5));
    show!(3usize); }
    Some(2usize)
}
fn main() {
    show!("f0"); let _ = f0(("x", P { a: D(1), b: 1, c: D(11) }), 1, D(3));
    show!("f0"); let _ = f0(once(|| ("x", P { a: D(0), b: 0, c: D(10) })), (match None::<u8> { Some(v1) => 1, None => 0 }), D(1));
    show!("f0"); let _ = f0((match E::B(1, false) { E::A(v2) => ("x", P { a: D(3), b: 3, c: D(13) }), E::B(v3, v4) if v4 => ("x", P { a: D(8), b: 8, c: D(18) }), _ => ("x", P { a: D(1), b: 1, c: D(11) }) }), 2, D(1));
    show!("f0"); let _ = f0(("x", P { a: D(5), b: 5, c: D(15) }), 3, D(8));
    show!("f1"); let _ = f1(({ (true, "") }), (if true { let mut v9: bool = false; 4u8 } else { 7u8 }));
    show!("f1"); let _ = f1((true, ""), 2u8);
    show!("f1"); let _ = f1((false, ""), 5u8);
    show!("f1"); let _ = f1((true, "yy"), 2u8);
    show!("f2"); let _ = f2(pick(false, 0, 3), Vec::<P>::new(), None::<u8>);
    show!("f2"); let _ = f2(pick(false, 4, 0), Vec::<P>::new(), Some(6u8));
    show!("f2"); let _ = f2(7, ({ let mut v10: Vec<P> = Vec::new(); v10.push(P { a: D(5), b: 5, c: D(15) }); v10 }), Some(3u8));
    show!("f2"); let _ = f2((if true { show!(7u8); 0 } else { let mut v11: E = E::C; 7 }), Vec::<P>::new(), None::<u8>);
    show!("f3"); let _ = f3(mk(2u8), E::C);
    show!("f3"); let _ = f3((P { a: D(6), b: 6, c: D(16) }).c, E::B(7u8, true));
    show!("f3"); let _ = f3(f0(("x", P { a: D(3), b: 3, c: D(13) }), 6, D(1)), E::A(D(0)));
    show!("f3"); let _ = f3(mk(3u8), (if true { if true { show!(5usize);
    let v15 = |v14: u8| { let mut v16: i32 = 2; (8u8, D(0)) }; let _ = v15(5u8); let _ = v15(4); } let v17: E = E::C; E::C } else { E::B(7, true) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

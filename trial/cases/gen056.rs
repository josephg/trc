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
fn f0(a0: (usize, D)) -> bool {
    pick(false, false, false)
}
fn f1(a0: usize, a1: D) -> E {
    (match E::B(3u8, true) { E::A(v1) => E::C, E::B(v2, v3) if v3 => E::B(7, true), _ => E::B(4, false) })
}
fn f2() -> u8 {
    let mut v5: bool = (match pick(({ show!(pick(((pick(false, true, false)) && true), true, false)); true }), Some(P { a: D(4), b: 4, c: D(14) }), None::<P>) { Some(v4) => false, None => true });
    1u8
}
fn f3(a0: u8, a1: E, a2: D) -> &'static str {
    let v7 = |v6: u8| { app(|_| (match Some(Some(D(3))) { Some(v8) => "x", None => "" }), 1u8) }; let _ = v7(8u8); let _ = v7(4);
    if true { return "yy"; }
    show!((once(|| once(|| P { a: D(3), b: 3, c: D(13) }))).b);
    p("x")
}
fn f4() -> Option<&'static str> {
    (match Some(Vec::<E>::new()) { Some(v9) => None::<&'static str>, None => Some("x") })
}
fn f5(a0: (bool, &'static str)) -> i32 {
    let v21: u8 = p((if ({ true }) { let v11 = |v10: u8| { Some(v10) }; let _ = v11(6u8); let _ = v11(3); (P { a: D(4), b: 4, c: D(14) }).b } else { let mut v15: (E, &'static str) = (E::B(((3u8 + 4u8) % 60), true), (match E::A(D(6)) { E::A(v12) => (if false { "" } else { "" }), E::B(v13, v14) if v14 => p("x"), _ => f3(5u8, E::C, D(0)) })); for v16 in 0..2u8 { let mut v17: u8 = v16;
    let v19 = |v18: u8| { let _ = ({ let mut v20: Vec<bool> = Vec::new(); v20.push(pick(false, true, false)); v20 }); D(5) }; let _ = v19(2u8); let _ = v19(1); } 8u8 }));
    4
}
fn main() {
    show!("f0"); let _ = f0((5usize, D(6)));
    show!("f0"); let _ = f0((7usize, D(1)));
    show!("f0"); let _ = f0(pick(false, (4usize, D(3)), (8usize, D(5))));
    show!("f0"); let _ = f0((7usize, D(7)));
    show!("f1"); let _ = f1(((5usize + 6usize) % 60), D(1));
    show!("f1"); let _ = f1(((3usize + 2usize) % 60), D(4));
    show!("f1"); let _ = f1(7usize, (P { a: D(0), b: 0, c: D(10) }).a);
    show!("f1"); let _ = f1(once(|| 4usize), D(8u8));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(pick(true, 7u8, 4u8), E::B(7, true), D(1));
    show!("f3"); let _ = f3((P { a: D(3), b: 3, c: D(13) }).b, f1(8usize, D(8)), D(2));
    show!("f3"); let _ = f3(((5u8 + 1u8) % 60), E::C, D(3));
    show!("f3"); let _ = f3(p(2u8), app(|_| E::B(7, true), 8u8), D(1));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { let v23 = |v22: u8| { D(8) }; let _ = v23(5u8); let _ = v23(3); let _ = E::C; (false, "") } else { let v24: E = E::B(4, false); (false, "") }));
    show!("f5"); let _ = f5(once(|| (true, "yy")));
    show!("f5"); let _ = f5((true, ""));
    show!("f5"); let _ = f5((true, "yy"));
}

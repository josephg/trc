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
fn f0(a0: (i32, i32), a1: (E, usize)) -> E {
    E::B(p(5u8), ((7usize) < (2usize)))
}
fn f1(a0: bool, a1: &'static str, a2: D) -> D {
    let mut v4: &'static str = a1;
    show!(8u8);
    ({ a2 })
}
fn f2(a0: i32, a1: &'static str) -> usize {
    let _ = Some((match E::B(7, true) { E::A(v5) => P { a: D(0), b: 0, c: D(10) }, E::B(v6, v7) if v7 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(1), b: 1, c: D(11) } }).b);
    2usize
}
fn f3(a0: bool) -> Option<E> {
    if (a0 && (if a0 { let v14: i32 = ((((8u8) as i32) + (match (if true { show!(app(|_| a0, 7u8)); show!(f2(((pick(true, 6u8, 6u8)) as i32), (match E::A(D(6)) { E::A(v8) => "yy", E::B(v9, v10) if v10 => "x", _ => "x" }))); Some(6u8) } else { let _ = app(|_| ((if a0 { if a0 { let v11: usize = 0usize;
    show!("x"); } else { show!(6); } 8u8 } else { 3u8 }), a0), 0u8); let mut v12: u8 = 4u8; Some(1u8) }) { Some(v13) => 0, None => 4 })) % 60); a0 } else { let _ = (8usize, D(8)); false })) { let v16 = |v15: u8| { let _ = Some(8usize); show!(5u8); true }; let _ = v16(0u8); let _ = v16(0);
    if let Some(v17) = Some(E::C) { if false { let v18: D = D(6); } else { if true { return Some(E::B(7, true)); } }
    let v19: Option<i32> = Some(1); } } else { if true { return None::<E>; } }
    Some(E::A(D(6)))
}
fn f4(a0: i32) -> usize {
    f2(0, "")
}
fn f5() -> bool {
    if app(|_| ({ false }), 6u8) { if (2 == 3) { return true; } } else { if true { let mut v23: u8 = 7u8; } else { let _ = Vec::<&'static str>::new(); } }
    false
}
fn main() {
    show!("f0"); let _ = f0((if true { (3, 7) } else { (2, 8) }), (E::C, 2usize));
    show!("f0"); let _ = f0((6, 6), (E::B(4, false), 8usize));
    show!("f0"); let _ = f0((7, 4), (E::A(D(3)), 0usize));
    show!("f0"); let _ = f0((if true { let v2 = |v1: u8| { show!(true); show!(5usize); 4 }; let _ = v2(4u8); let _ = v2(4); (3, 0) } else { for v3 in 0..4u8 { let _ = (D(0), 0u8);
    let _ = (6u8, P { a: D(8), b: 8, c: D(18) }); } show!("yy"); (6, 6) }), (E::A(D(3)), 6usize));
    show!("f1"); let _ = f1(true, "x", D(7));
    show!("f1"); let _ = f1(({ let _ = Vec::<u8>::new(); true }), "yy", D(1));
    show!("f1"); let _ = f1(true, "x", D(7));
    show!("f1"); let _ = f1(((7u8) == (1u8)), "yy", D(0));
    show!("f2"); let _ = f2(((5u8) as i32), (if true { "yy" } else { show!(7u8); "yy" }));
    show!("f2"); let _ = f2(((2u8) as i32), p(""));
    show!("f2"); let _ = f2((if true { 7 } else { 6 }), "x");
    show!("f2"); let _ = f2(pick(true, 4, 7), "yy");
    show!("f3"); let _ = f3(pick(true, false, true));
    show!("f3"); let _ = f3(((6u8) == (5u8)));
    show!("f3"); let _ = f3(pick(false, false, false));
    show!("f3"); let _ = f3((5 < 1));
    show!("f4"); let _ = f4(1);
    show!("f4"); let _ = f4(3);
    show!("f4"); let _ = f4(((5u8) as i32));
    show!("f4"); let _ = f4((match E::C { E::A(v20) => 2, E::B(v21, v22) if v22 => 7, _ => 0 }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

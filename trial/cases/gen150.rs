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
fn f0() -> &'static str {
    p("x")
}
fn f1(a0: (P, bool)) -> &'static str {
    pick((3 == 4), "x", "x")
}
fn f2(a0: Vec<u8>, a1: bool) -> (i32, &'static str) {
    once(|| ({ (3, "") }))
}
fn f3(a0: D, a1: (u8, D)) -> &'static str {
    for v3 in 0..2u8 { let _ = (if ((1 as usize) == ({ let _ = D(p(5u8)); for v4 in 0..3u8 { let mut v5: i32 = 8;
    if false { let v7 = |v6: u8| { 8u8 }; let _ = v7(6u8); let _ = v7(6);
    let _ = None::<D>; } } 2usize })) { let mut v8: D = D(4); None::<E> } else { Some(E::C) }); }
    "yy"
}
fn f4(a0: D, a1: Vec<&'static str>, a2: Option<&'static str>) -> D {
    ({ if ((0usize) == (3usize)) { return a0; } let v14 = |v13: u8| { 3u8 }; let _ = v14(2u8); let _ = v14(0); D(0) })
}
fn f5(a0: Vec<u8>, a1: Vec<i32>) -> P {
    let mut v17: D = f4(once(|| f4(D(5), Vec::<&'static str>::new(), None::<&'static str>)), Vec::<&'static str>::new(), Some("yy"));
    P { a: D(1), b: 1, c: D(11) }
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((P { a: D(7), b: 7, c: D(17) }, true));
    show!("f1"); let _ = f1((P { a: D(4), b: 4, c: D(14) }, false));
    show!("f1"); let _ = f1(app(|_| (P { a: D(8), b: 8, c: D(18) }, true), 4u8));
    show!("f1"); let _ = f1((P { a: D(0), b: 0, c: D(10) }, false));
    show!("f2"); let _ = f2(app(|_| Vec::<u8>::new(), 2u8), ((8u8) == (4u8)));
    show!("f2"); let _ = f2(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), true);
    show!("f2"); let _ = f2((match None::<usize> { Some(v1) => Vec::<u8>::new(), None => Vec::<u8>::new() }), false);
    show!("f2"); let _ = f2(({ let mut v2: Vec<u8> = Vec::new(); v2.push(4u8); v2 }), false);
    show!("f3"); let _ = f3(mk(4u8), (if false { let _ = (true, D(0)); let v9: u8 = 8u8; (6u8, D(7)) } else { let mut v10: Vec<(D, u8)> = Vec::<(D, u8)>::new(); let mut v11: E = E::A(D(0)); (6u8, D(8)) }));
    show!("f3"); let _ = f3(D(3), (if true { if false { let _ = ("yy", 6usize); } else {  } let mut v12: D = D(2); (5u8, D(4)) } else { (2u8, D(3)) }));
    show!("f3"); let _ = f3(pick(true, D(1), D(0)), (0u8, D(3)));
    show!("f3"); let _ = f3(mk(2u8), (4u8, D(6)));
    show!("f4"); let _ = f4(pick(true, D(5), D(2)), Vec::<&'static str>::new(), Some("x"));
    show!("f4"); let _ = f4(pick(false, D(0), D(0)), Vec::<&'static str>::new(), Some("x"));
    show!("f4"); let _ = f4(D(2u8), ({ let mut v15: Vec<&'static str> = Vec::new(); v15.push("x"); v15 }), Some(""));
    show!("f4"); let _ = f4(D(3u8), ({ let mut v16: Vec<&'static str> = Vec::new(); v16.push("yy"); v16 }), Some("yy"));
    show!("f5"); let _ = f5(({ let mut v18: Vec<u8> = Vec::new(); v18.push(4u8); v18 }), ({ let mut v19: Vec<i32> = Vec::new(); v19.push(2); v19 }));
    show!("f5"); let _ = f5(({ let mut v20: Vec<u8> = Vec::new(); v20.push(8u8); v20 }), ({ show!(""); Vec::<i32>::new() }));
    show!("f5"); let _ = f5(({ let mut v21: Vec<u8> = Vec::new(); v21.push(3u8); v21 }), (match E::B(1, false) { E::A(v22) => Vec::<i32>::new(), E::B(v23, v24) if v24 => Vec::<i32>::new(), _ => Vec::<i32>::new() }));
    show!("f5"); let _ = f5((if true { let _ = Some(7u8); Vec::<u8>::new() } else { Vec::<u8>::new() }), Vec::<i32>::new());
}

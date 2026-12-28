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
fn f0(a0: &'static str, a1: (D, D), a2: D) -> P {
    let v6: E = ({ if false { for v1 in 0..3u8 { let _ = Vec::<D>::new();
if false { break }     let _ = D(3); }
    if false { for v2 in 0..2u8 { let _ = P { a: D(1), b: 1, c: D(11) };
    if false { let mut v3: u8 = 1u8; } }
    let v5 = |v4: u8| { 8u8 }; let _ = v5(4u8); let _ = v5(6); } } else {  } let _ = (3u8, 2); E::A(D(6)) });
    P { a: D(0), b: 0, c: D(10) }
}
fn f1(a0: usize, a1: E, a2: D) -> D {
    a2
}
fn f2() -> Option<u8> {
    let v16: u8 = 4u8;
    for v17 in 0..4u8 { let v19: i32 = ((8 + (match Some(D(5)) { Some(v18) => 1, None => 7 })) % 60);
if false { continue }     let v21 = |v20: u8| { true }; let _ = v21(6u8); let _ = v21(2); }
    Some(8u8)
}
fn f3() -> usize {
    (if once(|| false) { let _ = Vec::<&'static str>::new(); 5usize } else { 7usize })
}
fn f4() -> u8 {
    if (if false { let _ = Vec::<&'static str>::new(); true } else { let v22: D = D(4); true }) { return 7u8; }
    7u8
}
fn f5(a0: P) -> u8 {
    if ((8u8) < (1u8)) { return (if true { 7u8 } else { let mut v23: Vec<i32> = Vec::<i32>::new(); 3u8 }); }
    7u8
}
fn main() {
    show!("f0"); let _ = f0(p("yy"), (D(6), D(5)), D(4));
    show!("f0"); let _ = f0(p(""), (D(7), D(2)), D(5));
    show!("f0"); let _ = f0((if false { "yy" } else { show!(3u8); "x" }), (D(2), D(1)), D(2));
    show!("f0"); let _ = f0(p("x"), (match E::A(D(6)) { E::A(v7) => (D(7), D(4)), E::B(v8, v9) if v9 => (D(6), D(8)), _ => (D(1), D(2)) }), D(3));
    show!("f1"); let _ = f1(({ let mut v10: D = D(6); let v11: &'static str = "yy"; 4usize }), E::A(D(3)), D(8));
    show!("f1"); let _ = f1((if true { 5usize } else { show!(3); if true { let v12: u8 = 8u8;
    if true { show!(6u8);
    let _ = D(0); } else { for v13 in 0..2u8 { let mut v14: Vec<(bool, i32)> = Vec::<(bool, i32)>::new();
if true { continue }     let v15: Option<(u8, bool)> = None::<(u8, bool)>; } } } 7usize }), E::C, D(4));
    show!("f1"); let _ = f1(((0u8) as usize), ({ E::C }), D(2));
    show!("f1"); let _ = f1(({ 3usize }), (if true { show!(2usize); E::C } else { E::A(D(3)) }), D(2));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(3), b: 3, c: D(13) }));
    show!("f5"); let _ = f5(({ P { a: D(5), b: 5, c: D(15) } }));
    show!("f5"); let _ = f5((match None::<P> { Some(v24) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(6), b: 6, c: D(16) } }));
    show!("f5"); let _ = f5(P { c: D(2), b: 6u8, a: D(3) });
}

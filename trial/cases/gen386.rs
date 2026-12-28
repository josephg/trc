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
fn f0(a0: D, a1: E) -> bool {
    let v2 = |v1: u8| { p((if true { show!(({ let mut v3: Option<Vec<D>> = Some(Vec::<D>::new()); let _ = D(6); 1usize })); 0usize } else { let v4: Vec<u8> = Vec::<u8>::new(); let _ = E::C; 0usize })) }; let _ = v2(2u8); let _ = v2(5);
    true
}
fn f1() -> P {
    let v7 = |v6: u8| { if !true { if true { let mut v8: u8 = 6u8; } else { let _ = E::B(7, true); } } let v9: bool = true; Some(1u8) }; let _ = v7(6u8); let _ = v7(0);
    P { a: D(3), b: 3, c: D(13) }
}
fn f2(a0: Vec<usize>) -> Option<u8> {
    if pick((3 == 7), pick(true, true, true), ((7u8) < (3u8))) { let v10: P = P { a: D(5), b: 5, c: D(15) };
    let _ = ("yy", "yy"); } else { if let Some(v11) = None::<&'static str> { let v12: Vec<Option<P>> = Vec::<Option<P>>::new(); } }
    Some(4u8)
}
fn f3(a0: Vec<D>, a1: D) -> u8 {
    risk(2u8)
}
fn f4(a0: P) -> E {
    let mut v18: D = mk(({ let mut v17: &'static str = app(|_| pick(false, "", "yy"), 1u8); f3(Vec::<D>::new(), D(5)) }));
    E::A(v18)
}
fn f5(a0: Vec<i32>) -> P {
    if (true && true) { return (match E::B(7, true) { E::A(v26) => P { a: D(1), b: 1, c: D(11) }, E::B(v27, v28) if v28 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(6), b: 6, c: D(16) } }); }
    let _ = ({ show!(5); let mut v29: i32 = 5; P { a: D(1), b: 1, c: D(11) } }).a;
    P { a: D(3), b: 3, c: D(13) }
}
fn main() {
    show!("f0"); let _ = f0(({ D(2) }), E::B(5u8, true));
    show!("f0"); let _ = f0((match Some(E::B(7, true)) { Some(v5) => D(6), None => D(8) }), E::B(7, true));
    show!("f0"); let _ = f0(mk(8u8), E::A(D(0)));
    show!("f0"); let _ = f0(mk(1u8), E::B(4, false));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(true, Vec::<usize>::new(), Vec::<usize>::new()));
    show!("f2"); let _ = f2(Vec::<usize>::new());
    show!("f2"); let _ = f2(pick(true, Vec::<usize>::new(), Vec::<usize>::new()));
    show!("f2"); let _ = f2(({ let mut v13: Vec<usize> = Vec::new(); v13.push(4usize); v13 }));
    show!("f3"); let _ = f3(Vec::<D>::new(), mk(6u8));
    show!("f3"); let _ = f3(({ let mut v14: Vec<D> = Vec::new(); v14.push(D(3)); v14 }), D(8u8));
    show!("f3"); let _ = f3((match Some("") { Some(v15) => Vec::<D>::new(), None => Vec::<D>::new() }), D(8));
    show!("f3"); let _ = f3((match Some(D(0)) { Some(v16) => Vec::<D>::new(), None => Vec::<D>::new() }), D(3));
    show!("f4"); let _ = f4((match E::B(7, true) { E::A(v19) => P { a: D(7), b: 7, c: D(17) }, E::B(v20, v21) if v21 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(3), b: 3, c: D(13) } }));
    show!("f4"); let _ = f4((if true { let v23 = |v22: u8| { P { a: D(3), b: 3, c: D(13) } }; let _ = v23(6u8); let _ = v23(5); let mut v24: &'static str = "x"; P { a: D(1), b: 1, c: D(11) } } else { let mut v25: P = P { a: D(6), b: 6, c: D(16) }; P { a: D(2), b: 2, c: D(12) } }));
    show!("f4"); let _ = f4(pick(false, P { a: D(8), b: 8, c: D(18) }, P { a: D(7), b: 7, c: D(17) }));
    show!("f4"); let _ = f4(P { c: D(0), b: 6u8, a: D(0) });
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v30) => Vec::<i32>::new(), E::B(v31, v32) if v32 => Vec::<i32>::new(), _ => Vec::<i32>::new() }));
    show!("f5"); let _ = f5(Vec::<i32>::new());
    show!("f5"); let _ = f5(({ let mut v33: Vec<i32> = Vec::new(); v33.push(3); v33 }));
    show!("f5"); let _ = f5(({ let mut v34: Vec<i32> = Vec::new(); v34.push(4); v34 }));
}

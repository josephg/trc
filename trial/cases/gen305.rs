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
fn f0() -> D {
    if app(|_| false, 3u8) { return (P { a: D(0), b: 0, c: D(10) }).a; }
    let v3: u8 = (match app(|_| Some(E::C), 5u8) { Some(v1) => (if true { None::<D> } else { show!(0u8); let mut v2: usize = 4usize; None::<D> }).more(), None => 7u8 });
    D(5)
}
fn f1() -> Option<u8> {
    if (((Some(true))?) || (if true { show!((match E::B(once(|| 0u8), (false && false)) { E::A(v4) => p(""), E::B(v5, v6) if v6 => (match None::<Option<D>> { Some(v7) => "", None => "" }), _ => p("x") })); true } else { let mut v14: usize = (match E::A(D(0)) { E::A(v8) => (match E::A(D(0)) { E::A(v11) => 5usize, E::B(v12, v13) if v13 => 5usize, _ => 8usize }), E::B(v9, v10) if v10 => (8 as usize), _ => pick(false, 5usize, 8usize) }); let mut v15: i32 = p(((pick(true, v14, 7usize)) as i32)); true })) { let _ = Some(D(5));
    let mut v16: &'static str = ""; } else {  }
    None::<u8>
}
fn f2(a0: E, a1: Option<u8>) -> D {
    pick((match None::<D> { Some(v17) => true, None => true }), D(1), D(8))
}
fn f3(a0: Option<i32>) -> Vec<&'static str> {
    let v24: Vec<Vec<u8>> = ({ let mut v23: Vec<Vec<u8>> = Vec::new(); v23.push(Vec::<u8>::new()); v23 });
    ({ let v26 = |v25: u8| { let mut v27: E = E::C; 5 }; let _ = v26(3u8); let _ = v26(6); Vec::<&'static str>::new() })
}
fn f4(a0: E) -> bool {
    (if once(|| false) { let mut v29: i32 = 0; true } else { let mut v30: D = D(6); if let Some(v31) = Some(4) { if false { let v32: bool = false;
    let mut v33: u8 = 2u8; }
    let _ = a0; } true })
}
fn f5() -> P {
    for v37 in 0..3u8 { show!((P { c: D(0), b: v37, a: D(6) }).b);
    show!(false); }
    P { a: D(3), b: 3, c: D(13) }
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(E::A(D(4)), (match Some(D(5)) { Some(v18) => Some(1u8), None => Some(0u8) }));
    show!("f2"); let _ = f2(E::B(4, false), once(|| Some(1u8)));
    show!("f2"); let _ = f2(({ let _ = P { a: D(3), b: 3, c: D(13) }; let mut v19: u8 = 4u8; E::A(D(3)) }), None::<u8>);
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v20) => E::B(7, true), E::B(v21, v22) if v22 => E::B(7, true), _ => E::B(1, false) }), None::<u8>);
    show!("f3"); let _ = f3(Some(3));
    show!("f3"); let _ = f3(Some(3));
    show!("f3"); let _ = f3((match Some((D(4), 4u8)) { Some(v28) => Some(2), None => Some(5) }));
    show!("f3"); let _ = f3((if false { None::<i32> } else { show!(false); None::<i32> }));
    show!("f4"); let _ = f4(E::A(D(3)));
    show!("f4"); let _ = f4((if true { show!(true); for v34 in 0..2u8 { let mut v35: D = D(3);
    let _ = E::A(D(6)); } E::A(D(6)) } else { if false { let mut v36: (bool, bool) = (true, true); } E::C }));
    show!("f4"); let _ = f4(E::C);
    show!("f4"); let _ = f4(E::A(D(8)));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

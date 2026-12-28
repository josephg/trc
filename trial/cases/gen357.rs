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
fn f0() -> Vec<bool> {
    let mut v3: u8 = once(|| ({ show!((match Some(D(3)) { Some(v1) => (match Some("") { Some(v2) => "", None => "" }), None => "yy" }).len()); 7u8 }));
    ({ let mut v4: Vec<bool> = Vec::new(); v4.push(true); v4 })
}
fn f1(a0: Option<P>, a1: bool) -> i32 {
    (({ let mut v5: Option<u8> = Some(6u8); 4u8 }) as i32)
}
fn f2() -> i32 {
    ({ let mut v6: i32 = 8; 3 })
}
fn f3() -> D {
    let v15: u8 = (match (match E::B(4u8, false) { E::A(v7) => Some(Some(7)), E::B(v8, v9) if v9 => None::<Option<i32>>, _ => (if false { let mut v11: Vec<i32> = ({ let mut v10: Vec<i32> = Vec::new(); v10.push(5); v10 }); let v13 = |v12: u8| { D(5) }; let _ = v13(4u8); let _ = v13(1); Some(Some(1)) } else { let _ = E::C; Some(Some(8)) }) }) { Some(v14) => 6u8, None => 5u8 });
    D(0)
}
fn f4(a0: i32, a1: u8, a2: &'static str) -> Vec<i32> {
    let v20: u8 = pick((match E::A(D(3)) { E::A(v16) => ((0u8) < a1), E::B(v17, v18) if v18 => v18, _ => !false }), a1, (match Some(None::<E>) { Some(v19) => 5u8, None => 8u8 }));
    Vec::<i32>::new()
}
fn f5(a0: &'static str) -> u8 {
    let mut v28: (bool, u8) = ((match Some(P { a: D(0), b: 0, c: D(10) }) { Some(v24) => true, None => true }), (match E::B(7, true) { E::A(v25) => 6u8, E::B(v26, v27) if v27 => 0u8, _ => 5u8 }));
    let mut v30: bool = (if pick(false, true, false) { let v29: D = D(6); true } else { true });
    3u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(Some(P { a: D(8), b: 8, c: D(18) }), pick(false, true, false));
    show!("f1"); let _ = f1(Some(P { a: D(3), b: 3, c: D(13) }), (false && true));
    show!("f1"); let _ = f1(Some(P { a: D(2), b: 2, c: D(12) }), app(|_| true, 4u8));
    show!("f1"); let _ = f1(pick(true, Some(P { a: D(0), b: 0, c: D(10) }), Some(P { a: D(3), b: 3, c: D(13) })), false);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match Some(7usize) { Some(v21) => 5, None => 3 }), 5u8, "");
    show!("f4"); let _ = f4(app(|_| 6, 6u8), (D(0)).get(), "x");
    show!("f4"); let _ = f4(((5usize) as i32), (match Some(None::<&'static str>) { Some(v22) => 0u8, None => 1u8 }), "");
    show!("f4"); let _ = f4(2, (if true { if true { let mut v23: usize = 3usize;
    let _ = D(0); } else {  } 1u8 } else { let _ = D(3); 2u8 }), "");
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5(app(|_| "yy", 4u8));
    show!("f5"); let _ = f5("yy");
    show!("f5"); let _ = f5("");
}

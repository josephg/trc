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
fn f0() -> Option<E> {
    let mut v5: Vec<bool> = ({ let mut v1: Vec<bool> = Vec::new(); v1.push(((pick(false, true, false)) && (match E::B(7, true) { E::A(v2) => true, E::B(v3, v4) if v4 => false, _ => false }))); v1 });
    let mut v8: &'static str = (pick((match Some(true) { Some(v6) => true, None => true }), app(|_| Some("yy"), 0u8), (Some(1u8)).map(|v7| "yy")))?;
    let _ = ((if pick(false, true, true) { let _ = None::<E>; let v9: bool = true; 6usize } else { 1usize }), true);
    Some(E::C)
}
fn f1(a0: bool, a1: usize) -> E {
    if let Some(v10) = pick(({ a0 }), Some(false), None::<bool>) { let v12 = |v11: u8| { if a0 { for v13 in 0..3u8 { show!(v13);
if v10 { break } }
    let mut v14: &'static str = "x"; } else { let v16 = |v15: u8| { Vec::<&'static str>::new() }; let _ = v16(5u8); let _ = v16(7); } Vec::<&'static str>::new() }; let _ = v12(3u8); let _ = v12(4); }
    E::A(D(3))
}
fn f2(a0: &'static str, a1: bool) -> E {
    let _ = (match f1(a1, pick(false, 5usize, 6usize)) { E::A(v21) => v21, E::B(v22, v23) if v23 => (P { c: D(6), b: 1u8, a: D(3) }).a, _ => pick(((6u8) == (4u8)), D(4), D(2)) });
    E::B(1, false)
}
fn f3(a0: D) -> i32 {
    if pick(true, true, true) { return 5; }
    8
}
fn f4(a0: (i32, u8)) -> u8 {
    (if (match E::A(D(3)) { E::A(v33) => true, E::B(v34, v35) if v35 => true, _ => false }) { 6u8 } else { 1u8 })
}
fn f5() -> &'static str {
    (match Some("") { Some(v36) => "", None => "" })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match None::<u8> { Some(v17) => false, None => false }), 4usize);
    show!("f1"); let _ = f1(true, p(4usize));
    show!("f1"); let _ = f1(({ let mut v18: Option<&'static str> = Some("yy"); let v20 = |v19: u8| { 7u8 }; let _ = v20(4u8); let _ = v20(5); false }), 2usize);
    show!("f1"); let _ = f1(((1usize) == (2usize)), 7usize);
    show!("f2"); let _ = f2("x", !true);
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v24) => "x", E::B(v25, v26) if v26 => "", _ => "yy" }), true);
    show!("f2"); let _ = f2(pick(true, "x", ""), false);
    show!("f2"); let _ = f2(p(""), ((7u8) == (3u8)));
    show!("f3"); let _ = f3(D(1u8));
    show!("f3"); let _ = f3((match E::C { E::A(v27) => D(7), E::B(v28, v29) if v29 => D(4), _ => D(8) }));
    show!("f3"); let _ = f3((match E::C { E::A(v30) => D(1), E::B(v31, v32) if v32 => D(4), _ => D(0) }));
    show!("f3"); let _ = f3((P { a: D(0), b: 0, c: D(10) }).c);
    show!("f4"); let _ = f4((0, 4u8));
    show!("f4"); let _ = f4((4, 3u8));
    show!("f4"); let _ = f4((5, 7u8));
    show!("f4"); let _ = f4((1, 8u8));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

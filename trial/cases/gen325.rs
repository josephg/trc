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
    if ((4usize) < (3usize)) { return p(""); }
    let _ = D(3u8);
    if once(|| (match E::C { E::A(v1) => false, E::B(v2, v3) if v3 => v3, _ => true })) { let v4: Vec<Vec<i32>> = Vec::<Vec<i32>>::new();
    for v5 in 0..2u8 { let mut v6: D = D(1);
if true { continue } } } else { let v7: D = D(4); }
    "x"
}
fn f1(a0: E, a1: (D, E)) -> (D, D) {
    (mk(8u8), D(0))
}
fn f2(a0: u8) -> u8 {
    for v8 in 0..3u8 { show!(p(""));
if (false && false) { continue }     if let Some(v10) = (match once(|| Some(6u8)) { Some(v9) => once(|| None::<u8>), None => Some(a0) }) { let _ = E::C;
    show!(true); } }
    4u8
}
fn f3(a0: D) -> i32 {
    let v18 = |v17: u8| { p(v17) }; let _ = v18(2u8); let _ = v18(6);
    (match pick(true, Some(P { a: D(8), b: 8, c: D(18) }), Some(P { a: D(2), b: 2, c: D(12) })) { Some(v19) => 3, None => 7 })
}
fn f4(a0: i32, a1: Option<&'static str>, a2: bool) -> &'static str {
    let mut v20: Option<P> = ({ Some(P { a: D(2), b: 2, c: D(12) }) });
    let v22 = |v21: u8| { let _ = D(((v21 + v21) % 60)); ((once(|| 5usize)) as i32) }; let _ = v22(2u8); let _ = v22(5);
    ""
}
fn f5() -> P {
    let _ = E::A((if (true && true) { let v34 = |v33: u8| { show!((if ({ (true || false) }) { p("") } else { p("x") })); (match app(|_| Some(2u8), 6u8) { Some(v35) => D(7), None => D(3) }) }; let _ = v34(3u8); let _ = v34(1); D(3) } else { let mut v36: Option<u8> = Some(6u8); D(7) }));
    P { a: D(4), b: 4, c: D(14) }
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(E::A(D(0)), (D(0), E::A(D(0))));
    show!("f1"); let _ = f1(({ E::C }), (D(6), E::B(1, false)));
    show!("f1"); let _ = f1(E::B(7u8, true), (D(4), E::B(4, false)));
    show!("f1"); let _ = f1(E::B(4, false), pick(false, (D(2), E::A(D(0))), (D(8), E::A(D(0)))));
    show!("f2"); let _ = f2(risk(3u8));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v11) => 1u8, E::B(v12, v13) if v13 => v12, _ => 7u8 }));
    show!("f2"); let _ = f2((match E::C { E::A(v14) => 3u8, E::B(v15, v16) if v16 => v15, _ => 0u8 }));
    show!("f2"); let _ = f2(3u8);
    show!("f3"); let _ = f3(mk(7u8));
    show!("f3"); let _ = f3(once(|| D(7)));
    show!("f3"); let _ = f3(mk(0u8));
    show!("f3"); let _ = f3(pick(false, D(5), D(5)));
    show!("f4"); let _ = f4(((1 + 1) % 60), None::<&'static str>, true);
    show!("f4"); let _ = f4((if true { let mut v23: Vec<u8> = Vec::<u8>::new(); let v25 = |v24: u8| { for v26 in 0..4u8 { if true { let _ = E::C; } else { let _ = P { a: D(4), b: 4, c: D(14) }; }
if false { break }     if true { let v27: (D, D) = (D(4), D(0));
    let v29 = |v28: u8| { let _ = Some(6u8); D(3) }; let _ = v29(3u8); let _ = v29(2); } else {  } } if true { let v30: i32 = 8;
    let v31: (D, Option<bool>) = (D(3), Some(true)); } else { let mut v32: bool = false; } 7u8 }; let _ = v25(1u8); let _ = v25(1); 3 } else { 4 }), Some(""), true);
    show!("f4"); let _ = f4(((4 + 3) % 60), Some("x"), false);
    show!("f4"); let _ = f4(((3usize) as i32), pick(false, Some(""), Some("yy")), true);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

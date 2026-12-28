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
fn f0() -> (u8, D) {
    let v15: D = pick((match (match E::A(D(0)) { E::A(v1) => E::B(7, true), E::B(v2, v3) if v3 => E::B(1, false), _ => E::A(D(0)) }) { E::A(v4) => app(|_| false, 5u8), E::B(v5, v6) if v6 => (if v6 { for v7 in 0..2u8 { let mut v14: &'static str = (match (if false { let _ = D(8); let _ = P { a: D(2), b: 2, c: D(12) }; E::C } else { for v8 in 0..4u8 { if true { continue }     for v9 in 0..4u8 { let v10: bool = v6;
    let _ = Some(6u8); } } E::A(D(0)) }) { E::A(v11) => "x", E::B(v12, v13) if v13 => "x", _ => "" }); } true } else { show!(v5); v6 }), _ => false }), D(1), D(4));
    (6u8, D(4))
}
fn f1(a0: Option<E>) -> Vec<u8> {
    let mut v16: E = E::A(app(|_| D(7), 7u8));
    show!(p("x"));
    v16 = v16;
    let mut v17: (&'static str, Vec<i32>) = app(|_| (once(|| "x"), app(|_| Vec::<i32>::new(), 5u8)), 6u8);
    show!(({ p(4) }));
    (if ((2usize) < (3usize)) { show!(false); let _ = Vec::<P>::new(); Vec::<u8>::new() } else { Vec::<u8>::new() })
}
fn f2(a0: D) -> u8 {
    show!((({ 4 }) < (p(((4 + 7) % 60)))));
    let v20 = |v19: u8| { let _ = (if (false && (once(|| true))) { ({ let mut v21: Vec<i32> = Vec::<i32>::new(); show!(7); E::A(D(0)) }) } else { let mut v22: u8 = 6u8; E::B(7, true) }); true }; let _ = v20(2u8); let _ = v20(8);
    6u8
}
fn f3(a0: &'static str) -> u8 {
    let mut v24: E = E::B((match Some(D(0)) { Some(v23) => 8u8, None => 5u8 }), true);
    5u8
}
fn f4(a0: i32, a1: (&'static str, usize), a2: usize) -> bool {
    show!((match E::B((if true { if ({ let _ = E::A(D(0)); let mut v29: u8 = 7u8; true }) { let v30: &'static str = "x";
    let mut v31: Option<(bool, bool)> = None::<(bool, bool)>; } let v33 = |v32: u8| { let mut v34: P = P { a: D(7), b: 7, c: D(17) }; let _ = P { a: D(2), b: 2, c: D(12) }; Vec::<u8>::new() }; let _ = v33(5u8); let _ = v33(3); 3u8 } else { for v35 in 0..2u8 { let v36: u8 = 5u8;
if true { break } } show!(1); 4u8 }), true) { E::A(v37) => true, E::B(v38, v39) if v39 => true, _ => true }));
    true
}
fn f5(a0: u8, a1: D) -> u8 {
    let mut v41: usize = ((p(3)) as usize);
    show!((match (match E::B(4, false) { E::A(v42) => E::C, E::B(v43, v44) if v44 => E::C, _ => E::C }) { E::A(v45) => ((1 == 1) || (!false)), E::B(v46, v47) if v47 => pick(v47, app(|_| true, 2u8), (true || false)), _ => app(|_| !true, 3u8) }));
    3u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let v18: bool = true; Some(E::A(D(3))) }));
    show!("f1"); let _ = f1(Some(E::B(7, true)));
    show!("f1"); let _ = f1(Some(E::A(D(6))));
    show!("f1"); let _ = f1(Some(E::B(1, false)));
    show!("f2"); let _ = f2(mk(5u8));
    show!("f2"); let _ = f2(D(2u8));
    show!("f2"); let _ = f2(D(4u8));
    show!("f2"); let _ = f2(app(|_| D(5), 8u8));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v25) => "", E::B(v26, v27) if v27 => "yy", _ => "" }));
    show!("f3"); let _ = f3(pick(false, "x", "yy"));
    show!("f3"); let _ = f3((match Some(("yy", 1u8)) { Some(v28) => "yy", None => "" }));
    show!("f3"); let _ = f3(pick(true, "", "yy"));
    show!("f4"); let _ = f4(app(|_| 4, 6u8), (if true { ("", 4usize) } else { show!(3u8); ("x", 4usize) }), 2usize);
    show!("f4"); let _ = f4(7, ("", 4usize), 5usize);
    show!("f4"); let _ = f4((match Some("yy") { Some(v40) => 8, None => 0 }), ("x", 1usize), 1usize);
    show!("f4"); let _ = f4(p(1), app(|_| ("x", 3usize), 7u8), 5usize);
    show!("f5"); let _ = f5((match None::<E> { Some(v48) => 2u8, None => 2u8 }), D(0));
    show!("f5"); let _ = f5(risk(6u8), mk(6u8));
    show!("f5"); let _ = f5((D(6)).get(), (match Some("x") { Some(v49) => D(7), None => D(7) }));
    show!("f5"); let _ = f5((if false { 6u8 } else { show!(4u8); 4u8 }), D(8));
}

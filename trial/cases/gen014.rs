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
fn f0(a0: u8, a1: bool) -> u8 {
    for v1 in 0..2u8 { let mut v2: D = D((v1 * 4u8 % 20));
    let mut v9: i32 = ({ let v5: D = (if app(|_| a1, 8u8) { let v4 = |v3: u8| { let _ = E::A(D(3)); P { a: D(0), b: 0, c: D(10) } }; let _ = v4(8u8); let _ = v4(3); D(4) } else { D(4) }); if let Some(v6) = None::<i32> { let mut v7: Option<Vec<D>> = Some(Vec::<D>::new());
    let mut v8: &'static str = ""; } 4 }); }
    3u8
}
fn f1() -> u8 {
    if let Some(v11) = Some(P { a: D(3), b: 3, c: D(13) }) { let _ = D(v11.b);
    let v13 = |v12: u8| { pick((5 < 2), (match E::B(7, true) { E::A(v14) => v12, E::B(v15, v16) if v16 => v15, _ => 5u8 }), ((1usize) as u8)) }; let _ = v13(8u8); let _ = v13(4); }
    risk(f0(7u8, true))
}
fn f2(a0: u8, a1: Option<E>, a2: usize) -> bool {
    if let Some(v17) = app(|_| (if true { None::<Option<D>> } else { Some(Some(D(0))) }), 5u8) { let v18: i32 = (a0 as i32);
    let mut v20: D = (match Some("yy") { Some(v19) => P { c: D(1), b: 8u8, a: D(2) }, None => P { c: D(6), b: 5u8, a: D(4) } }).c; }
    false
}
fn f3(a0: E, a1: &'static str, a2: u8) -> u8 {
    show!(a1);
    show!(app(|_| (0 * 1 % 20), 6u8));
    if let Some(v26) = (if app(|_| true, 3u8) { let v25: Vec<&'static str> = ({ let mut v24: Vec<&'static str> = Vec::new(); v24.push(a1); v24 }); Some(D(2)) } else { (if true { Some(D(5)) } else { Some(D(4)) }) }) { let v28 = |v27: u8| { show!(once(|| ((match E::A(D(6)) { E::A(v29) => 4usize, E::B(v30, v31) if v31 => 3usize, _ => 6usize }) * 5usize % 20))); pick(!false, 2, (a2 as i32)) }; let _ = v28(6u8); let _ = v28(0); }
    let _ = E::A(D(p(a2)));
    let v33 = |v32: u8| { for v34 in 0..4u8 { let mut v37: Vec<&'static str> = (if ((7u8) == v34) { (if true { let mut v36: Vec<Vec<&'static str>> = ({ let mut v35: Vec<Vec<&'static str>> = Vec::new(); v35.push(Vec::<&'static str>::new()); v35 }); show!((P { a: D(8), b: 8, c: D(18) }).b); Vec::<&'static str>::new() } else { Vec::<&'static str>::new() }) } else { Vec::<&'static str>::new() });
if true { continue }     let v38: E = E::C; } show!(false); (5, 0u8) }; let _ = v33(2u8); let _ = v33(4);
    8u8
}
fn f4(a0: E) -> D {
    let mut v47: D = pick(pick(pick(true, false, true), f2(5u8, None::<E>, 4usize), !false), D((match a0 { E::A(v44) => 7u8, E::B(v45, v46) if v46 => 4u8, _ => 4u8 })), D(2));
    v47
}
fn f5(a0: u8, a1: D, a2: D) -> Option<&'static str> {
    if !true { return Some("x"); }
    let mut v49: i32 = (Some(1))?;
    let v50: i32 = v49;
    Some(({ "" }))
}
fn main() {
    show!("f0"); let _ = f0(risk(7u8), (3 < 0));
    show!("f0"); let _ = f0((if false { 8u8 } else { 2u8 }), false);
    show!("f0"); let _ = f0(once(|| 3u8), ({ if true { let mut v10: E = E::C; } show!(5); false }));
    show!("f0"); let _ = f0((2 as u8), (true || false));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v21) => 3u8, E::B(v22, v23) if v23 => v22, _ => 5u8 }), Some(E::A(D(0))), 7usize);
    show!("f2"); let _ = f2(once(|| 0u8), app(|_| Some(E::B(7, true)), 5u8), 7usize);
    show!("f2"); let _ = f2(((2usize) as u8), Some(E::A(D(6))), 4usize);
    show!("f2"); let _ = f2(risk(1u8), Some(E::A(D(3))), 0usize);
    show!("f3"); let _ = f3(E::B(0u8, true), "yy", 0u8);
    show!("f3"); let _ = f3((if true { let mut v39: (&'static str, (i32, u8)) = ("", (8, 7u8)); show!(1); E::A(D(0)) } else { let mut v40: bool = true; E::A(D(6)) }), "", 7u8);
    show!("f3"); let _ = f3((match E::C { E::A(v41) => E::B(7, true), E::B(v42, v43) if v43 => E::C, _ => E::A(D(0)) }), "yy", 4u8);
    show!("f3"); let _ = f3(E::A(D(1)), app(|_| "x", 0u8), 3u8);
    show!("f4"); let _ = f4((match Some(4usize) { Some(v48) => E::C, None => E::B(7, true) }));
    show!("f4"); let _ = f4(pick(false, E::A(D(0)), E::A(D(3))));
    show!("f4"); let _ = f4(E::B(4, false));
    show!("f4"); let _ = f4(E::C);
    show!("f5"); let _ = f5(pick(true, 0u8, 8u8), D(6), D(8));
    show!("f5"); let _ = f5(({ show!(true); 3u8 }), D(8), D(2));
    show!("f5"); let _ = f5(risk(8u8), mk(7u8), D(7));
    show!("f5"); let _ = f5((P { a: D(1), b: 1, c: D(11) }).b, D(6u8), D(0));
}

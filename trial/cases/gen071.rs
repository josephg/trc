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
fn f0(a0: u8, a1: bool) -> i32 {
    let mut v5: &'static str = (if ((!a1) && false) { let v1: u8 = 1u8; for v2 in 0..3u8 { let mut v3: usize = 4usize;
    v3 = 5usize; } "" } else { let mut v4: i32 = 5; "yy" });
    8
}
fn f1(a0: (u8, bool), a1: (&'static str, u8)) -> &'static str {
    for v7 in 0..2u8 { if ({ (true && true) }) { for v8 in 0..2u8 { show!((p("yy")).len());
if (if true { let v10 = |v9: u8| { if ((6 * 1 % 20) < (f0(v7, true))) { for v11 in 0..4u8 { let _ = (p("yy"), (p("")).len());
    let v12: (i32, (u8, u8)) = (((7u8) as i32), (v8, 5u8)); } } else { let v14 = |v13: u8| { show!(false); "x" }; let _ = v14(7u8); let _ = v14(8); } (0, 8) }; let _ = v10(6u8); let _ = v10(4); let _ = Some(false); false } else { let mut v15: u8 = 0u8; true }) { break }     let mut v16: &'static str = "yy"; } } }
    "x"
}
fn f2(a0: u8, a1: u8, a2: bool) -> u8 {
    if let Some(v26) = ({ let v19: u8 = risk(a1); for v20 in 0..4u8 { let _ = (if a2 { pick((a2 || false), ("", "x"), ("", "")) } else { show!(a0); ("yy", "x") });
if true { break }     if a2 { if a2 { show!(1u8);
    let v21: usize = 6usize; } else { for v22 in 0..2u8 { for v23 in 0..3u8 { let mut v24: Option<u8> = Some(3u8);
    if false { show!(6usize);
    show!(true); } }
if true { continue }     let mut v25: (i32, u8) = (3, 3u8); } } } } Some(1u8) }).map(|v18| "") { if a2 { for v27 in 0..2u8 { let _ = None::<u8>;
    let mut v28: ((i32, bool), i32) = ((7, true), 5); } }
    let mut v29: (usize, &'static str) = (8usize, ""); }
    a1
}
fn f3(a0: i32, a1: usize, a2: u8) -> u8 {
    (match (if false { let mut v32: u8 = 5u8; Some("") } else { if true { let mut v33: u8 = 6u8;
    show!(a0); } let v34: i32 = a0; Some("") }) { Some(v35) => 3u8, None => 4u8 })
}
fn f4(a0: bool, a1: u8, a2: &'static str) -> u8 {
    ({ 1u8 })
}
fn f5(a0: (i32, i32)) -> u8 {
    risk(({ 2u8 }))
}
fn main() {
    show!("f0"); let _ = f0(pick(false, 2u8, 0u8), true);
    show!("f0"); let _ = f0(({ 6u8 }), (match Some(2u8) { Some(v6) => true, None => true }));
    show!("f0"); let _ = f0(risk(2u8), ((4u8) < (8u8)));
    show!("f0"); let _ = f0(1u8, once(|| false));
    show!("f1"); let _ = f1((if false { (8u8, true) } else { let mut v17: u8 = 5u8; (2u8, true) }), ("x", 5u8));
    show!("f1"); let _ = f1(app(|_| (1u8, false), 4u8), ("yy", 1u8));
    show!("f1"); let _ = f1((0u8, true), ("yy", 2u8));
    show!("f1"); let _ = f1(once(|| (7u8, false)), once(|| ("", 7u8)));
    show!("f2"); let _ = f2((5 as u8), (match Some((4u8, 3usize)) { Some(v30) => 4u8, None => 8u8 }), true);
    show!("f2"); let _ = f2((6 as u8), (if false { show!(1u8); 3u8 } else { show!(4u8); let v31: u8 = 3u8; 6u8 }), false);
    show!("f2"); let _ = f2(((1u8 + 3u8) % 60), 4u8, true);
    show!("f2"); let _ = f2(pick(false, 2u8, 5u8), 0u8, true);
    show!("f3"); let _ = f3(4, p(7usize), 2u8);
    show!("f3"); let _ = f3(((7u8) as i32), ({ let v37 = |v36: u8| { let mut v38: usize = 4usize; true }; let _ = v37(2u8); let _ = v37(0); let mut v39: i32 = 6; 2usize }), 7u8);
    show!("f3"); let _ = f3(once(|| 4), ((2usize + 8usize) % 60), 0u8);
    show!("f3"); let _ = f3(((0u8) as i32), pick(true, 5usize, 7usize), 6u8);
    show!("f4"); let _ = f4((true || true), 7u8, "");
    show!("f4"); let _ = f4((true && false), 4u8, "yy");
    show!("f4"); let _ = f4((match Some(4) { Some(v40) => true, None => true }), 0u8, "x");
    show!("f4"); let _ = f4(false, (match None::<(usize, &'static str)> { Some(v41) => 2u8, None => 1u8 }), "x");
    show!("f5"); let _ = f5((4, 5));
    show!("f5"); let _ = f5((3, 1));
    show!("f5"); let _ = f5((4, 4));
    show!("f5"); let _ = f5(({ (0, 7) }));
}

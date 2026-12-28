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
fn f0() -> (usize, D) {
    let _ = E::A((match (match E::C { E::A(v1) => E::A(D(6)), E::B(v2, v3) if v3 => E::B(1, false), _ => E::A(D(6)) }) { E::A(v4) => D(8), E::B(v5, v6) if v6 => D(6), _ => D(2) }));
    (4usize, D(5))
}
fn f1(a0: usize, a1: u8) -> bool {
    (a1 < (risk(a1)))
}
fn f2() -> P {
    let v9 = |v8: u8| { mk(v8) }; let _ = v9(6u8); let _ = v9(3);
    let mut v13: i32 = ({ if let Some(v11) = Some((match None::<Option<usize>> { Some(v10) => (1u8, D(6)), None => (2u8, D(4)) })) { show!(f1(p((if false { let mut v12: i32 = 7; show!(8); 6usize } else { 3usize })), 5u8)); } 4 });
    P { a: D(6), b: 6, c: D(16) }
}
fn f3(a0: &'static str, a1: &'static str, a2: Vec<bool>) -> Option<usize> {
    let mut v31: Vec<i32> = (match (match ({ let mut v15: (usize, bool) = ({ let mut v14: &'static str = (if false { a1 } else { a1 }); Some((2usize, true)) })?; show!(a1); E::A(D(6)) }) { E::A(v16) => ({ for v19 in 0..3u8 { if (match Some(D(8)) { Some(v20) => true, None => false }) { break } } E::A(D(6)) }), E::B(v17, v18) if v18 => E::B(6u8, v18), _ => pick(false, E::A(D(6)), E::C) }) { E::A(v21) => ({ let mut v24: Vec<i32> = Vec::new(); v24.push(6); v24 }), E::B(v22, v23) if v23 => (match E::A(D(4)) { E::A(v25) => ({ let mut v28: Vec<i32> = Vec::new(); v28.push(8); v28 }), E::B(v26, v27) if v27 => pick(v27, Vec::<i32>::new(), Vec::<i32>::new()), _ => ({ let mut v29: Vec<i32> = Vec::new(); v29.push(4); v29 }) }), _ => ({ let mut v30: Vec<i32> = Vec::new(); v30.push(((5 + 7) % 60)); v30 }) });
    for v32 in 0..2u8 { let _ = (P { a: D(5), b: 5, c: D(15) }, 2usize);
    let mut v33: &'static str = ""; }
    Some(0usize)
}
fn f4() -> P {
    show!((D(((5u8) * 8u8 % 20))).eat());
    let v37 = |v36: u8| { v36 }; let _ = v37(4u8); let _ = v37(3);
    P { c: mk(7u8), b: 4u8, a: D(3) }
}
fn f5(a0: Vec<u8>) -> (i32, u8) {
    (pick(false, 8, 0), 3u8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(p(1usize), app(|_| 6u8, 3u8));
    show!("f1"); let _ = f1(("x").len(), (P { a: D(5), b: 5, c: D(15) }).b);
    show!("f1"); let _ = f1(8usize, (match Some(true) { Some(v7) => 3u8, None => 1u8 }));
    show!("f1"); let _ = f1(({ 5usize }), 6u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(p(""), p("yy"), ({ let mut v34: Vec<bool> = Vec::new(); v34.push(true); v34 }));
    show!("f3"); let _ = f3(p(""), p("yy"), ({ let mut v35: Vec<bool> = Vec::new(); v35.push(false); v35 }));
    show!("f3"); let _ = f3(app(|_| "yy", 7u8), "yy", Vec::<bool>::new());
    show!("f3"); let _ = f3(p("yy"), pick(false, "", ""), Vec::<bool>::new());
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ let mut v38: Vec<u8> = Vec::new(); v38.push(4u8); v38 }));
    show!("f5"); let _ = f5((match Some(P { a: D(7), b: 7, c: D(17) }) { Some(v39) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
    show!("f5"); let _ = f5((if true { Vec::<u8>::new() } else { let mut v40: &'static str = ""; Vec::<u8>::new() }));
    show!("f5"); let _ = f5(({ let _ = P { a: D(7), b: 7, c: D(17) }; let _ = Some(5u8); Vec::<u8>::new() }));
}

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
fn f0() -> P {
    if let Some(v1) = Some((0 as usize)) { let _ = ({ app(|_| Vec::<&'static str>::new(), 0u8) });
    let v2: P = P { c: (P { a: D(6), b: 6, c: D(16) }).c, b: 8u8, a: D(7) }; }
    P { a: D(6), b: 6, c: D(16) }
}
fn f1(a0: bool, a1: i32, a2: (bool, bool)) -> D {
    let v4 = |v3: u8| { v3 }; let _ = v4(7u8); let _ = v4(0);
    let v6: Vec<(bool, i32)> = ({ let mut v5: Vec<(bool, i32)> = Vec::new(); v5.push((a0, a1)); v5 });
    let mut v7: i32 = ((6u8) as i32);
    for v8 in 0..4u8 { let mut v12: (D, (D, i32)) = (match E::A(D(4)) { E::A(v9) => (D(2), (D(5), 5)), E::B(v10, v11) if v11 => (D(4), (D(8), 8)), _ => (D(0), (D(0), 7)) });
if true { break }     v12 = (D(0), (D(2), 0)); }
    D(8)
}
fn f2(a0: D, a1: i32, a2: u8) -> i32 {
    ((a1 as usize) as i32)
}
fn f3() -> P {
    if !true { return pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(7), b: 7, c: D(17) }); }
    P { a: D(0), b: 0, c: D(10) }
}
fn f4() -> Vec<i32> {
    (if pick(false, true, false) { Vec::<i32>::new() } else { let mut v25: usize = 4usize; v25 = 4usize; Vec::<i32>::new() })
}
fn f5(a0: bool, a1: &'static str) -> P {
    show!(((match E::A(D(0)) { E::A(v26) => (match Some(2u8) { Some(v29) => 4, None => 4 }), E::B(v27, v28) if v28 => 2, _ => ((5u8) as i32) }) as u8));
    if (((1u8 + 8u8) % 60) == (match E::A(D(3)) { E::A(v30) => 3u8, E::B(v31, v32) if v32 => v31, _ => 6u8 })) { let mut v36: &'static str = (match E::A(mk(3u8)) { E::A(v33) => a1, E::B(v34, v35) if v35 => p(""), _ => a1 }); } else { let mut v41: i32 = once(|| (if true { let _ = app(|_| Some(((3u8) * 3u8 % 20)), 4u8); show!(((((match E::C { E::A(v37) => 0usize, E::B(v38, v39) if v39 => 4usize, _ => 1usize }) + (1 as usize)) % 60) < (if true { show!(3u8); 8usize } else { 2usize }))); 5 } else { let mut v40: (P, u8) = (P { a: D(6), b: 6, c: D(16) }, 8u8); 1 })); }
    P { a: D(3), b: 3, c: D(13) }
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(app(|_| false, 8u8), (match E::A(D(6)) { E::A(v13) => 3, E::B(v14, v15) if v15 => 5, _ => 5 }), (true, false));
    show!("f1"); let _ = f1(((7usize) == (1usize)), 0, (true, false));
    show!("f1"); let _ = f1(!false, p(6), (true, false));
    show!("f1"); let _ = f1(pick(false, true, false), 6, (true, true));
    show!("f2"); let _ = f2(D(3u8), (match E::A(D(0)) { E::A(v16) => 8, E::B(v17, v18) if v18 => 3, _ => 8 }), 8u8);
    show!("f2"); let _ = f2((match E::C { E::A(v19) => D(8), E::B(v20, v21) if v21 => D(1), _ => D(8) }), 8, 5u8);
    show!("f2"); let _ = f2(mk(5u8), (match E::A(D(6)) { E::A(v22) => 2, E::B(v23, v24) if v24 => 7, _ => 8 }), 3u8);
    show!("f2"); let _ = f2(pick(false, D(5), D(5)), 8, 1u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(false, ({ let _ = (D(6), D(8)); "x" }));
    show!("f5"); let _ = f5((2 < 7), "yy");
    show!("f5"); let _ = f5(pick(false, false, true), "x");
    show!("f5"); let _ = f5((match Some(E::B(4, false)) { Some(v42) => true, None => true }), "yy");
}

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
fn f0(a0: usize, a1: D) -> u8 {
    let mut v1: u8 = app(|_| (D(6u8)).get(), 5u8);
    if let Some(v2) = Some(v1) { for v3 in 0..4u8 { let _ = pick((if false { true } else { false }), (D(0), true), (D(3), false));
if false { break }     let _ = (P { a: D(0), b: 0, c: D(10) }, E::C); }
    if let Some(v4) = Some(Vec::<E>::new()) { show!(1);
    let v5: u8 = 3u8; } }
    v1
}
fn f1() -> D {
    (if ((4u8) < (4u8)) { let mut v13: i32 = 3; D(1) } else { D(7) })
}
fn f2(a0: E) -> bool {
    ((true && true) && true)
}
fn f3(a0: i32) -> i32 {
    let _ = E::B((match E::A(D(1)) { E::A(v20) => 0u8, E::B(v21, v22) if v22 => (match Some(3usize) { Some(v23) => 5u8, None => v21 }), _ => ((5u8 + 0u8) % 60) }), ((match Some(true) { Some(v24) => false, None => false }) && (if false { let _ = once(|| ({ let mut v25: Vec<usize> = Vec::new(); v25.push(((1usize) * 8usize % 20)); v25 })); false } else { let mut v32: i32 = (match E::B((match E::A(D(6)) { E::A(v26) => 3u8, E::B(v27, v28) if v28 => v27, _ => 1u8 }), (true && false)) { E::A(v29) => 6, E::B(v30, v31) if v31 => a0, _ => 2 }); let v33: &'static str = "yy"; true })));
    8
}
fn f4() -> E {
    if pick(false, false, false) { return E::A(D(0)); }
    E::C
}
fn f5(a0: D) -> &'static str {
    let _ = a0;
    once(|| (if false { "yy" } else { let mut v38: (D, &'static str) = (D(6), "yy"); "yy" }))
}
fn main() {
    show!("f0"); let _ = f0((1 as usize), (match E::B(4, false) { E::A(v6) => D(8), E::B(v7, v8) if v8 => D(7), _ => D(4) }));
    show!("f0"); let _ = f0((if false { 4usize } else { let _ = D(4); let v9: D = D(6); 6usize }), D(3));
    show!("f0"); let _ = f0(6usize, (match E::C { E::A(v10) => D(7), E::B(v11, v12) if v12 => D(0), _ => D(5) }));
    show!("f0"); let _ = f0(((4usize) * 2usize % 20), D(8u8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match E::C { E::A(v14) => E::C, E::B(v15, v16) if v16 => E::A(D(6)), _ => E::B(7, true) }));
    show!("f2"); let _ = f2(E::B(7u8, false));
    show!("f2"); let _ = f2((if false { E::A(D(0)) } else { E::C }));
    show!("f2"); let _ = f2((match E::C { E::A(v17) => E::B(7, true), E::B(v18, v19) if v19 => E::C, _ => E::A(D(6)) }));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v34) => 6, E::B(v35, v36) if v36 => 2, _ => 2 }));
    show!("f3"); let _ = f3(pick(true, 2, 3));
    show!("f3"); let _ = f3((match None::<Vec<&'static str>> { Some(v37) => 8, None => 8 }));
    show!("f3"); let _ = f3(((7u8) as i32));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(false, D(2), D(0)));
    show!("f5"); let _ = f5(mk(2u8));
    show!("f5"); let _ = f5((if true { if false { for v39 in 0..3u8 { let v41 = |v40: u8| { 6usize }; let _ = v41(8u8); let _ = v41(2);
if true { break }     for v42 in 0..4u8 { let mut v43: D = D(2);
if true { continue }     let v45 = |v44: u8| { let _ = Vec::<&'static str>::new(); false }; let _ = v45(4u8); let _ = v45(0); } }
    let v46: u8 = 2u8; } else { if false { let mut v47: u8 = 6u8;
    show!(1usize); } else { let _ = (7u8, 3u8); } } D(5) } else { let _ = E::C; let mut v48: Vec<&'static str> = Vec::<&'static str>::new(); D(6) }));
    show!("f5"); let _ = f5(f1());
}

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
fn f0(a0: Vec<u8>) -> i32 {
    let _ = (0u8, !true);
    ((app(|_| 7, 7u8) + 4) % 60)
}
fn f1() -> &'static str {
    let v11: usize = (if ({ let _ = once(|| (pick(false, D(4), D(8)), 2)); (if false { let mut v6: (i32, Vec<&'static str>) = (7, Vec::<&'static str>::new()); if true { let mut v7: (u8, P) = (4u8, P { a: D(5), b: 5, c: D(15) });
    for v8 in 0..3u8 { show!("x");
if true { break }     v7 = (1u8, P { a: D(0), b: 0, c: D(10) }); } } else { show!(true); } false } else { let mut v9: &'static str = "yy"; false }) }) { for v10 in 0..3u8 { let _ = Some(P { a: D(0), b: 0, c: D(10) });
if false { break } } 7usize } else { if true { let _ = Vec::<D>::new();
    if false { return ""; } } 5usize });
    ""
}
fn f2(a0: P, a1: P) -> bool {
    let mut v12: &'static str = p("");
    v12 = ({ let _ = ({ E::A(D(2)) }); p("") });
    ((match None::<P> { Some(v13) => true, None => true }) || true)
}
fn f3(a0: (P, i32), a1: Option<usize>, a2: D) -> i32 {
    if let Some(v19) = once(|| (Some(3u8)).map(|v18| 2u8)) { show!(0);
    if true {  } else { show!(1); } }
    7
}
fn f4(a0: E, a1: P) -> usize {
    let mut v25: bool = ((!(f2(a1, P { a: D(6), b: 6, c: D(16) }))) || (match (match Some(1usize) { Some(v23) => Some(Vec::<D>::new()), None => Some(Vec::<D>::new()) }) { Some(v24) => ((3u8) == (2u8)), None => true }));
    0usize
}
fn f5(a0: bool) -> Option<D> {
    let v30 = |v29: u8| { ({ let mut v31: Vec<i32> = Vec::new(); v31.push(({ 6 })); v31 }) }; let _ = v30(1u8); let _ = v30(5);
    let mut v32: u8 = 0u8;
    let mut v34: P = pick(a0, P { c: D(2), b: 7u8, a: D(0) }, P { c: ({ let mut v33: D = mk(v32); D(4) }), b: v32, a: D(v32) });
    v32 = (v32 + v32) % 50;
    let mut v38: D = mk((match E::B(4, false) { E::A(v35) => v32, E::B(v36, v37) if v37 => v32, _ => v32 }));
    let mut v39: (P, u8) = (once(|| Some((P { a: D(8), b: 8, c: D(18) }, 4u8))))?;
    once(|| (match Some(4) { Some(v40) => Some(D(2)), None => None::<D> }))
}
fn main() {
    show!("f0"); let _ = f0((match None::<Option<D>> { Some(v1) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
    show!("f0"); let _ = f0(once(|| Vec::<u8>::new()));
    show!("f0"); let _ = f0((if true { Vec::<u8>::new() } else { if true { let v2: bool = false;
    if true { show!("yy");
    let v3: u8 = 8u8; } } let v4: P = P { a: D(0), b: 0, c: D(10) }; Vec::<u8>::new() }));
    show!("f0"); let _ = f0(({ let mut v5: Vec<u8> = Vec::new(); v5.push(6u8); v5 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match Some(1usize) { Some(v14) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(0), b: 0, c: D(10) } }), P { a: D(7), b: 7, c: D(17) });
    show!("f2"); let _ = f2(pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(6), b: 6, c: D(16) }), P { a: D(7), b: 7, c: D(17) });
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v15) => P { a: D(5), b: 5, c: D(15) }, E::B(v16, v17) if v17 => P { a: D(1), b: 1, c: D(11) }, _ => P { a: D(4), b: 4, c: D(14) } }), P { a: D(2), b: 2, c: D(12) });
    show!("f2"); let _ = f2(P { c: D(6), b: 8u8, a: D(1) }, P { a: D(7), b: 7, c: D(17) });
    show!("f3"); let _ = f3((P { a: D(8), b: 8, c: D(18) }, 8), None::<usize>, D(2));
    show!("f3"); let _ = f3((match E::C { E::A(v20) => (P { a: D(8), b: 8, c: D(18) }, 5), E::B(v21, v22) if v22 => (P { a: D(7), b: 7, c: D(17) }, 5), _ => (P { a: D(1), b: 1, c: D(11) }, 1) }), None::<usize>, D(5));
    show!("f3"); let _ = f3((P { a: D(1), b: 1, c: D(11) }, 8), None::<usize>, D(7));
    show!("f3"); let _ = f3((P { a: D(5), b: 5, c: D(15) }, 5), Some(2usize), D(0));
    show!("f4"); let _ = f4(E::A(D(1)), pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(0), b: 0, c: D(10) }));
    show!("f4"); let _ = f4(E::B(6u8, true), P { a: D(8), b: 8, c: D(18) });
    show!("f4"); let _ = f4((match E::C { E::A(v26) => E::A(D(0)), E::B(v27, v28) if v28 => E::C, _ => E::B(4, false) }), P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4(E::B(2u8, true), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5(true);
    show!("f5"); let _ = f5(!true);
    show!("f5"); let _ = f5(!false);
    show!("f5"); let _ = f5((if true { false } else { let mut v41: i32 = 2; let mut v42: Option<Vec<bool>> = Some(Vec::<bool>::new()); false }));
}

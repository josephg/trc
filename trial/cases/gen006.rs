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
fn f0() -> (D, bool) {
    let v2 = |v1: u8| { if !(match Some(Vec::<bool>::new()) { Some(v3) => false, None => true }) { let v7: D = D((if ((8usize) < (4usize)) { let mut v4: u8 = v1; let mut v5: bool = true; v1 } else { let mut v6: usize = 0usize; 2u8 }));
    let mut v8: i32 = 7; } D(7) }; let _ = v2(7u8); let _ = v2(4);
    (D(2), true)
}
fn f1(a0: Vec<i32>, a1: u8, a2: P) -> bool {
    let v14: Option<u8> = (match E::B(a1, (if false { let mut v9: usize = 5usize; false } else { if app(|_| !true, 6u8) { let mut v10: D = D(7); } false })) { E::A(v11) => Some(4u8), E::B(v12, v13) if v13 => Some(5u8), _ => Some(0u8) });
    false
}
fn f2() -> Option<D> {
    (match Some(P { a: D(1), b: 1, c: D(11) }) { Some(v20) => Some(D(4)), None => Some(D(6)) })
}
fn f3() -> Vec<usize> {
    ({ let mut v21: Vec<usize> = Vec::new(); v21.push(6usize); v21 })
}
fn f4(a0: u8, a1: u8, a2: Option<&'static str>) -> u8 {
    if ((!false) && (false && true)) { if let Some(v24) = app(|_| ({ let v23 = |v22: u8| { Vec::<u8>::new() }; let _ = v23(0u8); let _ = v23(5); show!(6); Some(D(3)) }), 6u8) { for v25 in 0..4u8 { let mut v26: Option<P> = None::<P>;
if true { continue }     let v27: i32 = 4; } } } else { let _ = P { a: D(6), b: 6, c: D(16) }; }
    a0
}
fn f5(a0: D) -> u8 {
    show!((if (1 < (5 * 2 % 20)) { let mut v38: (Option<D>, Option<usize>) = (if !true { for v33 in 0..3u8 { if let Some(v34) = Some(Vec::<u8>::new()) { let _ = P { a: D(4), b: 4, c: D(14) };
    let v36 = |v35: u8| { for v37 in 0..4u8 { let _ = Some(4u8); } let _ = D(4); (E::A(D(0)), 3u8) }; let _ = v36(5u8); let _ = v36(8); } } (Some(D(7)), Some(3usize)) } else { if true { return 5u8; } (None::<D>, None::<usize>) }); let v40 = |v39: u8| { let mut v41: Vec<bool> = Vec::<bool>::new(); true }; let _ = v40(0u8); let _ = v40(8); 8usize } else { let v43 = |v42: u8| { None::<u8> }; let _ = v43(5u8); let _ = v43(6); 3usize }));
    6u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let mut v15: Vec<i32> = Vec::new(); v15.push(3); v15 }), ((4u8) * 8u8 % 20), P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(({ let mut v16: Vec<i32> = Vec::new(); v16.push(8); v16 }), pick(false, 4u8, 3u8), P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1((match E::B(4, false) { E::A(v17) => Vec::<i32>::new(), E::B(v18, v19) if v19 => Vec::<i32>::new(), _ => Vec::<i32>::new() }), 6u8, P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1(pick(false, Vec::<i32>::new(), Vec::<i32>::new()), 7u8, P { a: D(4), b: 4, c: D(14) });
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v28) => 5u8, E::B(v29, v30) if v30 => v29, _ => 1u8 }), 3u8, Some(""));
    show!("f4"); let _ = f4((P { a: D(3), b: 3, c: D(13) }).b, (P { a: D(0), b: 0, c: D(10) }).b, None::<&'static str>);
    show!("f4"); let _ = f4(({ let v32 = |v31: u8| { "x" }; let _ = v32(1u8); let _ = v32(1); 8u8 }), 2u8, None::<&'static str>);
    show!("f4"); let _ = f4(p(5u8), risk(2u8), Some(""));
    show!("f5"); let _ = f5(pick(true, D(7), D(3)));
    show!("f5"); let _ = f5(mk(4u8));
    show!("f5"); let _ = f5(mk(5u8));
    show!("f5"); let _ = f5(mk(0u8));
}

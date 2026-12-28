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
fn f0(a0: Vec<D>, a1: i32) -> Vec<&'static str> {
    let mut v2: Vec<i32> = app(|_| ({ let mut v1: Vec<i32> = Vec::new(); v1.push(a1); v1 }), 8u8);
    Vec::<&'static str>::new()
}
fn f1(a0: u8, a1: E, a2: i32) -> usize {
    let mut v11: D = mk(a0);
    let _ = mk(v11.set(v11.get() % 9 + 8u8));
    if let Some(v26) = (match (match a1 { E::A(v12) => E::A(D(6)), E::B(v13, v14) if v14 => E::A(D(6)), _ => E::C }) { E::A(v15) => Some(Vec::<&'static str>::new()), E::B(v16, v17) if v17 => (if v17 { if (if v17 { let v19: P = P { c: v11, b: a0, a: D(({ let v18: bool = v17; 6u8 })) }; let mut v20: P = P { a: D(7), b: 7, c: D(17) }; false } else { let v22 = |v21: u8| { 7u8 }; let _ = v22(8u8); let _ = v22(2); if true { return 2usize; } v17 }) { let mut v23: P = P { a: D(7), b: 7, c: D(17) };
    v23 = P { a: D(1), b: 1, c: D(11) }; } else { let mut v24: D = D(5); } None::<Vec<&'static str>> } else { let v25: Option<E> = None::<E>; Some(Vec::<&'static str>::new()) }), _ => None::<Vec<&'static str>> }) { if true { return 6usize; }
    show!(3); }
    3usize
}
fn f2(a0: Vec<&'static str>) -> E {
    let v31: Vec<usize> = ({ let mut v30: Vec<usize> = Vec::new(); v30.push((8 as usize)); v30 });
    let v35: E = E::A((match E::B(7u8, false) { E::A(v32) => D(2), E::B(v33, v34) if v34 => D(7), _ => D(7) }));
    E::B(7, true)
}
fn f3(a0: bool, a1: P) -> i32 {
    show!(p("x"));
    ((p(4usize)) as i32)
}
fn f4(a0: &'static str) -> &'static str {
    for v44 in 0..3u8 { let _ = ({ let _ = Some(D(6)); let v45: i32 = 4; None::<P> });
if true { break }     let mut v46: bool = true; }
    ""
}
fn f5(a0: D) -> (D, D) {
    let _ = a0;
    let v49: (D, (u8, u8)) = ((if (match Some(Some(true)) { Some(v47) => true, None => false }) { if let Some(v48) = Some(Vec::<&'static str>::new()) {  } D(6) } else { let _ = Vec::<bool>::new(); D(7) }), (3u8, 2u8));
    (D(2), D(4))
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v3: Vec<D> = Vec::new(); v3.push(D(7)); v3 }), p(2));
    show!("f0"); let _ = f0(({ let v5 = |v4: u8| { Some(E::B(4, false)) }; let _ = v5(3u8); let _ = v5(7); let mut v6: (D, Vec<bool>) = (D(6), Vec::<bool>::new()); Vec::<D>::new() }), 4);
    show!("f0"); let _ = f0((match None::<Vec<D>> { Some(v7) => Vec::<D>::new(), None => Vec::<D>::new() }), 7);
    show!("f0"); let _ = f0(({ let mut v8: Vec<D> = Vec::new(); v8.push(D(0)); v8 }), ({ if true { show!("");
    let v10 = |v9: u8| { P { a: D(6), b: 6, c: D(16) } }; let _ = v10(3u8); let _ = v10(6); } 1 }));
    show!("f1"); let _ = f1((D(3)).eat(), app(|_| E::A(D(3)), 6u8), 4);
    show!("f1"); let _ = f1((if false { show!(2usize); let v27: Vec<Option<D>> = Vec::<Option<D>>::new(); 0u8 } else { let v28: bool = false; if v28 { show!(v28);
    let v29: Vec<E> = Vec::<E>::new(); } 7u8 }), E::A(D(3)), 3);
    show!("f1"); let _ = f1(((7u8 + 8u8) % 60), E::A(D(3)), 7);
    show!("f1"); let _ = f1(pick(false, 7u8, 5u8), E::C, 7);
    show!("f2"); let _ = f2(({ let mut v36: Vec<&'static str> = Vec::new(); v36.push("yy"); v36 }));
    show!("f2"); let _ = f2(f0(Vec::<D>::new(), 3));
    show!("f2"); let _ = f2((match E::C { E::A(v37) => Vec::<&'static str>::new(), E::B(v38, v39) if v39 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }));
    show!("f2"); let _ = f2(({ let mut v40: Vec<&'static str> = Vec::new(); v40.push("yy"); v40 }));
    show!("f3"); let _ = f3(true, P { c: D(0), b: 4u8, a: D(4) });
    show!("f3"); let _ = f3(({ show!(8usize); let mut v41: Option<usize> = Some(7usize); true }), P { a: D(8), b: 8, c: D(18) });
    show!("f3"); let _ = f3(app(|_| true, 6u8), (match Some(P { a: D(2), b: 2, c: D(12) }) { Some(v42) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(3), b: 3, c: D(13) } }));
    show!("f3"); let _ = f3((match Some("x") { Some(v43) => false, None => false }), P { a: D(4), b: 4, c: D(14) });
    show!("f4"); let _ = f4(p("x"));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4(app(|_| "yy", 2u8));
    show!("f4"); let _ = f4(p("yy"));
    show!("f5"); let _ = f5((P { a: D(5), b: 5, c: D(15) }).a);
    show!("f5"); let _ = f5(pick(false, D(3), D(5)));
    show!("f5"); let _ = f5(D(2u8));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).c);
}

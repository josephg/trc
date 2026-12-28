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
fn f0(a0: usize, a1: (D, E), a2: i32) -> E {
    let mut v4: bool = !(match E::B(3u8, false) { E::A(v1) => ((2u8) == (2u8)), E::B(v2, v3) if v3 => v3, _ => ((2usize) < (0usize)) });
    let v5: D = ({ show!(a0); D(4u8) });
    E::B(1, false)
}
fn f1() -> &'static str {
    ({ ({ "" }) })
}
fn f2(a0: Option<bool>) -> usize {
    let v11: (Vec<D>, i32) = (({ let mut v6: Vec<D> = Vec::new(); v6.push((match E::B(4, false) { E::A(v7) => D(3), E::B(v8, v9) if v9 => D(7), _ => D(8) })); v6 }), (match Some("x") { Some(v10) => ((3u8) as i32), None => 3 }));
    2usize
}
fn f3() -> usize {
    let _ = ((if false { 6u8 } else { 5u8 }), (match E::A(D(0)) { E::A(v16) => E::A(D(3)), E::B(v17, v18) if v18 => E::A(D(6)), _ => E::C }));
    let mut v20: Vec<i32> = (if ((8 as usize) == (match None::<D> { Some(v19) => 4usize, None => 5usize })) { once(|| app(|_| Vec::<i32>::new(), 8u8)) } else { Vec::<i32>::new() });
    v20 = ({ let mut v21: Vec<i32> = Vec::new(); v21.push(((5 + 3) % 60)); v21 });
    if !(true || true) { v20 = (match Some(None::<D>) { Some(v22) => (if true { for v23 in 0..4u8 { let _ = Some(v23);
if once(|| false) { continue }     if let Some(v25) = (match Some(2usize) { Some(v24) => Some(Vec::<P>::new()), None => pick(false, Some(Vec::<P>::new()), None::<Vec<P>>) }) { let v28: usize = pick((if pick(true, false, false) { if let Some(v26) = None::<E> { let mut v27: (i32, Option<u8>) = (5, Some(1u8));
    let _ = Vec::<D>::new(); } true } else { false }), 4usize, 0usize);
    if false { show!(8u8);
    v20 = Vec::<i32>::new(); } else { let _ = D(2); } } } v20 } else { let v30 = |v29: u8| { if false { let v32 = |v31: u8| { let mut v33: usize = 3usize; show!(7); E::C }; let _ = v32(0u8); let _ = v32(3);
    let _ = (true, 2u8); } else { show!("yy"); } D(3) }; let _ = v30(0u8); let _ = v30(7); show!(2u8); Vec::<i32>::new() }), None => Vec::<i32>::new() });
    let v34: D = D(6); }
    4usize
}
fn f4(a0: D, a1: i32) -> (u8, D) {
    if ((match None::<D> { Some(v35) => 2u8, None => 7u8 }) < (6u8)) { let _ = E::A(D(0));
    let v36: E = E::A(D(0)); } else { let v38 = |v37: u8| { let v39: Option<u8> = None::<u8>; D(7) }; let _ = v38(1u8); let _ = v38(0); }
    (1u8, D(3))
}
fn f5(a0: (i32, E)) -> u8 {
    ({ (D(8)).get() })
}
fn main() {
    show!("f0"); let _ = f0(((5usize) * 2usize % 20), (D(0), E::A(D(6))), 4);
    show!("f0"); let _ = f0(2usize, pick(false, (D(0), E::A(D(6))), (D(8), E::B(7, true))), 8);
    show!("f0"); let _ = f0(({ 6usize }), (D(7), E::C), 4);
    show!("f0"); let _ = f0(p(2usize), (D(1), E::A(D(6))), 7);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if true { Some(true) } else { show!(2u8); let mut v12: (&'static str, &'static str) = ("yy", "yy"); None::<bool> }));
    show!("f2"); let _ = f2(Some(false));
    show!("f2"); let _ = f2(Some(true));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v13) => Some(true), E::B(v14, v15) if v15 => None::<bool>, _ => Some(true) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match E::B(7, true) { E::A(v40) => D(8), E::B(v41, v42) if v42 => D(0), _ => D(5) }), 8);
    show!("f4"); let _ = f4(({ D(7) }), pick(true, 6, 5));
    show!("f4"); let _ = f4(mk(1u8), (8 * 1 % 20));
    show!("f4"); let _ = f4(mk(3u8), once(|| 0));
    show!("f5"); let _ = f5((if true { (2, E::C) } else { let mut v43: (u8, Vec<&'static str>) = (0u8, Vec::<&'static str>::new()); (5, E::B(1, false)) }));
    show!("f5"); let _ = f5((3, E::A(D(6))));
    show!("f5"); let _ = f5((if true { (5, E::B(1, false)) } else { show!(7u8); (0, E::A(D(6))) }));
    show!("f5"); let _ = f5((4, E::B(4, false)));
}

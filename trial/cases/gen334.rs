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
fn f0(a0: (E, &'static str), a1: bool) -> bool {
    ((match E::B(7, true) { E::A(v1) => 2, E::B(v2, v3) if v3 => 8, _ => 2 }) < 3)
}
fn f1() -> (u8, i32) {
    if pick(once(|| true), f0((E::B(1, false), "yy"), true), ((3u8) < (1u8))) { let mut v11: Vec<Option<usize>> = ({ once(|| (match E::C { E::A(v8) => Vec::<Option<usize>>::new(), E::B(v9, v10) if v10 => Vec::<Option<usize>>::new(), _ => Vec::<Option<usize>>::new() })) });
    show!(7); } else {  }
    (3u8, 0)
}
fn f2(a0: Vec<bool>, a1: Option<u8>) -> i32 {
    if ((7usize) == (7usize)) { return ({ show!(7usize); 7 }); }
    4
}
fn f3(a0: P, a1: Vec<usize>, a2: u8) -> &'static str {
    (if ({ let v18: usize = 4usize; let v19: u8 = 8u8; true }) { let mut v20: D = D(7); "yy" } else { let v21: &'static str = ""; "yy" })
}
fn f4(a0: D) -> (i32, u8) {
    pick(((3usize) < (1usize)), (8, 8u8), (0, 8u8))
}
fn f5(a0: E, a1: usize) -> D {
    let mut v29: ((&'static str, P), usize) = app(|_| (match (if false { Some(1usize) } else { Some(6usize) }) { Some(v28) => (("yy", P { a: D(1), b: 1, c: D(11) }), 2usize), None => (("yy", P { a: D(3), b: 3, c: D(13) }), 7usize) }), 4u8);
    D(0)
}
fn main() {
    show!("f0"); let _ = f0((if false { (E::B(4, false), "") } else { (E::B(7, true), "x") }), true);
    show!("f0"); let _ = f0((E::C, ""), true);
    show!("f0"); let _ = f0(once(|| (E::B(7, true), "")), (if false { let v4: i32 = 1; for v5 in 0..3u8 { let v6: Vec<D> = Vec::<D>::new();
    let _ = Some(P { a: D(5), b: 5, c: D(15) }); } true } else { let v7: D = D(3); true }));
    show!("f0"); let _ = f0(pick(false, (E::B(7, true), "yy"), (E::A(D(3)), "x")), false);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, Vec::<bool>::new(), Vec::<bool>::new()), Some(7u8));
    show!("f2"); let _ = f2(({ show!("yy"); let mut v12: Vec<(E, usize)> = Vec::<(E, usize)>::new(); Vec::<bool>::new() }), Some(5u8));
    show!("f2"); let _ = f2((if true { Vec::<bool>::new() } else { let v13: D = D(7); let _ = Some(E::B(4, false)); Vec::<bool>::new() }), None::<u8>);
    show!("f2"); let _ = f2(({ let mut v14: Vec<bool> = Vec::new(); v14.push(true); v14 }), (match E::C { E::A(v15) => None::<u8>, E::B(v16, v17) if v17 => None::<u8>, _ => None::<u8> }));
    show!("f3"); let _ = f3(P { a: D(3), b: 3, c: D(13) }, (match Some(D(3)) { Some(v22) => Vec::<usize>::new(), None => Vec::<usize>::new() }), 0u8);
    show!("f3"); let _ = f3(pick(false, P { a: D(4), b: 4, c: D(14) }, P { a: D(3), b: 3, c: D(13) }), Vec::<usize>::new(), 4u8);
    show!("f3"); let _ = f3(P { c: D(4), b: 8u8, a: D(3) }, Vec::<usize>::new(), 3u8);
    show!("f3"); let _ = f3((match Some((D(0), "yy")) { Some(v23) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(0), b: 0, c: D(10) } }), Vec::<usize>::new(), 8u8);
    show!("f4"); let _ = f4((match Some(D(2)) { Some(v24) => D(8), None => D(5) }));
    show!("f4"); let _ = f4((if false { let _ = Vec::<u8>::new(); D(7) } else { let _ = Vec::<usize>::new(); if true { let _ = Vec::<u8>::new();
    let v26 = |v25: u8| { show!(5usize); let mut v27: u8 = v25; ("", D(6)) }; let _ = v26(4u8); let _ = v26(4); } D(4) }));
    show!("f4"); let _ = f4(pick(true, D(7), D(5)));
    show!("f4"); let _ = f4((P { a: D(3), b: 3, c: D(13) }).a);
    show!("f5"); let _ = f5(E::A(D(4)), pick(true, 4usize, 2usize));
    show!("f5"); let _ = f5(E::A(D(5)), ((6usize + 8usize) % 60));
    show!("f5"); let _ = f5(E::A(D(7)), ((6usize + 3usize) % 60));
    show!("f5"); let _ = f5((if true { E::C } else { let mut v30: E = E::A(D(0)); E::B(7, true) }), 8usize);
}

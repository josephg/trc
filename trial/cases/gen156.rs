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
fn f0(a0: i32, a1: Vec<&'static str>, a2: (usize, u8)) -> bool {
    let mut v11: D = (match E::A(once(|| D(7))) { E::A(v1) => (match (if false { let v8: (i32, u8) = pick((match (match E::A(D(0)) { E::A(v4) => Some(Some(D(6))), E::B(v5, v6) if v6 => Some(Some(D(5))), _ => Some(None::<D>) }) { Some(v7) => (true || true), None => false }), (0, 5u8), (2, 1u8)); Some(D(7)) } else { let _ = D(7); let mut v9: usize = 2usize; None::<D> }) { Some(v10) => v10, None => D(5) }), E::B(v2, v3) if v3 => D(4), _ => D(6) });
    true
}
fn f1(a0: i32, a1: bool) -> u8 {
    (if ((6usize) < (4usize)) { 3u8 } else { 0u8 })
}
fn f2(a0: D) -> D {
    let v22: bool = pick(!true, ((match None::<E> { Some(v21) => true, None => false }) && true), true);
    a0
}
fn f3(a0: D, a1: (i32, i32), a2: P) -> i32 {
    (((6usize) as i32) * 8 % 20)
}
fn f4(a0: &'static str) -> u8 {
    if (({ true }) || true) { for v27 in 0..2u8 { show!(0u8);
if false { continue }     let mut v28: Option<usize> = Some(3usize); }
    let mut v29: Vec<Vec<D>> = Vec::<Vec<D>>::new(); } else { let _ = (4, 3u8); }
    4u8
}
fn f5() -> Vec<u8> {
    let _ = pick((match (if false { let v30: i32 = f3(mk(app(|_| 7u8, 5u8)), (2, 0), P { a: D(6), b: 6, c: D(16) }); let v31: D = D(4); E::B(7, true) } else { let mut v32: Option<P> = Some(P { a: D(1), b: 1, c: D(11) }); E::A(D(3)) }) { E::A(v33) => true, E::B(v34, v35) if v35 => v35, _ => true }), (true, 5u8), (true, 7u8));
    Vec::<u8>::new()
}
fn main() {
    show!("f0"); let _ = f0(once(|| 3), ({ let mut v12: Vec<&'static str> = Vec::new(); v12.push(""); v12 }), (7usize, 3u8));
    show!("f0"); let _ = f0(((4u8) as i32), ({ let mut v13: Vec<&'static str> = Vec::new(); v13.push(""); v13 }), (5usize, 4u8));
    show!("f0"); let _ = f0(((5 + 2) % 60), Vec::<&'static str>::new(), (4usize, 5u8));
    show!("f0"); let _ = f0(7, (match E::A(D(6)) { E::A(v14) => Vec::<&'static str>::new(), E::B(v15, v16) if v16 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }), (3usize, 3u8));
    show!("f1"); let _ = f1((match None::<Vec<u8>> { Some(v17) => 8, None => 6 }), false);
    show!("f1"); let _ = f1((if false { 1 } else { 5 }), true);
    show!("f1"); let _ = f1((match E::B(1, false) { E::A(v18) => 5, E::B(v19, v20) if v20 => 7, _ => 8 }), true);
    show!("f1"); let _ = f1(((8u8) as i32), ((8usize) < (4usize)));
    show!("f2"); let _ = f2((if false { D(5) } else { let _ = E::B(7, true); let _ = Vec::<E>::new(); D(2) }));
    show!("f2"); let _ = f2(pick(false, D(4), D(3)));
    show!("f2"); let _ = f2(D(3u8));
    show!("f2"); let _ = f2(D(3u8));
    show!("f3"); let _ = f3(pick(false, D(6), D(6)), (8, 5), P { a: D(1), b: 1, c: D(11) });
    show!("f3"); let _ = f3((match E::A(D(6)) { E::A(v23) => D(0), E::B(v24, v25) if v25 => D(4), _ => D(7) }), (1, 1), P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(D(8u8), pick(false, (0, 2), (8, 6)), P { a: D(3), b: 3, c: D(13) });
    show!("f3"); let _ = f3((if true { D(8) } else { let _ = (E::B(7, true), E::B(1, false)); let v26: D = D(3); D(7) }), (6, 8), P { a: D(7), b: 7, c: D(17) });
    show!("f4"); let _ = f4("yy");
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4(p(""));
    show!("f4"); let _ = f4(app(|_| "yy", 8u8));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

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
fn f0(a0: (&'static str, &'static str)) -> (u8, i32) {
    (risk(0u8), 4)
}
fn f1() -> (u8, u8) {
    (match (if true { Some(D(6)) } else { let _ = Vec::<D>::new(); let v3: E = E::A(D(0)); Some(D(5)) }) { Some(v4) => (1u8, 4u8), None => (3u8, 5u8) })
}
fn f2(a0: usize) -> i32 {
    show!(({ let mut v5: D = D(p((None::<D>).more())); (if true { for v6 in 0..2u8 { let v7: D = D(0);
    let mut v8: bool = true; } 7 } else { show!(a0); 5 }) }));
    7
}
fn f3() -> D {
    let mut v9: D = D(pick(true, 7u8, 6u8));
    v9
}
fn f4() -> Option<D> {
    let _ = (match pick(((2usize) < (3usize)), pick(true, E::A(D(3)), E::B(1, false)), E::C) { E::A(v10) => Some(4usize), E::B(v11, v12) if v12 => Some(4usize), _ => Some(3usize) });
    Some(D(8))
}
fn f5() -> i32 {
    let v20: bool = ((({ "yy" }).len()) < (if true { 2usize } else { let mut v19: usize = once(|| (match (match E::C { E::A(v13) => E::C, E::B(v14, v15) if v15 => E::B(1, false), _ => E::B(7, true) }) { E::A(v16) => 7usize, E::B(v17, v18) if v18 => ((2usize + 6usize) % 60), _ => 6usize })); 2usize }));
    2
}
fn main() {
    show!("f0"); let _ = f0(("", "yy"));
    show!("f0"); let _ = f0((match None::<&'static str> { Some(v1) => ("yy", ""), None => ("", "") }));
    show!("f0"); let _ = f0(("x", "yy"));
    show!("f0"); let _ = f0((if false { let v2: D = D(7); ("yy", "yy") } else { ("yy", "yy") }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((2usize) * 1usize % 20));
    show!("f2"); let _ = f2(((2u8) as usize));
    show!("f2"); let _ = f2(once(|| 6usize));
    show!("f2"); let _ = f2(((5u8) as usize));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

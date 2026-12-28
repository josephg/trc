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
fn f0(a0: u8, a1: (D, D)) -> u8 {
    let _ = pick((match (match E::B(1, false) { E::A(v1) => E::A(D(6)), E::B(v2, v3) if v3 => E::C, _ => E::C }) { E::A(v4) => ({ if let Some(v8) = (Some(4u8)).map(|v7| (v7, 6usize)) { if false { return 5u8; }
    for v9 in 0..3u8 { let _ = P { a: D(2), b: 2, c: D(12) };
if false { break }     let _ = P { a: D(3), b: 3, c: D(13) }; } } show!("yy"); true }), E::B(v5, v6) if v6 => true, _ => true }), (D(0), 0), (D(8), 5));
    6u8
}
fn f1(a0: usize, a1: E) -> Option<usize> {
    let mut v10: usize = (None::<usize>)?;
    if let Some(v15) = (match (match E::B(7, true) { E::A(v11) => Some(Some(7u8)), E::B(v12, v13) if v13 => Some(Some(7u8)), _ => Some(None::<u8>) }) { Some(v14) => v14, None => (if true { None::<u8> } else { Some(1u8) }) }) { if let Some(v16) = Some(1usize) { let mut v17: Vec<P> = Vec::<P>::new();
    for v18 in 0..4u8 { let mut v19: Vec<D> = Vec::<D>::new();
    let v20: E = E::C; } }
    let _ = P { a: D(2), b: 2, c: D(12) }; }
    None::<usize>
}
fn f2(a0: (E, usize), a1: E, a2: u8) -> i32 {
    let v22: &'static str = p("yy");
    0
}
fn f3(a0: usize, a1: Vec<i32>, a2: u8) -> Option<D> {
    Some((if false { let v23: D = D(4); let v24: (E, Vec<u8>) = (E::A(D(6)), Vec::<u8>::new()); D(6) } else { D(0) }))
}
fn f4() -> D {
    let mut v26: &'static str = p("");
    mk((D(6)).eat())
}
fn f5(a0: &'static str, a1: Vec<u8>) -> E {
    ({ E::B(7u8, true) })
}
fn main() {
    show!("f0"); let _ = f0(({ let _ = Vec::<i32>::new(); 0u8 }), (D(3), D(7)));
    show!("f0"); let _ = f0((if false { 4u8 } else { 8u8 }), (D(6), D(4)));
    show!("f0"); let _ = f0(((3u8) * 3u8 % 20), pick(true, (D(1), D(6)), (D(7), D(5))));
    show!("f0"); let _ = f0(((8u8 + 5u8) % 60), (D(3), D(2)));
    show!("f1"); let _ = f1(pick(true, 4usize, 5usize), E::A(D(3)));
    show!("f1"); let _ = f1(({ 4usize }), pick(true, E::C, E::C));
    show!("f1"); let _ = f1((match Some(false) { Some(v21) => 4usize, None => 5usize }), E::B(1, false));
    show!("f1"); let _ = f1(4usize, E::B(7, true));
    show!("f2"); let _ = f2((E::B(4, false), 3usize), E::A(D(6)), 0u8);
    show!("f2"); let _ = f2(app(|_| (E::A(D(0)), 8usize), 7u8), E::A(D(8)), 3u8);
    show!("f2"); let _ = f2((E::A(D(0)), 7usize), E::A(D(6)), 5u8);
    show!("f2"); let _ = f2(({ show!(1u8); (E::A(D(6)), 1usize) }), E::A(D(6)), 2u8);
    show!("f3"); let _ = f3(6usize, ({ let mut v25: Vec<i32> = Vec::new(); v25.push(4); v25 }), 6u8);
    show!("f3"); let _ = f3(5usize, Vec::<i32>::new(), 3u8);
    show!("f3"); let _ = f3(2usize, (if true { Vec::<i32>::new() } else { Vec::<i32>::new() }), 3u8);
    show!("f3"); let _ = f3(("yy").len(), Vec::<i32>::new(), 0u8);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p(""), (match E::A(D(0)) { E::A(v27) => Vec::<u8>::new(), E::B(v28, v29) if v29 => Vec::<u8>::new(), _ => Vec::<u8>::new() }));
    show!("f5"); let _ = f5(p("x"), Vec::<u8>::new());
    show!("f5"); let _ = f5((match Some(8u8) { Some(v30) => "", None => "" }), Vec::<u8>::new());
    show!("f5"); let _ = f5(({ "x" }), ({ let mut v31: Vec<u8> = Vec::new(); v31.push(0u8); v31 }));
}

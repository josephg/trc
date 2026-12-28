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
fn f0(a0: Option<usize>) -> D {
    D((match E::C { E::A(v1) => 5u8, E::B(v2, v3) if v3 => 6u8, _ => 5u8 }))
}
fn f1(a0: u8) -> Vec<usize> {
    once(|| ({ let _ = Vec::<D>::new(); Vec::<usize>::new() }))
}
fn f2(a0: u8) -> P {
    let mut v6: Vec<bool> = ({ let mut v5: Vec<bool> = Vec::new(); v5.push((true || false)); v5 });
    P { a: D(2), b: 2, c: D(12) }
}
fn f3(a0: &'static str) -> i32 {
    if let Some(v14) = Some((match E::A(D(3)) { E::A(v11) => E::C, E::B(v12, v13) if v13 => E::A(D(6)), _ => E::C })) { if (match v14 { E::A(v15) => false, E::B(v16, v17) if v17 => v17, _ => true }) { return 6; }
    for v18 in 0..2u8 {  } }
    8
}
fn f4(a0: u8, a1: D) -> Vec<u8> {
    for v22 in 0..2u8 { let mut v23: P = pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(8), b: 8, c: D(18) });
if true { continue }     let _ = E::B(1, false); }
    Vec::<u8>::new()
}
fn f5(a0: usize, a1: D, a2: usize) -> D {
    let mut v25: Option<u8> = Some(0u8);
    if ({ true }) { return D(8u8); }
    if !(match Some(D(5)) { Some(v26) => true, None => false }) { let v27: i32 = ((((7usize) as i32) + 3) % 60);
    v25 = None::<u8>; } else {  }
    D(7)
}
fn main() {
    show!("f0"); let _ = f0(Some(6usize));
    show!("f0"); let _ = f0(Some(1usize));
    show!("f0"); let _ = f0(Some(7usize));
    show!("f0"); let _ = f0((if true { let v4: Vec<&'static str> = Vec::<&'static str>::new(); let _ = (E::C, 0u8); None::<usize> } else { if true { let _ = P { a: D(6), b: 6, c: D(16) };
    let _ = Some(8u8); } else { let _ = E::C; } Some(3usize) }));
    show!("f1"); let _ = f1(risk(8u8));
    show!("f1"); let _ = f1((if true { show!(7u8); 4u8 } else { show!(1u8); let _ = Vec::<bool>::new(); 7u8 }));
    show!("f1"); let _ = f1(app(|_| 8u8, 3u8));
    show!("f1"); let _ = f1(3u8);
    show!("f2"); let _ = f2(once(|| 7u8));
    show!("f2"); let _ = f2((match Some(7) { Some(v7) => 0u8, None => 0u8 }));
    show!("f2"); let _ = f2((if true { 4u8 } else { 0u8 }));
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v8) => 3u8, E::B(v9, v10) if v10 => v9, _ => 0u8 }));
    show!("f3"); let _ = f3(app(|_| "x", 7u8));
    show!("f3"); let _ = f3((if false { "" } else { "" }));
    show!("f3"); let _ = f3("yy");
    show!("f3"); let _ = f3((match E::C { E::A(v19) => "x", E::B(v20, v21) if v21 => "", _ => "yy" }));
    show!("f4"); let _ = f4(0u8, D(1u8));
    show!("f4"); let _ = f4(risk(3u8), D(0u8));
    show!("f4"); let _ = f4(((6u8) * 3u8 % 20), pick(true, D(1), D(2)));
    show!("f4"); let _ = f4((match None::<Option<D>> { Some(v24) => 0u8, None => 8u8 }), D(3));
    show!("f5"); let _ = f5(((8usize + 2usize) % 60), D(3), 4usize);
    show!("f5"); let _ = f5(2usize, pick(false, D(6), D(6)), 4usize);
    show!("f5"); let _ = f5(1usize, once(|| D(5)), 0usize);
    show!("f5"); let _ = f5(pick(false, 3usize, 2usize), D(6), 1usize);
}

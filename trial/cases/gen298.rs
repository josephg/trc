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
fn f0(a0: Option<u8>, a1: Vec<i32>, a2: usize) -> i32 {
    let mut v1: usize = 1usize;
    pick(!true, 2, 2)
}
fn f1(a0: i32, a1: usize, a2: E) -> (D, u8) {
    let _ = ((None::<u8>).map(|v6| 1u8)).map(|v5| false);
    let v8 = |v7: u8| { let v9: D = mk(v7); let mut v10: u8 = v7; (match Some(Vec::<i32>::new()) { Some(v11) => D(2), None => D(1) }) }; let _ = v8(4u8); let _ = v8(6);
    (D(1), 2u8)
}
fn f2(a0: usize, a1: D) -> Vec<bool> {
    let v16 = |v15: u8| { ({ show!(p("x")); (if false { show!(f0(pick(!false, (Some(0u8)).map(|v17| 3u8), Some(3u8)), Vec::<i32>::new(), a0)); false } else { true }) }) }; let _ = v16(7u8); let _ = v16(5);
    Vec::<bool>::new()
}
fn f3(a0: &'static str) -> Vec<bool> {
    ({ let mut v28: Vec<bool> = Vec::new(); v28.push((true && false)); v28 })
}
fn f4(a0: &'static str) -> usize {
    (((0usize + 2usize) % 60) * 3usize % 20)
}
fn f5(a0: Vec<bool>, a1: E) -> P {
    let v32 = |v31: u8| { let v34 = |v33: u8| { let _ = (match (if true { E::C } else { show!(6u8); let mut v35: usize = 7usize; E::C }) { E::A(v36) => Vec::<P>::new(), E::B(v37, v38) if v38 => Vec::<P>::new(), _ => Vec::<P>::new() }); D(8) }; let _ = v34(3u8); let _ = v34(2); "x" }; let _ = v32(7u8); let _ = v32(3);
    P { a: D(1), b: 1, c: D(11) }
}
fn main() {
    show!("f0"); let _ = f0(Some(6u8), ({ let mut v2: Vec<i32> = Vec::new(); v2.push(3); v2 }), 6usize);
    show!("f0"); let _ = f0(Some(0u8), ({ let mut v3: Vec<i32> = Vec::new(); v3.push(0); v3 }), 8usize);
    show!("f0"); let _ = f0(Some(2u8), app(|_| Vec::<i32>::new(), 0u8), 7usize);
    show!("f0"); let _ = f0(Some(7u8), ({ let mut v4: Vec<i32> = Vec::new(); v4.push(5); v4 }), 7usize);
    show!("f1"); let _ = f1((match E::C { E::A(v12) => 7, E::B(v13, v14) if v14 => 3, _ => 7 }), 8usize, E::B(7, true));
    show!("f1"); let _ = f1(((7usize) as i32), 5usize, E::B(4, false));
    show!("f1"); let _ = f1(8, app(|_| 7usize, 5u8), E::C);
    show!("f1"); let _ = f1(((5usize) as i32), pick(true, 2usize, 2usize), E::B(7, true));
    show!("f2"); let _ = f2((match Some(D(0)) { Some(v18) => 8usize, None => 0usize }), D(0));
    show!("f2"); let _ = f2((match E::C { E::A(v19) => 7usize, E::B(v20, v21) if v21 => 2usize, _ => 5usize }), D(4));
    show!("f2"); let _ = f2(2usize, (match E::B(1, false) { E::A(v22) => D(4), E::B(v23, v24) if v24 => D(6), _ => D(5) }));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v25) => 8usize, E::B(v26, v27) if v27 => 6usize, _ => 4usize }), D(6));
    show!("f3"); let _ = f3(({ let mut v29: &'static str = "yy"; "" }));
    show!("f3"); let _ = f3(p("x"));
    show!("f3"); let _ = f3(p("x"));
    show!("f3"); let _ = f3((match Some(true) { Some(v30) => "", None => "yy" }));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4((if false { "" } else { show!(7u8); "yy" }));
    show!("f4"); let _ = f4(once(|| "x"));
    show!("f5"); let _ = f5(({ let mut v39: Vec<bool> = Vec::new(); v39.push(true); v39 }), E::B(5u8, false));
    show!("f5"); let _ = f5((if false { let mut v40: u8 = 8u8; Vec::<bool>::new() } else { Vec::<bool>::new() }), E::C);
    show!("f5"); let _ = f5((match E::C { E::A(v41) => Vec::<bool>::new(), E::B(v42, v43) if v43 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), E::C);
    show!("f5"); let _ = f5(({ let mut v44: Vec<bool> = Vec::new(); v44.push(false); v44 }), (match E::C { E::A(v45) => E::A(D(3)), E::B(v46, v47) if v47 => E::C, _ => E::B(1, false) }));
}

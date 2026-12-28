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
fn f0(a0: D) -> Option<u8> {
    pick((Some(true))?, Some(1u8), Some(1u8))
}
fn f1() -> Option<D> {
    let v2 = |v1: u8| { ({ let mut v3: Vec<u8> = Vec::new(); v3.push(v1); v3 }) }; let _ = v2(5u8); let _ = v2(0);
    let v24: Vec<usize> = ({ let mut v4: Vec<usize> = Vec::new(); v4.push(((({ let v6 = |v5: u8| { show!(({ if pick(true, (match E::A(D(0)) { E::A(v7) => false, E::B(v8, v9) if v9 => v9, _ => true }), (match E::B(7, true) { E::A(v10) => true, E::B(v11, v12) if v12 => v12, _ => true })) { show!(((match E::B(4, false) { E::A(v13) => 6, E::B(v14, v15) if v15 => 3, _ => (match None::<Option<u8>> { Some(v16) => 7, None => 7 }) }) as usize));
    show!((match E::A(mk(v5)) { E::A(v17) => ((app(|_| 5u8, 6u8)) as i32), E::B(v18, v19) if v19 => (match None::<&'static str> { Some(v20) => 1, None => 0 }), _ => app(|_| ((7usize) as i32), 4u8) })); } pick((match E::A(D(6)) { E::A(v21) => true, E::B(v22, v23) if v23 => v23, _ => true }), ((3usize) as i32), pick(false, 4, 5)) })); show!(v5); 7 }; let _ = v6(7u8); let _ = v6(4); 3usize }) + once(|| 0usize)) % 60)); v4 });
    if ({ true }) { return ({ if ({ true }) { return (Some(None::<D>))?; } Some(D(7)) }); }
    let _ = app(|_| E::B(1, false), 7u8);
    let mut v28: i32 = (if true { ((match E::C { E::A(v25) => 7, E::B(v26, v27) if v27 => 5, _ => 4 }) * 3 % 20) } else { pick(true, 8, 3) });
    None::<D>
}
fn f2(a0: u8) -> usize {
    if let Some(v29) = Some(None::<D>) { if true { return 1usize; }
    let _ = D(4); }
    8usize
}
fn f3() -> Vec<P> {
    ({ let mut v35: Vec<P> = Vec::new(); v35.push(P { c: D(7), b: 2u8, a: D(4) }); v35 })
}
fn f4(a0: Vec<i32>) -> u8 {
    if ((if true { 4 } else { 7 }) < 8) { let mut v36: &'static str = "x";
    let mut v37: P = P { a: D(5), b: 5, c: D(15) }; }
    0u8
}
fn f5() -> Vec<P> {
    ({ let mut v40: Vec<P> = Vec::new(); v40.push(P { c: D(3), b: 5u8, a: D(8) }); v40 })
}
fn main() {
    show!("f0"); let _ = f0(mk(6u8));
    show!("f0"); let _ = f0(app(|_| D(3), 1u8));
    show!("f0"); let _ = f0(D(1u8));
    show!("f0"); let _ = f0((if false { let _ = Vec::<E>::new(); D(1) } else { D(5) }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(risk(2u8));
    show!("f2"); let _ = f2(({ let v31 = |v30: u8| { let _ = E::C; true }; let _ = v31(7u8); let _ = v31(8); 0u8 }));
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v32) => 2u8, E::B(v33, v34) if v34 => 3u8, _ => 3u8 }));
    show!("f2"); let _ = f2(risk(6u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(Vec::<i32>::new());
    show!("f4"); let _ = f4((match Some(P { a: D(6), b: 6, c: D(16) }) { Some(v38) => Vec::<i32>::new(), None => Vec::<i32>::new() }));
    show!("f4"); let _ = f4(Vec::<i32>::new());
    show!("f4"); let _ = f4(({ let mut v39: Vec<i32> = Vec::new(); v39.push(5); v39 }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

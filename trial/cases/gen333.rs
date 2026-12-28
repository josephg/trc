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
fn f0(a0: D) -> Option<D> {
    let _ = (Some(({ let mut v1: Vec<P> = Vec::new(); v1.push(P { a: D(6), b: 6, c: D(16) }); v1 })))?;
    Some(D(2))
}
fn f1() -> usize {
    5usize
}
fn f2(a0: usize, a1: &'static str) -> Vec<E> {
    let mut v14: Vec<u8> = ({ let mut v3: Vec<u8> = Vec::new(); v3.push(app(|_| ({ let v5 = |v4: u8| { ({ let _ = pick(pick((match E::A(D(3)) { E::A(v7) => true, E::B(v8, v9) if v9 => false, _ => false }), (false && true), (match Some(1u8) { Some(v10) => true, None => true })), ({ let mut v11: Vec<&'static str> = Vec::new(); v11.push(a1); v11 }), ({ let mut v12: Vec<&'static str> = Vec::new(); v12.push("yy"); v12 })); let v13: D = D(2); Some(6u8) }).map(|v6| 3u8) }; let _ = v5(8u8); let _ = v5(6); 6u8 }), 7u8)); v3 });
    Vec::<E>::new()
}
fn f3(a0: &'static str) -> (&'static str, D) {
    (if (match None::<Vec<D>> { Some(v15) => false, None => true }) { let v17 = |v16: u8| { 6u8 }; let _ = v17(2u8); let _ = v17(3); ("yy", D(1)) } else { let mut v18: D = D(7); let mut v19: u8 = 7u8; ("", D(0)) })
}
fn f4(a0: Vec<D>, a1: E) -> bool {
    let mut v29: (D, i32) = ({ (match E::A(D(0)) { E::A(v20) => (match E::A(D(6)) { E::A(v23) => (D(1), 1), E::B(v24, v25) if v25 => (D(3), 4), _ => (D(4), 0) }), E::B(v21, v22) if v22 => (match a1 { E::A(v26) => (D(6), 4), E::B(v27, v28) if v28 => (D(6), 2), _ => (D(8), 1) }), _ => (D(5), 3) }) });
    show!(pick(!(8 < 3), pick((true || true), ({ if let Some(v30) = Some(E::B(4u8, true)) { let _ = mk(({ show!(({ ({ let v32 = |v31: u8| { p("yy") }; let _ = v32(6u8); let _ = v32(8); show!(p(((5usize) as u8))); a0.len() }) })); (if false { if (4 == 4) { return !true; } 4u8 } else { 4u8 }) }));
    let mut v33: D = D(1); } 7usize }), 4usize), 6usize));
    true
}
fn f5(a0: usize) -> Option<D> {
    let v41: Vec<u8> = ({ let mut v40: Vec<u8> = Vec::new(); v40.push(((risk(4u8)) * 8u8 % 20)); v40 });
    Some(D(7))
}
fn main() {
    show!("f0"); let _ = f0(D(8u8));
    show!("f0"); let _ = f0((match Some(D(0)) { Some(v2) => D(5), None => D(0) }));
    show!("f0"); let _ = f0(D(1u8));
    show!("f0"); let _ = f0((P { a: D(8), b: 8, c: D(18) }).a);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, 0usize, 0usize), "yy");
    show!("f2"); let _ = f2(8usize, p(""));
    show!("f2"); let _ = f2((if false { show!(true); 3usize } else { 1usize }), "x");
    show!("f2"); let _ = f2(((0usize + 7usize) % 60), "x");
    show!("f3"); let _ = f3(({ "yy" }));
    show!("f3"); let _ = f3(app(|_| "yy", 8u8));
    show!("f3"); let _ = f3(p("yy"));
    show!("f3"); let _ = f3(p(""));
    show!("f4"); let _ = f4(({ let mut v34: Vec<D> = Vec::new(); v34.push(D(0)); v34 }), app(|_| E::B(1, false), 0u8));
    show!("f4"); let _ = f4(({ let mut v35: Vec<D> = Vec::new(); v35.push(D(0)); v35 }), E::A(D(2)));
    show!("f4"); let _ = f4(Vec::<D>::new(), E::A(D(7)));
    show!("f4"); let _ = f4(({ let mut v36: Vec<D> = Vec::new(); v36.push(D(3)); v36 }), (match E::B(1, false) { E::A(v37) => E::C, E::B(v38, v39) if v39 => E::B(7, true), _ => E::A(D(0)) }));
    show!("f5"); let _ = f5(8usize);
    show!("f5"); let _ = f5(5usize);
    show!("f5"); let _ = f5(((4u8) as usize));
    show!("f5"); let _ = f5(2usize);
}

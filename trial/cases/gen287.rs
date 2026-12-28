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
fn f0(a0: i32, a1: &'static str) -> (usize, i32) {
    let v5: u8 = (match Some(Some(5u8)) { Some(v1) => ((match Some(4u8) { Some(v2) => 7u8, None => 4u8 }) * 6u8 % 20), None => (((if true { for v3 in 0..4u8 { show!(a1); } 5u8 } else { let mut v4: i32 = ((6usize) as i32); 3u8 }) + p(1u8)) % 60) });
    for v6 in 0..3u8 { let v7: i32 = a0;
    let v9 = |v8: u8| { let v11: ((u8, u8), u8) = ((once(|| 7u8), risk(v6)), risk((match Some((2usize, false)) { Some(v10) => v5, None => v5 }))); let mut v12: (bool, (u8, u8)) = (({ (7 < a0) }), (((1u8 + 8u8) % 60), risk(7u8))); ({ v6 }) }; let _ = v9(8u8); let _ = v9(1); }
    let v14 = |v13: u8| { for v15 in 0..4u8 { show!(v13); } a1.len() }; let _ = v14(8u8); let _ = v14(1);
    let v16: (u8, usize) = (2u8, (a0 as usize));
    show!(((match Some(a0) { Some(v17) => (match Some(8usize) { Some(v18) => 1usize, None => 8usize }), None => ((4usize + 3usize) % 60) }) as i32));
    let _ = (if !(v5 < v5) { let mut v19: i32 = a0; (v19, v5) } else { (a0, app(|_| 8u8, 6u8)) });
    let mut v20: (bool, u8) = pick((({ true }) || ((0usize) == (0usize))), ((true || false), 3u8), app(|_| (false, 8u8), 0u8));
    (a1.len(), 8)
}
fn f1(a0: u8, a1: bool, a2: (i32, i32)) -> i32 {
    let mut v25: Option<&'static str> = ((match Some((4u8, 2u8)) { Some(v24) => None::<u8>, None => Some(4u8) }).map(|v23| a0)).map(|v22| ({ once(|| "") }));
    if let Some(v26) = Some(a0) { show!(5usize);
    if let Some(v27) = Some(7usize) { let v29 = |v28: u8| { let mut v30: i32 = 4; 1u8 }; let _ = v29(0u8); let _ = v29(8);
    v25 = v25; } }
    7
}
fn f2(a0: usize, a1: Option<u8>, a2: usize) -> u8 {
    ((({ let v32: &'static str = "yy"; for v33 in 0..4u8 { let mut v34: &'static str = v32;
if true { break }     if false { let mut v35: u8 = 4u8;
    if false { let mut v36: (Option<&'static str>, usize) = (Some("yy"), 3usize);
    show!(1usize); } else { let mut v37: usize = a0; } } } 4u8 }) + 7u8) % 60)
}
fn f3() -> &'static str {
    once(|| p("yy"))
}
fn f4(a0: u8, a1: u8, a2: u8) -> u8 {
    a0
}
fn f5(a0: Option<&'static str>, a1: i32) -> i32 {
    if ((8u8) < (0u8)) { return pick(true, a1, 0); }
    a1
}
fn main() {
    show!("f0"); let _ = f0(((8usize) as i32), ({ let mut v21: bool = true; "" }));
    show!("f0"); let _ = f0(((2 + 2) % 60), "yy");
    show!("f0"); let _ = f0(((1usize) as i32), p("x"));
    show!("f0"); let _ = f0(((0usize) as i32), p(""));
    show!("f1"); let _ = f1(risk(7u8), (false && false), (1, 5));
    show!("f1"); let _ = f1(((6u8 + 3u8) % 60), true, (6, 0));
    show!("f1"); let _ = f1((match None::<u8> { Some(v31) => 4u8, None => 5u8 }), false, (5, 0));
    show!("f1"); let _ = f1(risk(2u8), pick(true, false, false), (5, 6));
    show!("f2"); let _ = f2(("x").len(), Some(1u8), 6usize);
    show!("f2"); let _ = f2(2usize, Some(0u8), 3usize);
    show!("f2"); let _ = f2((match Some(0u8) { Some(v38) => 3usize, None => 1usize }), None::<u8>, 3usize);
    show!("f2"); let _ = f2(8usize, None::<u8>, 2usize);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(p(1u8), ((7u8) * 8u8 % 20), 2u8);
    show!("f4"); let _ = f4(risk(7u8), once(|| 8u8), 6u8);
    show!("f4"); let _ = f4(((0u8) * 2u8 % 20), ((8u8 + 6u8) % 60), 2u8);
    show!("f4"); let _ = f4(((2u8 + 6u8) % 60), 2u8, 3u8);
    show!("f5"); let _ = f5(Some("x"), ((6u8) as i32));
    show!("f5"); let _ = f5((match Some((1usize, 3)) { Some(v39) => Some(""), None => Some("x") }), 2);
    show!("f5"); let _ = f5((Some(1u8)).map(|v40| "yy"), 1);
    show!("f5"); let _ = f5(Some("yy"), pick(false, 3, 1));
}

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
fn f0(a0: usize, a1: &'static str) -> (usize, usize) {
    let v2 = |v1: u8| { v1 }; let _ = v2(6u8); let _ = v2(1);
    (if (1 < 1) { show!(7); (7usize, 7usize) } else { let v4 = |v3: u8| { let mut v5: u8 = 3u8; a1 }; let _ = v4(4u8); let _ = v4(6); let v7 = |v6: u8| { if false { let v9 = |v8: u8| { if false { show!(v8); } 6 }; let _ = v9(5u8); let _ = v9(3);
    let v11 = |v10: u8| { show!(0u8); false }; let _ = v11(8u8); let _ = v11(0); } 8u8 }; let _ = v7(5u8); let _ = v7(5); (2usize, 4usize) })
}
fn f1() -> i32 {
    if ((4u8) < (0u8)) { return 6; }
    show!(app(|_| app(|_| 2usize, 7u8), 2u8));
    if !true { return ({ if let Some(v16) = (match Some(4) { Some(v13) => Some(5u8), None => None::<u8> }).map(|v12| ({ let v15 = |v14: u8| { (5, 6usize) }; let _ = v15(4u8); let _ = v15(1); Some(3usize) })) { if let Some(v17) = Some((8usize, 2usize)) { for v18 in 0..2u8 { let v19: Option<Option<i32>> = Some(Some(3));
if false { break }     let v20: usize = 2usize; }
    if true { for v21 in 0..3u8 { show!(true); }
    if true { show!(5u8);
    let v22: (usize, bool) = (7usize, true); } } } } if let Some(v23) = Some(6u8) { let v24: u8 = 8u8; } 1 }); }
    0
}
fn f2(a0: bool) -> bool {
    let v26: bool = (8 < ((if a0 { let v25: usize = (((p("x")).len() + ((((4u8) as usize) + ((2usize + 4usize) % 60)) % 60)) % 60); v25 } else { 0usize }) as i32));
    show!((((({ let v28 = |v27: u8| { let mut v36: i32 = (match (if (4 == 1) { (Some(4u8)).map(|v29| 8usize) } else { let mut v34: Option<bool> = ({ for v30 in 0..3u8 { let v32 = |v31: u8| { show!((v30 * 1u8 % 20)); app(|_| p("x"), 2u8) }; let _ = v32(7u8); let _ = v32(0);
if a0 { break }     let mut v33: u8 = once(|| v27); } show!(8usize); Some(true) }); None::<usize> }) { Some(v35) => 2, None => 7 }); 1 }; let _ = v28(7u8); let _ = v28(0); 1usize }) + 1usize) % 60) as i32));
    v26
}
fn f3(a0: (i32, u8), a1: bool, a2: u8) -> &'static str {
    let v37: u8 = a2;
    let mut v38: &'static str = p("");
    let mut v42: (u8, u8) = ((match (if true { for v39 in 0..3u8 { show!(pick(f2(a1), a2, v37));
    show!(once(|| a1)); } if pick(false, false, false) { return v38; } Some(true) } else { Some(false) }) { Some(v40) => v37, None => (match None::<&'static str> { Some(v41) => 6u8, None => 0u8 }) }), a2);
    show!(p(""));
    let mut v43: usize = (p("x")).len();
    let v45 = |v44: u8| { v37 }; let _ = v45(0u8); let _ = v45(0);
    if (match (None::<u8>).map(|v46| 7u8) { Some(v47) => a1, None => (a2 < (8u8)) }) { let v48: bool = a1;
    let mut v49: usize = ((if false { 2usize } else { v43 }) * 3usize % 20); }
    let mut v50: u8 = p(a2);
    p("x")
}
fn f4(a0: u8) -> (usize, u8) {
    if ((if false { 1usize } else { let v54 = |v53: u8| { let mut v55: u8 = v53; let mut v56: Option<(bool, bool)> = Some((true, false)); None::<u8> }; let _ = v54(0u8); let _ = v54(5); let mut v57: (i32, u8) = (6, 0u8); 5usize }) < (5usize)) { let v58: bool = false;
    if let Some(v59) = Some(0usize) { let mut v60: (u8, (u8, bool)) = (5u8, (4u8, false));
    let mut v61: u8 = 2u8; } }
    (4usize, 0u8)
}
fn f5(a0: u8) -> (bool, bool) {
    show!((if pick(!false, f2(false), (true || true)) { (((6usize) as i32) as u8) } else { let mut v64: (usize, u8) = (7usize, 6u8); let v65: &'static str = ""; a0 }));
    (true, false)
}
fn main() {
    show!("f0"); let _ = f0(((6u8) as usize), p(""));
    show!("f0"); let _ = f0((if true { 0usize } else { 6usize }), "x");
    show!("f0"); let _ = f0(6usize, p(""));
    show!("f0"); let _ = f0(((8usize + 3usize) % 60), "yy");
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(({ false }));
    show!("f2"); let _ = f2((true || true));
    show!("f2"); let _ = f2(pick(true, false, false));
    show!("f2"); let _ = f2((2 < 3));
    show!("f3"); let _ = f3((6, 6u8), false, 5u8);
    show!("f3"); let _ = f3((7, 3u8), true, 2u8);
    show!("f3"); let _ = f3(({ let v51: u8 = 0u8; show!(3); (6, 7u8) }), false, 2u8);
    show!("f3"); let _ = f3((match Some(4) { Some(v52) => (2, 8u8), None => (2, 1u8) }), true, 0u8);
    show!("f4"); let _ = f4((if true { if false { show!(true);
    let _ = (4, 3u8); } 7u8 } else { let mut v62: i32 = 0; let mut v63: usize = 2usize; 0u8 }));
    show!("f4"); let _ = f4(8u8);
    show!("f4"); let _ = f4(3u8);
    show!("f4"); let _ = f4(((7u8) * 3u8 % 20));
    show!("f5"); let _ = f5(((4u8) * 8u8 % 20));
    show!("f5"); let _ = f5((match Some(8u8) { Some(v66) => 0u8, None => 6u8 }));
    show!("f5"); let _ = f5(1u8);
    show!("f5"); let _ = f5(((8usize) as u8));
}

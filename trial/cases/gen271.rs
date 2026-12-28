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
fn f0(a0: u8) -> i32 {
    let _ = ({ let mut v1: (bool, usize) = (((7 < 5) && (true || false)), (((3 + 6) % 60) as usize)); Some(6usize) });
    5
}
fn f1(a0: u8, a1: bool, a2: &'static str) -> bool {
    pick(((6usize) < (7usize)), a1, a1)
}
fn f2(a0: (usize, usize)) -> (u8, u8) {
    if (false || true) { return (3u8, 2u8); }
    show!(({ show!((if f1(risk(3u8), ((6u8) < (1u8)), p("yy")) { let v4: &'static str = p(""); 4usize } else { for v5 in 0..2u8 { show!((match Some(p("x")) { Some(v6) => pick(pick(false, true, true), v6, v6), None => p("yy") }));
    if let Some(v7) = pick(!true, Some((1u8, "yy")), Some((0u8, "yy"))) {  } } app(|_| 1usize, 1u8) })); let mut v8: u8 = 5u8; ((8usize) * 1usize % 20) }));
    let mut v9: usize = (p("yy")).len();
    let mut v10: (usize, (usize, u8)) = (v9, (v9, risk(4u8)));
    v10 = v10;
    show!((match once(|| (None::<u8>).map(|v11| 8u8)) { Some(v12) => (v12 == ((3u8) * 5u8 % 20)), None => app(|_| f1(4u8, true, "x"), 1u8) }));
    if (true && false) { return ({ if let Some(v13) = None::<bool> { show!((match (Some(2u8)).map(|v14| Some(3)) { Some(v15) => v13, None => v13 }));
    let mut v16: u8 = (4 as u8); } v9 = (v9 + p(1usize)) % 50; (4u8, 2u8) }); }
    v9 = (v9 + (match None::<u8> { Some(v17) => v9, None => v9 })) % 50;
    if (v9 < ((0usize) * 2usize % 20)) { show!(!(!(f1(1u8, true, "yy"))));
    let v19 = |v18: u8| { if (match (match None::<(i32, u8)> { Some(v20) => None::<usize>, None => Some(5usize) }) { Some(v21) => (v9 == v9), None => ((8u8) == (1u8)) }) { let v22: &'static str = p("");
    let _ = app(|_| once(|| (7u8, "yy")), 7u8); } else { let mut v23: &'static str = p("x"); } (if !false { p("yy") } else { p("x") }) }; let _ = v19(2u8); let _ = v19(8); }
    v9 = (v9 + p(v9)) % 50;
    if ({ if let Some(v26) = ((Some(6u8)).map(|v25| 3u8)).map(|v24| p(v24)) { let mut v27: u8 = v26;
    if let Some(v28) = Some(pick(false, "yy", "x")) { let v29: i32 = 3;
    v10 = v10; } } (if true { let v30: Option<u8> = ({ Some(once(|| 8u8)) }); v9 = ({ if f1(8u8, true, "x") { return (6u8, 5u8); } ((3usize + 6usize) % 60) }); false } else { true }) }) { if let Some(v31) = pick((3 < 2), once(|| Some(1usize)), Some(6usize)) { if ((match Some(true) { Some(v32) => v32, None => true }) && (f1(8u8, false, ""))) { if let Some(v34) = (match Some(6u8) { Some(v33) => Some(""), None => pick(true, Some("x"), Some("")) }) { v10 = (((v9 + { v9 = 3usize; v9 }) % 90), ({ show!((v31 == v9)); (5usize, 6u8) }));
    let v35: &'static str = "yy"; } } else { let mut v36: usize = 2usize; }
    v9 = v9; }
    let v38 = |v37: u8| { Some(8u8) }; let _ = v38(3u8); let _ = v38(2); } else { let v39: u8 = 2u8; }
    (6u8, 5u8)
}
fn f3(a0: Option<u8>, a1: i32, a2: Option<&'static str>) -> u8 {
    if let Some(v40) = a0 { if let Some(v42) = a0.map(|v41| (v40, 8usize)) { let v43: &'static str = p("yy"); } }
    let mut v44: (i32, usize) = ((a1 * 8 % 20), (((2usize + 0usize) % 60) * 7usize % 20));
    v44 = v44;
    v44 = v44;
    let _ = (((1usize) * 7usize % 20), p(""));
    let v45: (usize, u8) = (app(|_| 5usize, 4u8), risk(2u8));
    let v59: &'static str = ({ for v46 in 0..2u8 { let _ = ({ v44 = (((6usize) as i32), ((3usize + 5usize) % 60)); let mut v55: i32 = (if app(|_| ((2u8) == (6u8)), 4u8) { a1 } else { for v47 in 0..3u8 { show!(app(|_| v46, 5u8));
if app(|_| true, 3u8) { break }     for v48 in 0..4u8 { v44 = v44;
    let mut v49: bool = true; } } for v50 in 0..2u8 { let v51: &'static str = "";
    if let Some(v52) = Some(8usize) { let v53: &'static str = v51;
    let v54: bool = false; } } 1 }); (4u8, true) });
    if true { let mut v56: bool = true;
    let v58 = |v57: u8| { "yy" }; let _ = v58(5u8); let _ = v58(0); } } "yy" });
    4u8
}
fn f4(a0: (bool, usize), a1: usize) -> Option<&'static str> {
    (once(|| Some(None::<&'static str>)))?
}
fn f5(a0: u8, a1: (usize, bool), a2: usize) -> (u8, bool) {
    if (a0 == a0) { return (if false { (7u8, false) } else { if once(|| true) { return (0u8, true); } (7u8, false) }); }
    show!(p("x"));
    (a0, true)
}
fn main() {
    show!("f0"); let _ = f0(((2u8 + 2u8) % 60));
    show!("f0"); let _ = f0(((6u8) * 3u8 % 20));
    show!("f0"); let _ = f0(risk(4u8));
    show!("f0"); let _ = f0((match None::<(u8, usize)> { Some(v2) => 4u8, None => 6u8 }));
    show!("f1"); let _ = f1(risk(1u8), !false, "x");
    show!("f1"); let _ = f1(once(|| 7u8), !false, "yy");
    show!("f1"); let _ = f1(0u8, !false, "");
    show!("f1"); let _ = f1((match Some(("", 3usize)) { Some(v3) => 2u8, None => 1u8 }), false, "yy");
    show!("f2"); let _ = f2((2usize, 7usize));
    show!("f2"); let _ = f2((0usize, 6usize));
    show!("f2"); let _ = f2((8usize, 0usize));
    show!("f2"); let _ = f2((0usize, 7usize));
    show!("f3"); let _ = f3(Some(2u8), (if true { 7 } else { let mut v60: usize = 8usize; 0 }), Some("yy"));
    show!("f3"); let _ = f3(Some(4u8), ((6u8) as i32), Some("x"));
    show!("f3"); let _ = f3(Some(7u8), (match Some(2usize) { Some(v61) => 0, None => 4 }), None::<&'static str>);
    show!("f3"); let _ = f3((match None::<bool> { Some(v62) => Some(4u8), None => Some(1u8) }), 8, Some(""));
    show!("f4"); let _ = f4((false, 3usize), 3usize);
    show!("f4"); let _ = f4((true, 5usize), 0usize);
    show!("f4"); let _ = f4((if true { show!(4u8); show!(4usize); (true, 7usize) } else { let v63: (i32, i32) = (3, 5); let v64: bool = true; (true, 2usize) }), 3usize);
    show!("f4"); let _ = f4((true, 5usize), 6usize);
    show!("f5"); let _ = f5((match Some(false) { Some(v65) => 0u8, None => 5u8 }), (2usize, true), 3usize);
    show!("f5"); let _ = f5(p(1u8), ({ for v66 in 0..3u8 {  } (3usize, false) }), 1usize);
    show!("f5"); let _ = f5((2 as u8), (5usize, false), 6usize);
    show!("f5"); let _ = f5(({ 4u8 }), (8usize, true), 4usize);
}

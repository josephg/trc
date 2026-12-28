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
fn f0(a0: &'static str, a1: i32) -> i32 {
    if (if true { let v2 = |v1: u8| { show!(v1); 4usize }; let _ = v2(4u8); let _ = v2(4); true } else { false }) { return a1; }
    2
}
fn f1() -> &'static str {
    show!(p(""));
    let mut v6: bool = ({ (((7u8) == (7u8)) || (0 < 3)) });
    v6 = (match Some(5u8) { Some(v7) => (v6 && v6), None => pick(v6, v6, v6) });
    let v8: usize = 4usize;
    if let Some(v10) = (Some(5u8)).map(|v9| v9) { if let Some(v11) = pick((v6 && v6), Some((6u8, 4u8)), pick(v6, Some((3u8, 1u8)), None::<(u8, u8)>)) { show!(p("yy"));
    if ((p(3u8)) == (risk(6u8))) { let mut v12: Option<(bool, u8)> = Some(app(|_| (true, 1u8), 1u8));
    if let Some(v13) = pick(v6, Some(5u8), Some(3u8)) { let v14: Option<u8> = Some(v10); } } else { for v15 in 0..2u8 { if let Some(v16) = Some((v15, v10)) { if let Some(v17) = app(|_| Some(""), 1u8) { for v18 in 0..3u8 { let v20 = |v19: u8| { let mut v21: (u8, bool) = (3u8, true); let v23 = |v22: u8| { if v6 { show!(1u8);
    let v24: u8 = v15; } else { show!(7usize); } 1u8 }; let _ = v23(4u8); let _ = v23(8); (true, true) }; let _ = v20(0u8); let _ = v20(1);
    let v25: (usize, u8) = (6usize, 0u8); }
    let v27 = |v26: u8| { let v29 = |v28: u8| { let mut v30: u8 = v15; (6, false) }; let _ = v29(7u8); let _ = v29(8); v8 }; let _ = v27(5u8); let _ = v27(3); }
    let v32 = |v31: u8| { true }; let _ = v32(8u8); let _ = v32(0); }
    let mut v33: (u8, &'static str) = (4u8, "x"); } } }
    if true { v6 = v6;
    show!(v8); } else { if let Some(v34) = Some(6) { let _ = (6u8, 2u8);
    if v6 { if v6 { v6 = true;
    let v35: i32 = 3; } else { let _ = Some(4u8); }
    show!(0usize); } } } }
    "x"
}
fn f2(a0: u8, a1: (u8, i32)) -> &'static str {
    if let Some(v39) = (match pick(true, Some((false, 5usize)), Some((false, 0usize))) { Some(v36) => (Some(6u8)).map(|v37| 2u8), None => (match Some("x") { Some(v38) => Some(3u8), None => None::<u8> }) }) { let _ = (pick(((8u8) == (7u8)), (true || false), ((1u8) < v39)), pick(((3usize) < (3usize)), (false && false), ({ let v41 = |v40: u8| { ((if true { 6 } else { let v42: u8 = v39; 8 }) * 6 % 20) }; let _ = v41(5u8); let _ = v41(5); false })));
    if let Some(v43) = None::<bool> { for v44 in 0..2u8 { if let Some(v45) = None::<u8> { if true { if let Some(v46) = Some((2u8, "")) { show!("yy"); }
    if let Some(v47) = None::<&'static str> { show!(a0);
    show!(8); } } }
if true { continue }     let v48: Option<u8> = Some(8u8); } } }
    ""
}
fn f3(a0: (&'static str, usize)) -> u8 {
    ((2u8 + 3u8) % 60)
}
fn f4() -> Option<&'static str> {
    pick(app(|_| true, 4u8), Some("x"), Some(""))
}
fn f5(a0: &'static str, a1: i32) -> i32 {
    let v52: usize = ((pick(((0usize) == (4usize)), (match Some(4u8) { Some(v51) => 6, None => a1 }), once(|| a1))) as usize);
    a1
}
fn main() {
    show!("f0"); let _ = f0(p("yy"), (match None::<i32> { Some(v3) => v3, None => 4 }));
    show!("f0"); let _ = f0(p(""), 4);
    show!("f0"); let _ = f0(p(""), (if false { if true { let mut v4: bool = false;
    show!(8usize); } 6 } else { let _ = (7u8, 3); let mut v5: ((bool, usize), Option<u8>) = ((false, 8usize), Some(5u8)); 0 }));
    show!("f0"); let _ = f0(p("x"), 3);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((6u8 + 0u8) % 60), (5u8, 1));
    show!("f2"); let _ = f2(once(|| 8u8), (if true { let _ = Some(7); let v49: ((u8, u8), (i32, i32)) = ((5u8, 8u8), (1, 1)); (1u8, 3) } else { let mut v50: (&'static str, &'static str) = ("x", ""); (7u8, 0) }));
    show!("f2"); let _ = f2(app(|_| 2u8, 4u8), (2u8, 2));
    show!("f2"); let _ = f2(((4usize) as u8), (8u8, 1));
    show!("f3"); let _ = f3(("", 1usize));
    show!("f3"); let _ = f3(pick(true, ("", 7usize), ("", 8usize)));
    show!("f3"); let _ = f3(once(|| ("yy", 5usize)));
    show!("f3"); let _ = f3(("x", 8usize));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match Some(1usize) { Some(v53) => "x", None => "" }), 3);
    show!("f5"); let _ = f5(p("x"), 3);
    show!("f5"); let _ = f5(p("yy"), ((5 + 3) % 60));
    show!("f5"); let _ = f5(pick(true, "x", ""), 5);
}

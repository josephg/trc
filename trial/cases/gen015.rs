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
fn f0(a0: Option<u8>, a1: Option<bool>, a2: i32) -> u8 {
    let v1: (u8, i32) = (1u8, a2);
    8u8
}
fn f1(a0: u8, a1: &'static str) -> Option<u8> {
    let v7: Option<(i32, usize)> = ({ let mut v5: bool = true; let mut v6: u8 = 3u8; Some((8, 0usize)) });
    Some(3u8)
}
fn f2(a0: (u8, &'static str)) -> usize {
    if (if true { if ((1u8) < (7u8)) { return 5usize; } show!((((((0usize + 0usize) % 60) + ({ 3usize })) % 60) as i32)); true } else { false }) { let mut v17: u8 = ({ let mut v16: ((bool, u8), i32) = once(|| ((true, 8u8), ({ let v14: Option<i32> = ({ let v12 = |v11: u8| { let mut v13: u8 = v11; (true, 3u8) }; let _ = v12(8u8); let _ = v12(3); Some(1) }); let v15: Option<(bool, &'static str)> = None::<(bool, &'static str)>; 2 }))); 4u8 });
    if true { return 2usize; } }
    7usize
}
fn f3() -> &'static str {
    p("")
}
fn f4(a0: Option<u8>, a1: bool) -> &'static str {
    p("")
}
fn f5(a0: (bool, u8), a1: Option<u8>, a2: bool) -> u8 {
    for v22 in 0..2u8 { show!(a2);
    for v23 in 0..4u8 { let mut v42: (usize, (u8, u8)) = (if !((1usize) == (2usize)) { (if a2 { if a2 { if (v23 < v23) { show!(({ show!(((v23 + v23) % 60)); 8u8 }));
    if (v23 == (once(|| 1u8))) { if let Some(v26) = Some(({ let mut v24: u8 = ((v23 + (((v22 * 5u8 % 20) + f0(a1, Some(false), 6)) % 60)) % 60); let mut v25: u8 = v24; 0usize })) { let _ = (v22, !(a2 && true));
    let v27: u8 = pick(a2, v22, v22); } } else { if once(|| (false || true)) { show!(8usize); } } }
    if let Some(v28) = None::<i32> { let mut v29: usize = 3usize;
    let v30: u8 = v22; } } for v31 in 0..3u8 { if a2 { if a2 { let mut v32: ((bool, &'static str), bool) = ((false, "x"), false);
    show!(a2); } else {  }
    if let Some(v33) = Some(Some(3u8)) { let v35 = |v34: u8| { let v36: bool = true; None::<bool> }; let _ = v35(7u8); let _ = v35(1); } }
    let v37: i32 = 4; } (6usize, (6u8, 3u8)) } else { let v39 = |v38: u8| { let mut v40: (&'static str, &'static str) = ("x", ""); a0 }; let _ = v39(4u8); let _ = v39(6); let _ = (6usize, 2usize); (5usize, (5u8, 1u8)) }) } else { let mut v41: &'static str = "x"; show!(3); (8usize, (8u8, 8u8)) });
    if let Some(v43) = None::<i32> { let mut v44: u8 = 4u8;
    if let Some(v45) = Some(8u8) { show!(""); } } } }
    8u8
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v2: (Option<usize>, bool) = (None::<usize>, false); Some(6u8) }), None::<bool>, 5);
    show!("f0"); let _ = f0((Some(8u8)).map(|v3| 1u8), None::<bool>, 4);
    show!("f0"); let _ = f0((Some(1u8)).map(|v4| v4), Some(false), 7);
    show!("f0"); let _ = f0(Some(7u8), once(|| None::<bool>), 2);
    show!("f1"); let _ = f1(({ show!(8); 8u8 }), "x");
    show!("f1"); let _ = f1((if true { let mut v8: bool = false; 6u8 } else { let mut v9: bool = false; let _ = Some(8u8); 0u8 }), "yy");
    show!("f1"); let _ = f1(app(|_| 1u8, 5u8), p(""));
    show!("f1"); let _ = f1(risk(0u8), (match Some(3usize) { Some(v10) => "yy", None => "yy" }));
    show!("f2"); let _ = f2((if false { if false { let _ = (3usize, 0);
    let mut v18: usize = 2usize; } else { show!(8usize); } (6u8, "yy") } else { if true { if true { show!(8);
    let mut v19: (&'static str, Option<bool>) = ("", Some(false)); } else { show!(true); } } (6u8, "") }));
    show!("f2"); let _ = f2((0u8, ""));
    show!("f2"); let _ = f2((2u8, "yy"));
    show!("f2"); let _ = f2((0u8, "yy"));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(false, Some(5u8), None::<u8>), false);
    show!("f4"); let _ = f4((if false { let mut v20: &'static str = "x"; Some(6u8) } else { Some(0u8) }), true);
    show!("f4"); let _ = f4((None::<u8>).map(|v21| v21), false);
    show!("f4"); let _ = f4(Some(8u8), ((0usize) < (8usize)));
    show!("f5"); let _ = f5((true, 1u8), Some(4u8), true);
    show!("f5"); let _ = f5((false, 6u8), None::<u8>, false);
    show!("f5"); let _ = f5((true, 1u8), app(|_| Some(8u8), 7u8), true);
    show!("f5"); let _ = f5((false, 3u8), f1(5u8, "yy"), true);
}

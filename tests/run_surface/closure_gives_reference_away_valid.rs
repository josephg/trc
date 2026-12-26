fn any<T>() -> T { loop {} } fn go<T, F: FnOnce() -> T>(f: F) -> T { f() }
fn a1(x: &mut u8) -> &mut u8 { let l = move || x; l() }
fn a2(x: &mut u8) -> &mut u8 { let l = Some(move || x).map(|f| f()); l.unwrap() }
fn a3(x: &mut u8) -> &mut u8 { let l = Some(move || x).map(|f| { let y = f(); y }); l.unwrap() }
fn a5(x: &mut u8) { let l = Some(move || *x += 1).map(|mut f| f()); }
fn a6(x: String) -> String { Some(move || x).map(|f| f()).unwrap() }
fn a8(x: &mut u8) -> &mut u8 { let l = Some(move || { let y = x; y }).map(|f| f()); l.unwrap() }
fn a9(x: &mut u8) -> &mut u8 { let c = Some(move || x); if let Some(f) = c { f() } else { loop {} } }
fn a10(x: &mut u8) -> &mut u8 { let l = Some(move || return x).map(|f| f()); l.unwrap() }
fn a12(x: &mut u8) -> &mut u8 { let l = go(move || x); l }
fn a13(x: &mut u8) -> &mut u8 { let l = go(|| x); l }
fn a14(x: &mut u8) -> &u8 { let l = go(|| &*x); l }
fn a15(x: &mut u8, c: bool) -> &mut u8 { let l = Some(move || if c { x } else { loop {} }).map(|f| f()); l.unwrap() }
fn a16(x: &mut u8, c: bool) -> &mut u8 { let l = Some(move || { if c { return x; } x }).map(|f| f()); l.unwrap() }
fn a17(x: &mut u8, c: bool) -> &mut u8 { let l = Some(move || match c { true => x, _ => loop {} }).map(|f| f()); l.unwrap() }
fn a18(x: (&mut u8, u8)) -> &mut u8 { let l = Some(move || x.0).map(|f| f()); l.unwrap() }
fn a19(x: &mut (u8, u8)) -> u8 { let l = Some(move || x.0).map(|f| f()); l.unwrap() }
fn a20(x: &mut Vec<u8>) { let c = |v| x.push(v); let mut c = c; c(1); c(2); }
fn hf<F: FnMut() -> u8>(f: F) {} fn a22(x: &mut u8) { hf(|| *x); hf(move || { *x += 1; *x }) }
fn a24(x: &mut u8, z: &mut u8, c: bool) { let l = || if c { x } else { z }; *l() = 1; }
fn a25<'a>(x: &'a mut u8, z: &'a mut u8, c: bool) -> impl FnOnce() -> &'a mut u8 { let l = move || if c { x } else { z }; l }
fn a26<'a>(x: &'a mut u8, z: &'a mut u8, c: bool) -> &'a mut u8 { let l = || { let y = if c { x } else { z }; y }; l() }
fn a27(x: &mut u8, z: &mut u8, c: bool) { let mut l = || { let y: &mut u8 = if c { x } else { z }; *y += 1; }; l(); l(); }
fn a28(x: &mut u8, z: &mut u8, c: bool) { let mut l = || { *(if c { &mut *x } else { &mut *z }) += 1; }; l(); l(); }
fn a30(x: &mut u8, c: bool) { let mut l = || { let y = match c { true => *x, _ => 1 }; *x = y; }; l(); l(); }
fn a31(x: &mut u8, c: bool) -> &mut u8 { let l = Some(move || loop { break x }).map(|f| f()); l.unwrap() }
fn a32(x: &mut u8, c: bool) -> &mut u8 { let l = Some(move || 'a: { if c { break 'a x } loop {} }).map(|f| f()); l.unwrap() }
fn a33(x: &mut u8) -> &mut u8 { let l = Some(move || (x)).map(|f| f()); l.unwrap() }
fn a34(x: &mut u8) -> &mut u8 { let l = Some(move || unsafe { x }).map(|f| f()); l.unwrap() }
fn a35(x: &mut u8) -> &mut u8 { let l = Some(move || (x, 1)).map(|f| f()); l.unwrap().0 }
fn a36(x: &mut u8) -> &mut u8 { let l = Some(move || [x]).map(|f| f()); l.unwrap().into_iter().next().unwrap() }
fn main() {}

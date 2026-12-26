struct W<T>(T); struct G<T> { f: T } struct WM<'a>(&'a mut u8); fn id<T>(t: T) -> T { t } fn idm(x: &mut u8) -> u8 { *x } trait Tk: Sized { fn tk(self) -> Self { self } } impl<T> Tk for T {}
fn a1<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || Some(x); l(); }
fn a2<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || W(x); l(); }
fn a3<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || G{f:x}; l(); }
fn a4<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || id(x); l(); }
fn a5<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let v = vec![x]; v }; l(); }
fn a6<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || Box::new(x); l(); }
fn a7<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let mut v = Vec::new(); v.push(x); v }; l(); }
fn a10<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let y; y = x; y }; l(); }
fn a11<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || std::convert::identity(x); l(); }
fn a13<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let (y, _) = (x, 1); y }; l(); }
fn a15<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let y = Some(x); y.unwrap() }; l(); }
fn a17<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let c = move || x; c }; l(); }
fn a18<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || Ok::<_, ()>(x); l(); }
fn a23<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || [x, x2]; l(); }
fn a24<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || [x; 1]; l(); }
fn a25<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || (|| x)(); l(); }
fn a33<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { idm(x); }; l(); l(); }
fn a34<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { std::mem::replace(x, 1); }; l(); l(); }
fn a37<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { WM(x); }; l(); l(); }
fn a39<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { x.tk(); }; l(); l(); }
fn a41<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { x as &mut u8; }; l(); l(); }
fn a44<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { Ok::<&mut u8, ()>(x); }; l(); l(); }
fn a45<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { { let y: Option<&mut u8> = Some(x); *y.unwrap() += 1 }; }; l(); l(); }
fn a46<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { { let y: (&mut u8, u8) = (x, 1); *y.0 += 1 }; }; l(); l(); }
fn a47<'a>(x: &'a mut u8, x2: &'a mut u8) { let mut l = || { { let y: [&mut u8; 1] = [x]; *y[0] += 1 }; }; l(); l(); }
fn main() {}

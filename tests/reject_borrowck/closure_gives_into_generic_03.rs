// E0596
struct W<T>(T); struct G<T> { f: T } struct WM<'a>(&'a mut u8); fn id<T>(t: T) -> T { t } fn idm(x: &mut u8) -> u8 { *x } trait Tk: Sized { fn tk(self) -> Self { self } } impl<T> Tk for T {}
fn a20<'a>(x: &'a mut u8, x2: &'a mut u8) { let l = move || { let y: Option<&mut u8> = Some(x); *y.unwrap() += 1 }; l(); } //~ ERROR
fn main() {}

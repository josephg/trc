
 struct W<'a>(&'a u8); impl<'a> Pl for W<'a> { fn p() -> Self { W(&1) } } trait Sd: 'static { fn d() -> Self where Self: Sized; fn u(&self) -> u8 { 1 } } impl Sd for u8 { fn d() -> u8 { 1 } } trait Pl { fn p() -> Self where Self: Sized; } impl Pl for u8 { fn p() -> u8 { 1 } } fn ii(x: &u8) -> &(impl Sd + '_) { x } fn ik<'a>(x: &'a u8) -> &'a (impl Sd + use<'a>) { x } fn ij(x: &u8) -> &(impl Pl + '_) { x } fn h<T: Sd>(f: impl FnOnce(&T) -> &T) -> u8 { f(&T::d()).u() } fn hp<T: Pl>(f: impl FnOnce(&T) -> &T) -> u8 { f(&T::p()); 1 } fn hr<T: Sd>(a: &T, f: impl FnOnce(&T) -> u8) -> u8 { f(a) }
 struct Sc<'s, 'e: 's>(std::cell::Cell<&'s u8>, std::cell::Cell<&'e u8>); impl<'s, 'e> Sc<'s, 'e> { fn go(&'s self, x: &'s u8) {} } fn sc<'e>(f: impl for<'s> FnOnce(&'s Sc<'s, 'e>)) {}
fn e(x: &'static u8) -> u8 { h(|_| x) }
fn f<'a>(x: &'a u8) -> u8 { let t = ik(x); hr(t, |y| y.u()) }
fn i<'a>(t: &'a W<'a>) -> u8 { hp(|_| t) }
fn k<'a>(v: &'a u8) { sc(|s| s.go(v)) }
fn m() { let z = 1; sc(|s| s.go(&z)) }
fn main() {}

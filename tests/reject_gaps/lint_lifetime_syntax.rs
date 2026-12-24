#![deny(mismatched_lifetime_syntaxes)]
struct Ref<'a>(&'a u8);
struct S(u8);
fn a(x: &u8) -> Ref { Ref(x) } //~ ERROR hiding a lifetime that's elided elsewhere is confusing
fn b<'a>(x: &'a u8) -> &u8 { x } //~ ERROR eliding a lifetime that's named elsewhere is confusing
fn c<'a>(x: &'a u8) -> (&'a u8, Ref) { (x, Ref(x)) } //~ ERROR hiding a lifetime that's named elsewhere is confusing
fn d(x: &'static u8) -> &u8 { x } //~ ERROR eliding a lifetime that's named elsewhere is confusing
fn e(x: Ref) -> &u8 { x.0 } //~ ERROR hiding a lifetime that's elided elsewhere is confusing
impl S {
    fn f(&self, _: Ref) -> &u8 { &self.0 }
    fn g(&self) -> Ref { Ref(&self.0) } //~ ERROR hiding a lifetime that's elided elsewhere is confusing
    fn h<'a>(&'a self, _: &u8) -> Ref<'a> { Ref(&self.0) }
    fn i(&self, f: impl Fn(Ref) -> &u8) -> Ref<'_> { f(Ref(&1)); Ref(&self.0) }
}
fn j(x: &u8) -> Ref<'_> { Ref(x) }
fn k(x: Ref) -> Ref { x }
fn l(_: &u8) -> &'static u8 { &1 }
fn main() {
    let s = S(1);
    println!("{} {} {} {} {}", a(&1).0, b(&1), c(&1).0, d(&1), e(Ref(&1)));
    println!("{} {} {} {} {} {} {}", s.f(Ref(&1)), s.g().0, s.h(&1).0, s.i(|x| x.0).0, j(&1).0, k(Ref(&1)).0, l(&1));
}

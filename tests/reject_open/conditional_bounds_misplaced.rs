#![feature(const_trait_impl)]
const trait T { fn a(&self); }
fn f<X: [const] T>() {} //~ ERROR `[const]` is not allowed here
const fn g<X: [const] T>(_: &impl [const] T) {}
struct S<X: [const] T>(X); //~ ERROR `[const]` is not allowed here
trait U<X: [const] T>: [const] T where X: [const] T { type A: [const] T; fn m<Y: [const] T>(); } //~ ERROR `[const]` is not allowed here
const trait V: [const] T { type A: [const] T; fn m<Y: [const] T>(); }
struct R<X>(X);
impl<X: [const] T> T for R<X> { fn a(&self) {} } //~ ERROR `[const]` is not allowed here
impl<X: [const] T> R<X> { fn b<Y: [const] T>() {} const fn c<Y: [const] T>() {} } //~ ERROR `[const]` is not allowed here
const impl<X: [const] T> T for (X,) { fn a(&self) {} }
enum E<X: [const] T> { A(X) } //~ ERROR `[const]` is not allowed here
fn main() {}

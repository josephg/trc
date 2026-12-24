#![deny(deprecated)]
#[deprecated(note = "take `new`")] fn old() {}
#[deprecated] fn older() { old() } //~ ERROR use of deprecated function `old`: take `new`
struct S;
impl S { #[deprecated] fn m(&self) {} #[deprecated] fn n() {} }
trait T { #[deprecated] fn t(&self) {} }
impl T for S {}
#[deprecated] mod gone { pub fn f() { g() } fn g() {} }
fn main() {
    old(); //~ ERROR use of deprecated function `old`: take `new`
    older(); //~ ERROR use of deprecated function `older`
    S.m(); //~ ERROR use of deprecated method `m`
    S::n(); //~ ERROR use of deprecated associated function `n`
    S.t(); //~ ERROR use of deprecated method `t`
    " a".trim_left(); //~ ERROR use of deprecated method `trim_left`: superseded by `trim_start`
    gone::f(); //~ ERROR use of deprecated function `f`
}

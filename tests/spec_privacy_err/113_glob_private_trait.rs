// E0599: a glob brings no private trait, so its methods are not found
mod a { trait T { fn f(&self) {} } impl T for i32 {} pub fn g() { 1i32.f() } }
use a::*;
fn main() {
    g();
    1i32.f(); //~
}

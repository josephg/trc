// E0425: a glob in the root brings no `pub(super)` names of a grandchild
mod a { pub mod b { pub(super) fn f() {} pub fn g() {} } pub fn h() { b::f() } }
use a::b::*;
fn main() {
    a::h();
    g();
    f(); //~
}

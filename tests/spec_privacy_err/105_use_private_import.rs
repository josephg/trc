// E0603: a private import of another module
mod a { pub fn f() {} }
mod b { use crate::a::f; pub fn g() { f() } }
fn main() {
    b::g();
    b::f(); //~
}

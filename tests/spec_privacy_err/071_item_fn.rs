// E0603: a private fn
mod a { fn f() {} pub fn g() { f() } }
fn main() {
    a::g();
    a::f(); //~
}

// E0603: a private fn as a value
mod a { fn f() {} pub fn g() { f() } }
fn main() {
    a::g();
    let _f = a::f; //~
}

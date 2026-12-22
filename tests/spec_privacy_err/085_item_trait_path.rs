// E0603: a private trait in a qualified path
mod a { trait T { fn f() {} } impl T for i32 {} pub fn g() { i32::f() } }
fn main() {
    a::g();
    <i32 as a::T>::f(); //~
}

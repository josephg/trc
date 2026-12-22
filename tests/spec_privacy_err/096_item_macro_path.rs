// E0603: a private fn as the argument of a macro
mod a { fn f() {} pub fn g() { f() } }
macro_rules! call { ($p:path) => { $p() } }
fn main() {
    call!(a::g);
    call!(a::f); //~
}

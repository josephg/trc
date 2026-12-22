// E0603: a `pub(self)` fn
mod a { pub(self) fn f() {} pub fn g() { f() } }
fn main() {
    a::g();
    a::f(); //~
}

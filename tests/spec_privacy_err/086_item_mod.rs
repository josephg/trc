// E0603: a public fn in a private module
mod a { mod b { pub fn f() {} } pub fn g() { b::f() } }
fn main() {
    a::g();
    a::b::f(); //~
}

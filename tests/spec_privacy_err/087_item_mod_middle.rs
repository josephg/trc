// E0603: a private module in the middle of a path
mod a { pub mod b { mod c { pub mod d { pub fn f() {} } } pub fn g() { c::d::f() } } }
fn main() {
    a::b::g();
    a::b::c::d::f(); //~
}

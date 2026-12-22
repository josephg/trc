// E0603: `pub use a::*` keeps what is `pub(in ..)` from outside
mod a {
    pub mod b { pub(in crate::a) fn f() {} }
    pub mod c { pub use super::b::*; pub fn g() { f() } }
}
fn main() {
    a::c::g();
    a::c::f(); //~
}

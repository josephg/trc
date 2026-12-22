// E0603: a private name in a group
mod a { fn f() {} pub fn g() { f() } pub mod b { pub fn h() {} } }
use a::{
    b::h,
    g,
    f, //~
};
fn main() { g(); f(); h(); }

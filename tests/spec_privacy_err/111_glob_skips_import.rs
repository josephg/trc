// E0425: a glob brings no private imports
mod a { pub fn f() {} }
mod b { use crate::a::f; pub fn g() { f() } }
use b::*;
fn main() {
    g();
    f(); //~
}

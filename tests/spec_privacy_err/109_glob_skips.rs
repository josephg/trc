// E0425: a glob brings no private names
mod a { fn f() {} pub fn g() { f() } }
use a::*;
fn main() {
    g();
    f(); //~
}

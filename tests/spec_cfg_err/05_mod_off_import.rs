// E0432: an import from a module that is off
#[cfg(off)] mod a { pub fn f() {} }
use a::f; //~
fn main() {
    f();
}

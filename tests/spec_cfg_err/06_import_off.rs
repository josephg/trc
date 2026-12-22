// E0425: an import that is off
mod a { pub fn f() {} }
#[cfg(off)] use a::f;
fn main() {
    a::f();
    f(); //~
}

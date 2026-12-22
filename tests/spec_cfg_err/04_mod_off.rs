// E0433: a path through a module that is off
#[cfg(off)] mod a { pub fn f() {} }
fn main() {
    a::f(); //~
}

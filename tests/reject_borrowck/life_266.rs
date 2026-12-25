// lifetimes
#![allow(warnings)]
fn f<'a>(x: &'a u8) {
    struct M<'x>(&'x u8);
    let m: M<'static> = M(x); //~ ERROR
}
fn main() {}

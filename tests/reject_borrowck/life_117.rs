// lifetimes
#![allow(warnings)]
struct D<'a> { x: &'a str }
fn f<'a>(d: &mut D<'a>) { let c = |me: &mut D<'_>, y: &str| { me.x = y; }; c(d, ""); } //~ ERROR
fn main() {}

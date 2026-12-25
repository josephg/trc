// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a str, w: &'b str, p: Box<dyn Fn(&'a str) -> &'a str>) -> &'a str { p(w) } //~ ERROR
fn main() {}

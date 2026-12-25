// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a str, w: &'b str, p: &dyn for<'x> Fn(&'x str, &str) -> &'x str) -> &'a str { p(v, w); p(w, v) } //~ ERROR
fn main() {}

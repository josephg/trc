// E0621
#![allow(warnings)]
fn f<'a>(v: &'a str, w: &str, p: &dyn Fn(&str) -> &str) -> &'a str { p(v); p(w) } //~ ERROR
fn main() {}

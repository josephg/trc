// lifetimes
#![allow(warnings)]
fn f<'a>(v: &'a [&'a str], o: &'static str) -> Vec<&'static str> { v.iter().filter_map(|x| x.strip_prefix("a")).collect() } //~ ERROR
fn main() {}

use std::str::pattern::*;
fn f<P: Pattern>(_: P) {} //~ ERROR
fn main() { f("a"); }

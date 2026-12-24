#![deny(unused_lifetimes)]
fn f<'a>() {}
fn main() { f(); }

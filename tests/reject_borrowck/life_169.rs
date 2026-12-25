// lifetimes
#![allow(warnings)]
fn need<T: 'static>() {}
fn f<'a>(x: &'a u32) { need::<&'a u32>(); } //~ ERROR
fn main() {}

// E0621
#![allow(warnings)]
fn f<'a>(v: &mut Vec<&'a u8>, w: &[u8]) { w.iter().for_each(|x| v.push(x)); } //~ ERROR
fn main() {}

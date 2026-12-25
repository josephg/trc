// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &mut Vec<&'a u8>, w: &Vec<&'b u8>) { w.iter().for_each(|x| v.push(*x)); } //~ ERROR
fn main() {}

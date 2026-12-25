// E0597
#![allow(warnings)]
fn f45<'a>(v: &mut Vec<&'a i32>) { let x = 1; v.push(&x); } //~ ERROR
fn main() {}

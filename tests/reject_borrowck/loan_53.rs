// E0499
#![allow(warnings)]
fn f53() { fn g<'a>(a: &'a mut Vec<&'a i32>) { drop(a); } let y = 1; let mut v = vec![&y]; g(&mut v); v.clear(); } //~ ERROR
fn main() {}

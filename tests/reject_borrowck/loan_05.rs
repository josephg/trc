// E0597
#![allow(warnings)]
fn f5() { let r; { let x = 1; r = &x; } println!("{r}"); } //~ ERROR
fn main() {}

// E0506
#![allow(warnings)]
fn f51() { trait T { fn f(self, o: &mut Vec<Self>) where Self: Sized; } impl T for &i32 { fn f(self, o: &mut Vec<Self>) { o.push(self); } } let mut x = 1; let mut v = vec![]; (&x).f(&mut v); x = 2; drop(v); } //~ ERROR
fn main() {}

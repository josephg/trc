// E0506
#![allow(warnings)]
fn f47() { let mut a = [1, 2]; let mut it = a.iter_mut(); let p = it.next(); a[0] = 3; drop(p); } //~ ERROR
fn main() {}

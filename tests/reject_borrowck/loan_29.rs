// E0506
#![allow(warnings)]
fn f29() { let mut x: (&u32,) = (&1,); let mut y: (&u32,) = (&2,); let mut z = 3; y.0 = x.0; x.0 = &z; z += 1; println!("{}", x.0); } //~ ERROR
fn main() {}

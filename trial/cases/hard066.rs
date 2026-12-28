use lab::*; struct S { a: String, b: u8 }
fn f(s: &mut S) -> usize { let r = &mut s.b; let c = || s.a.len(); *r += 1; c() + s.b as usize }
fn main() { let mut s = S { a: String::from("abc"), b: 4 }; show!(f(&mut s)); }

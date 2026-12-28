use lab::*; struct S { a: String }
fn f(s: &S) -> usize { let c = move || s.a.len(); c() + s.a.len() }
fn main() { show!(f(&S { a: String::from("abc") })); }

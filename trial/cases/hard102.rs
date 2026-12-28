use lab::*; struct S { a: String, b: (u8, String) }
fn f(s: &mut S) -> usize { let S { a, b: (n, t) } = s; *n += 1; a.push('x'); a.len() + t.len() + *n as usize }
fn main() { let mut s = S { a: String::new(), b: (1, String::from("yy")) }; show!(f(&mut s), s.a, s.b.0); }

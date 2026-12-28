use lab::*; fn len(s: &str) -> usize { s.len() }
fn sum(s: &[u8]) -> u8 { let mut n = 0; for x in s { n += *x } n }
fn main() { let b = Box::new(String::from("abc")); show!(len(&b)); let mut v = Vec::new(); v.push(2); v.push(3); show!(sum(&v), sum(&Box::new(v))); }

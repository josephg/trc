use lab::*; fn f(v: &Vec<u8>) -> Option<u8> { let a = v.first()?; let b = v.last()?; Some(*a + *b) }
fn main() { let mut v = Vec::new(); show!(f(&v)); v.push(2); v.push(5); show!(f(&v)); }

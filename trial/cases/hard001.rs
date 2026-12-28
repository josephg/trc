use lab::*; fn f() -> Vec<u16> { let mut v = Vec::new(); if v.is_empty() { v.push(7) } v }
fn main() { show!(f()); }

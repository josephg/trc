use lab::*; fn main() { let s = String::from("ab"); let f = move || s.len(); show!(f(), f()); }

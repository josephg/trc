use lab::*; fn main() { let s = String::from("ab"); let f = || s.len(); show!(f(), f(), s); }
